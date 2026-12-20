//! `clispec` : exécute des spécifications comportementales de CLI écrites en YAML.

mod check;
mod exec;
mod spec;

use std::collections::BTreeMap;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::{Args, Parser, Subcommand};

use crate::check::Verdict;
use crate::spec::Spec;

/// Extension des fichiers de spec.
const EXTENSION: &str = ".clispec.yaml";

/// Codes de sortie.
const OK: u8 = 0;
const FAILED: u8 = 1;
const ERROR: u8 = 2;

#[derive(Parser)]
#[command(version, about = "Exécute des spécifications comportementales de CLI")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Vérifie que les fichiers de spec respectent le format.
    Validate {
        /// Fichiers *.clispec.yaml ou dossiers à parcourir.
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,
    },
    /// Exécute tous les tests, dans l'ordre des chemins.
    Run(RunArgs),
    /// Affiche uniquement le premier test en échec : la prochaine chose à implémenter.
    Next(RunArgs),
}

#[derive(Args)]
struct RunArgs {
    /// Fichiers *.clispec.yaml ou dossiers à parcourir.
    #[arg(default_value = ".")]
    paths: Vec<PathBuf>,
    /// Binaire à tester à la place de celui du PATH (répétable).
    /// Il remplace les commandes qui portent son nom : `--bin target/debug/pimo`.
    #[arg(long = "bin", value_name = "CHEMIN")]
    bins: Vec<PathBuf>,
    /// Délai maximal d'une exécution, en secondes.
    #[arg(long, default_value_t = 10, value_name = "SECONDES")]
    timeout: u64,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let style = Style::detect();
    let code = match cli.command {
        Command::Validate { paths } => validate(&paths, &style),
        Command::Run(args) => run(&args, false, &style),
        Command::Next(args) => run(&args, true, &style),
    };
    ExitCode::from(code)
}

fn validate(paths: &[PathBuf], style: &Style) -> u8 {
    let files = match discover(paths) {
        Ok(files) => files,
        Err(e) => return error(&e),
    };
    let (_, invalid) = load_all(&files, style);
    if invalid > 0 {
        eprintln!("{invalid} fichier(s) invalide(s) sur {}", files.len());
        FAILED
    } else {
        println!("{} fichier(s) valide(s)", files.len());
        OK
    }
}

fn run(args: &RunArgs, stop_at_first: bool, style: &Style) -> u8 {
    let files = match discover(&args.paths) {
        Ok(files) => files,
        Err(e) => return error(&e),
    };
    let (specs, invalid) = load_all(&files, style);
    if invalid > 0 {
        eprintln!("{invalid} fichier(s) invalide(s) : aucun test exécuté");
        return ERROR;
    }

    let mut bins = BTreeMap::new();
    for path in &args.bins {
        if !path.is_file() {
            return error(&format!("--bin {} : fichier introuvable", path.display()));
        }
        let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
            return error(&format!(
                "--bin {} : nom de fichier illisible",
                path.display()
            ));
        };
        let absolute = std::path::absolute(path).unwrap_or_else(|_| path.clone());
        bins.insert(name.to_owned(), absolute);
    }
    let options = exec::Options {
        bins,
        timeout: Duration::from_secs(args.timeout),
    };

    let total: usize = specs.iter().map(|(_, spec)| spec.tests.len()).sum();
    let mut counts = Counts::default();
    for (path, spec) in &specs {
        if !stop_at_first {
            println!("{} — {}", style.dim(&path.display().to_string()), spec.name);
        }
        for test in &spec.tests {
            let verdict = match exec::run(test, &options) {
                Ok(outcome) => check::verdict(&test.then, &outcome),
                Err(e) => Verdict::Fail(vec![e]),
            };
            match verdict {
                Verdict::Pass => {
                    counts.passed += 1;
                    if !stop_at_first {
                        println!("  {} {}", style.green("✓"), test.name);
                    }
                }
                Verdict::Pending(channels) => {
                    counts.pending += 1;
                    if !stop_at_first {
                        println!(
                            "  {} {} {}",
                            style.yellow("…"),
                            test.name,
                            style.dim(&format!("({} à remplir)", channels.join(", ")))
                        );
                    }
                }
                Verdict::Fail(failures) => {
                    counts.failed += 1;
                    if stop_at_first {
                        println!("Prochain test à faire passer :\n");
                        println!("{} — {}", style.dim(&path.display().to_string()), spec.name);
                    }
                    println!("  {} {}", style.red("✗"), test.name);
                    println!("      {}", style.dim(&format!("$ {}", test.when)));
                    for failure in failures {
                        for line in failure.lines() {
                            println!("      {line}");
                        }
                    }
                    if stop_at_first {
                        println!(
                            "\n{} test(s) passent avant celui-ci, sur {total}.",
                            counts.passed + counts.pending
                        );
                        return FAILED;
                    }
                }
            }
        }
    }

    if stop_at_first {
        println!("Tous les tests passent ({total}).");
        return OK;
    }
    println!();
    println!(
        "{} réussi(s), {} échoué(s), {} à remplir, sur {total}",
        counts.passed, counts.failed, counts.pending
    );
    if counts.failed > 0 { FAILED } else { OK }
}

#[derive(Default)]
struct Counts {
    passed: usize,
    failed: usize,
    pending: usize,
}

/// Charge chaque fichier ; affiche les erreurs des fichiers invalides.
fn load_all(files: &[PathBuf], style: &Style) -> (Vec<(PathBuf, Spec)>, usize) {
    let mut specs = Vec::new();
    let mut invalid = 0;
    for path in files {
        match spec::load(path) {
            Ok(spec) => specs.push((path.clone(), spec)),
            Err(errors) => {
                invalid += 1;
                eprintln!("{} {}", style.red("✗"), path.display());
                for e in errors {
                    eprintln!("    {e}");
                }
            }
        }
    }
    (specs, invalid)
}

/// Liste les fichiers de spec, triés par chemin : c'est l'ordre d'implémentation.
fn discover(paths: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            walk(path, &mut files).map_err(|e| format!("{} : {e}", path.display()))?;
        } else if path.is_file() {
            files.push(path.clone());
        } else {
            return Err(format!("{} : introuvable", path.display()));
        }
    }
    files.sort();
    files.dedup();
    if files.is_empty() {
        return Err(format!("aucun fichier *{EXTENSION} trouvé"));
    }
    Ok(files)
}

fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if entry.file_type()?.is_dir() {
            if !name.starts_with('.') && name != "target" {
                walk(&path, files)?;
            }
        } else if name.ends_with(EXTENSION) {
            files.push(path);
        }
    }
    Ok(())
}

fn error(message: &str) -> u8 {
    eprintln!("erreur : {message}");
    ERROR
}

/// Couleurs ANSI, seulement vers un terminal et sans `NO_COLOR`.
struct Style {
    color: bool,
}

impl Style {
    fn detect() -> Style {
        Style {
            color: std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none(),
        }
    }

    fn paint(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }

    fn green(&self, text: &str) -> String {
        self.paint("32", text)
    }

    fn red(&self, text: &str) -> String {
        self.paint("31", text)
    }

    fn yellow(&self, text: &str) -> String {
        self.paint("33", text)
    }

    fn dim(&self, text: &str) -> String {
        self.paint("2", text)
    }
}
