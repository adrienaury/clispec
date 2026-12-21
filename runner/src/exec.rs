//! Exécution d'un test dans un répertoire temporaire.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::spec::{Test, relative_path};

/// Seule variable de l'hôte transmise au CLI, et seulement sous Windows.
const SYSTEM_ROOT: &str = "SystemRoot";

/// Réglages d'exécution communs à tous les tests.
pub struct Options {
    /// Chemin absolu du CLI testé.
    pub cli: PathBuf,
    /// Délai maximal d'une exécution.
    pub timeout: Duration,
}

/// Ce qu'une exécution a produit.
pub struct Outcome {
    /// Code retour ; `None` si le processus a été tué par un signal.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// État des fichiers cités dans `then.files`.
    pub files: BTreeMap<String, FileState>,
    /// Nom du répertoire du test, tiré au hasard à chaque exécution.
    pub dir_name: String,
}

impl Outcome {
    /// Texte où le nom du répertoire du test est remplacé par un nom fixe :
    /// c'est clispec qui le tire au hasard, il ne compte pas comme une
    /// différence entre deux exécutions du CLI.
    pub fn without_dir_name(&self, text: &str) -> String {
        if self.dir_name.is_empty() {
            return text.to_owned();
        }
        text.replace(&self.dir_name, "<répertoire du test>")
    }
}

/// État d'un fichier du répertoire de test après l'exécution.
#[derive(Debug, Clone, PartialEq)]
pub enum FileState {
    /// Le fichier n'existe pas.
    Absent,
    /// Contenu du fichier.
    Content(Vec<u8>),
    /// Le chemin mène hors du répertoire du test (lien symbolique) : il n'est pas lu.
    Outside,
}

/// Lance la commande d'un test. Une erreur signifie que le test n'a pas pu s'exécuter.
pub fn run(test: &Test, options: &Options) -> Result<Outcome, String> {
    let dir = tempfile::tempdir().map_err(|e| format!("répertoire temporaire : {e}"))?;
    for (name, content) in &test.given.files {
        let path = dir.path().join(relative_path(name)?);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("given.files.{name} : {e}"))?;
        }
        std::fs::write(&path, content).map_err(|e| format!("given.files.{name} : {e}"))?;
    }

    let mut command = Command::new(&options.cli);
    command
        .args(&test.when)
        .current_dir(dir.path())
        // Rien n'est hérité de l'hôte : tout l'environnement vient de `given.env`.
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Socle Windows : sans SystemRoot, Winsock et le générateur aléatoire du
    // système ne s'initialisent pas (Node ne démarre pas, Python ne peut pas
    // ouvrir de socket). C'est la seule variable transmise d'office.
    if cfg!(windows)
        && !test
            .given
            .env
            .keys()
            .any(|name| name.eq_ignore_ascii_case(SYSTEM_ROOT))
        && let Some(value) = std::env::var_os(SYSTEM_ROOT)
    {
        command.env(SYSTEM_ROOT, value);
    }
    for (name, value) in &test.given.env {
        command.env(name, env_value(value));
    }

    let mut child = command
        .spawn()
        .map_err(|e| format!("impossible de lancer « {} » : {e}", options.cli.display()))?;

    let stdin = test.given.stdin.clone().unwrap_or_default().into_bytes();
    let mut pipe = child.stdin.take().expect("stdin redirigé");
    // Un processus peut sortir sans tout lire : un tube cassé n'est pas une erreur.
    let writer = thread::spawn(move || {
        let _ = pipe.write_all(&stdin);
    });
    let out = drain(child.stdout.take().expect("stdout redirigé"));
    let err = drain(child.stderr.take().expect("stderr redirigé"));

    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > options.timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "délai dépassé ({} s), processus arrêté",
                options.timeout.as_secs()
            ));
        }
        thread::sleep(Duration::from_millis(5));
    };
    let _ = writer.join();

    Ok(Outcome {
        code: status.code(),
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
        files: read_files(dir.path(), test.then.files.keys()),
        dir_name: dir
            .path()
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
    })
}

