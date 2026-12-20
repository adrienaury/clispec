//! Exécution d'un test dans un répertoire temporaire.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::spec::{Test, relative_path};

/// Variables héritées de l'hôte ; tout le reste vient de `given.env`.
#[cfg(not(windows))]
const INHERITED: &[&str] = &["PATH"];
/// Sous Windows, beaucoup de programmes échouent sans ces variables système.
#[cfg(windows)]
const INHERITED: &[&str] = &["PATH", "PATHEXT", "SYSTEMROOT", "WINDIR", "COMSPEC"];

/// Réglages d'exécution communs à tous les tests.
pub struct Options {
    /// Binaires à utiliser à la place de ceux du PATH, par nom de commande.
    pub bins: BTreeMap<String, PathBuf>,
    /// Délai maximal d'une exécution.
    pub timeout: Duration,
}

/// Ce qu'une exécution a produit.
pub struct Outcome {
    /// Code retour ; `None` si le processus a été tué par un signal.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// Contenu des fichiers cités dans `then.files` ; `None` s'ils n'existent pas.
    pub files: BTreeMap<String, Option<Vec<u8>>>,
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

    let argv = shlex::split(&test.when).unwrap_or_default();
    let (program, args) = argv.split_first().ok_or("commande vide")?;
    let program = options
        .bins
        .get(program.strip_suffix(".exe").unwrap_or(program))
        .cloned()
        .unwrap_or_else(|| PathBuf::from(program));

    let mut command = Command::new(&program);
    command
        .args(args)
        .current_dir(dir.path())
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for name in INHERITED {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    for (name, value) in &test.given.env {
        command.env(name, env_value(value));
    }

    let mut child = command
        .spawn()
        .map_err(|e| format!("impossible de lancer « {} » : {e}", program.display()))?;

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
) -> BTreeMap<String, Option<Vec<u8>>> {
    names
        .map(|name| {
            let content = relative_path(name)
                .ok()
                .and_then(|path| std::fs::read(dir.join(path)).ok());
            (name.clone(), content)
        })
        .collect()
}
