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
//! | `--write CHEMIN TEXTE` | écrit TEXTE dans le fichier CHEMIN |
//! | `--random` | écrit sur stdout une valeur différente à chaque exécution |
//! | `--exit-random` | s'arrête avec le code 0 ou 1, au hasard |
//! | `--sleep SECONDES` | attend |
//! | `--exit CODE` | s'arrête avec ce code retour |
//!
//! Dans les textes de `--stdout`, `--stderr` et `--write`, `@ALEA@` est
//! remplacé par une valeur tirée au hasard une fois par exécution : la même
//! partout dans l'exécution, différente d'une exécution à l'autre.
//!
//! Sans `--exit`, le code retour est 0. Une instruction inconnue ou incomplète
//! s'arrête avec le code 64 et un message sur stderr.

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

fn main() -> ExitCode {
    let alea = alea();
    let mut args = std::env::args().skip(1).map(|a| a.replace("@ALEA@", &alea));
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
            "--write" => value("--write").and_then(|path| {
                let text = value("--write")?;
                std::fs::write(&path, text).map_err(|e| format!("--write {path} : {e}"))
            }),
            "--random" => {
                writeln!(out, "{}", self::alea()).unwrap();
                Ok(())
            }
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
