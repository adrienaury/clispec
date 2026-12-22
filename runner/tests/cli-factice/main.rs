//! `cli-factice` : CLI de test, piloté par ses arguments, pour les specs de
//! clispec qui exécutent un `clispec run` imbriqué. Il n'est pas livré.
//!
//! Les arguments sont des instructions, exécutées dans l'ordre :
//!
//! | Instruction | Effet |
//! |---|---|
//! | `--stdout TEXTE` | écrit TEXTE sur stdout, tel quel |
//! | `--stderr TEXTE` | écrit TEXTE sur stderr, tel quel |
//! | `--stdin` | recopie l'entrée standard sur stdout |
//! | `--env` | écrit les variables d'environnement reçues, une `NOM=valeur` par ligne, triées |
//! | `--cwd` | écrit le répertoire courant, suivi d'un retour à la ligne |
//! | `--write CHEMIN TEXTE` | écrit TEXTE dans le fichier CHEMIN |
//! | `--random` | écrit sur stdout la valeur aléatoire de l'exécution, suivie d'un retour à la ligne |
//! | `--write-random CHEMIN` | écrit la valeur aléatoire de l'exécution dans le fichier CHEMIN |
//! | `--random-bit` | écrit 0 ou 1 sur stdout, au hasard, suivi d'un retour à la ligne |
//! | `--exit-random` | s'arrête avec le code 0 ou 1, au hasard |
//! | `--lines N` | écrit sur stdout les nombres de 1 à N, un par ligne |
//! | `--write-lines CHEMIN N` | écrit dans le fichier CHEMIN les nombres de 1 à N, un par ligne |
//! | `--local-time` | écrit l'heure locale à un instant fixe, 2026-01-01T06:00Z, selon `TZ` |
//! | `--local-date` | écrit la date locale au même instant |
//! | `--sleep SECONDES` | attend |
//! | `--exit CODE` | s'arrête avec ce code retour |
//!
//! La valeur aléatoire est tirée une fois par exécution : `--random` et
//! `--write-random` écrivent la même, qui change d'une exécution à l'autre.
//!
//! Sans `--exit`, le code retour est 0. Une instruction inconnue ou incomplète
//! s'arrête avec le code 64 et un message sur stderr.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{Read, Write};
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Valeur différente à chaque exécution : horloge et numéro de processus.
fn alea() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{nanos}-{}", std::process::id())
}

/// Les nombres de 1 à `count`, un par ligne.
fn lines(count: &str) -> Result<String, String> {
    let count: u32 = count
        .parse()
        .map_err(|_| format!("{count} : nombre de lignes attendu"))?;
    Ok((1..=count).map(|i| format!("{i}\n")).collect())
}

/// Date et heure locales au 2026-01-01T06:00Z. Seuls les fuseaux qu'essaie
/// clispec sont connus : le résultat ne dépend pas des fuseaux installés.
fn local() -> (&'static str, &'static str) {
    match std::env::var("TZ").as_deref() {
        Ok("Pacific/Kiritimati") => ("2026-01-01", "20:00"),
        Ok("Pacific/Pago_Pago") => ("2025-12-31", "19:00"),
        _ => ("2026-01-01", "06:00"),
    }
}

fn main() -> ExitCode {
    let alea = alea();
    let mut args = std::env::args().skip(1);
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    while let Some(arg) = args.next() {
        let mut value = |name: &str| {
            args.next()
                .ok_or_else(|| format!("{name} : valeur manquante"))
        };
        let result: Result<(), String> = match arg.as_str() {
            "--stdout" => value("--stdout").map(|v| out.write_all(v.as_bytes()).unwrap()),
            "--stderr" => value("--stderr").map(|v| err.write_all(v.as_bytes()).unwrap()),
            "--stdin" => {
                let mut input = Vec::new();
                std::io::stdin().read_to_end(&mut input).unwrap();
                out.write_all(&input).unwrap();
                Ok(())
            }
            "--env" => {
                let mut vars: Vec<(String, String)> = std::env::vars().collect();
                vars.sort();
                for (name, val) in vars {
                    writeln!(out, "{name}={val}").unwrap();
                }
                Ok(())
            }
            "--cwd" => {
                let dir = std::env::current_dir().unwrap();
                writeln!(out, "{}", dir.display()).unwrap();
                Ok(())
            }
            "--write" => value("--write").and_then(|path| {
                let text = value("--write")?;
                std::fs::write(&path, text).map_err(|e| format!("--write {path} : {e}"))
            }),
            "--exit-random" => {
                // Pas de 100 ns : la résolution de l'horloge sous Windows.
                let ticks = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
                    / 100;
                out.flush().unwrap();
                err.flush().unwrap();
                std::process::exit((ticks % 2) as i32)
            }
            "--random" => {
                writeln!(out, "{alea}").unwrap();
                Ok(())
            }
            "--random-bit" => {
                // Clés tirées par le système : un vrai hasard, sans dépendance.
                let bit = RandomState::new().build_hasher().finish() % 2;
                writeln!(out, "{bit}").unwrap();
                Ok(())
            }
            "--write-random" => value("--write-random").and_then(|path| {
                std::fs::write(&path, &alea).map_err(|e| format!("--write-random {path} : {e}"))
            }),
            "--lines" => value("--lines").and_then(|v| {
                out.write_all(lines(&v)?.as_bytes()).unwrap();
                Ok(())
            }),
            "--write-lines" => value("--write-lines").and_then(|path| {
                let text = lines(&value("--write-lines")?)?;
                std::fs::write(&path, text).map_err(|e| format!("--write-lines {path} : {e}"))
            }),
            "--local-time" => {
                writeln!(out, "{}", local().1).unwrap();
                Ok(())
            }
            "--local-date" => {
                writeln!(out, "{}", local().0).unwrap();
                Ok(())
            }
            "--sleep" => value("--sleep").and_then(|v| {
                let secs: u64 = v
                    .parse()
                    .map_err(|_| format!("--sleep {v} : entier attendu"))?;
                std::thread::sleep(Duration::from_secs(secs));
                Ok(())
            }),
            "--exit" => value("--exit").and_then(|v| {
                let code: u8 = v
                    .parse()
                    .map_err(|_| format!("--exit {v} : code attendu"))?;
                out.flush().unwrap();
                err.flush().unwrap();
                std::process::exit(code.into())
            }),
            other => Err(format!("instruction inconnue : {other}")),
        };
        if let Err(message) = result {
            writeln!(err, "cli-factice : {message}").unwrap();
            return ExitCode::from(64);
        }
    }
    ExitCode::SUCCESS
}