fn env_value(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn drain(mut pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = pipe.read_to_end(&mut buf);
        buf
    })
}

fn read_files<'a>(
    dir: &Path,
    names: impl Iterator<Item = &'a String>,
) -> BTreeMap<String, FileState> {
    let root = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    names
        .map(|name| (name.clone(), read_file(&root, name)))
        .collect()
}

/// Lit un fichier du répertoire de test, sans jamais suivre un lien qui en sort.
fn read_file(root: &Path, name: &str) -> FileState {
    let Ok(path) = relative_path(name) else {
        return FileState::Outside;
    };
    let path = root.join(path);
    if std::fs::symlink_metadata(&path).is_err() {
        return FileState::Absent;
    }
    match path.canonicalize() {
        Ok(real) if real.starts_with(root) => match std::fs::read(&real) {
            Ok(content) => FileState::Content(content),
            Err(_) => FileState::Absent,
        },
        // Lien cassé ou qui sort du répertoire du test.
        _ => FileState::Outside,
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::spec::parse;

    fn options(cli: &str) -> Options {
        Options {
            cli: PathBuf::from(cli),
            timeout: Duration::from_secs(10),
        }
    }

    #[test]
    fn host_environment_is_never_inherited() {
        // Le processus de test a au moins PATH : rien d'autre que A et B ne doit passer.
        let spec =
            parse("name: x\ntests:\n  - name: t\n    given:\n      env: { A: 1, B: texte }\n")
                .unwrap();
        let outcome = run(&spec.tests[0], &options("/usr/bin/env")).unwrap();
        assert_eq!(String::from_utf8_lossy(&outcome.stdout), "A=1\nB=texte\n");
    }

    #[test]
    fn symlinks_leaving_the_test_directory_are_not_read() {
        let spec = parse(
            "name: x\ntests:\n  - name: t\n    when: [-c, 'ln -s /etc/passwd dehors; ln -s cible dedans; echo x > cible']\n    then:\n      files:\n        dehors: x\n        dedans: x\n        absent: x\n",
        )
        .unwrap();
        let outcome = run(&spec.tests[0], &options("/bin/sh")).unwrap();
        assert_eq!(outcome.files["dehors"], FileState::Outside);
        assert_eq!(outcome.files["dedans"], FileState::Content(b"x\n".to_vec()));
        assert_eq!(outcome.files["absent"], FileState::Absent);
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use crate::spec::parse;

    fn cmd() -> Options {
        Options {
            cli: PathBuf::from(std::env::var_os("ComSpec").expect("ComSpec de l'hôte")),
            timeout: Duration::from_secs(10),
        }
    }

    fn env_of(spec: &str) -> String {
        let spec = parse(spec).unwrap();
        let outcome = run(&spec.tests[0], &cmd()).unwrap();
        String::from_utf8_lossy(&outcome.stdout).into_owned()
    }

    #[test]
    fn only_system_root_is_passed_on_windows() {
        let env = env_of("name: x\ntests:\n  - name: t\n    when: [/d, /c, set]\n");
        let host = std::env::var("SystemRoot").unwrap();
        assert!(env.contains(&format!("SystemRoot={host}")), "{env}");
        // cmd crée lui-même COMSPEC, PATHEXT et PROMPT : rien d'autre ne doit passer.
        assert!(!env.to_ascii_uppercase().contains("\nPATH="), "{env}");
        assert!(!env.contains("USERPROFILE="), "{env}");
    }

    #[test]
    fn given_env_overrides_system_root() {
        let env = env_of(
            "name: x\ntests:\n  - name: t\n    given:\n      env: { SYSTEMROOT: 'D:\\autre' }\n    when: [/d, /c, set]\n",
        );
        assert!(
            env.to_ascii_uppercase().contains("SYSTEMROOT=D:\\AUTRE"),
            "{env}"
        );
        assert_eq!(
            env.to_ascii_uppercase().matches("SYSTEMROOT=").count(),
            1,
            "{env}"
        );
    }
}
