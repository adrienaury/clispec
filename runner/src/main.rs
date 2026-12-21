//! `clispec` : exécute des spécifications comportementales de CLI écrites en YAML.

mod check;
mod exec;
mod fill;
mod junit;
mod spec;
mod summary;
mod template;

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
    Run(RunCommand),
    /// Affiche uniquement le premier test en échec : la prochaine chose à implémenter.
    Next(RunArgs),
    /// Écrit dans les specs les sorties des attendus `stdout:` ou `stderr:` laissés vides.
    Fill(RunArgs),
}

#[derive(Args)]
struct RunCommand {
    #[command(flatten)]
    args: RunArgs,
    /// Écrit aussi un rapport JUnit XML dans ce fichier (pour la CI).
    #[arg(long, value_name = "FICHIER")]
    junit: Option<PathBuf>,
    /// Ajoute un résumé Markdown à la fin de ce fichier
    /// (par exemple `$GITHUB_STEP_SUMMARY` sur GitHub Actions).
    #[arg(long, value_name = "FICHIER")]
    summary: Option<PathBuf>,
}

#[derive(Args)]
struct RunArgs {
    /// Fichiers *.clispec.yaml ou dossiers à parcourir.
    #[arg(default_value = ".")]
    paths: Vec<PathBuf>,
    /// CLI testé : un chemin (`target/debug/pimo`) ou un nom cherché dans le PATH (`pimo`).
    #[arg(long, value_name = "CLI")]
    cli: PathBuf,
    /// Délai maximal d'une exécution, en secondes.
    #[arg(long, default_value_t = 10, value_name = "SECONDES")]
    timeout: u64,
    /// Nombre d'exécutions par test (1 par défaut pour run et next, 2 pour fill).
    /// Un test échoue si une seule exécution échoue : cela révèle les tests instables.
    /// Un test dont une variable est stable (sans `varies`) s'exécute au moins 2 fois.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    runs: Option<u32>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let style = Style::detect();
    let code = match cli.command {
        Command::Validate { paths } => validate(&paths, &style),
        Command::Run(cmd) => {
            let reports = Reports {
                junit: cmd.junit.as_deref(),
                summary: cmd.summary.as_deref(),
            };
            run(&cmd.args, false, &reports, &style)
        }
        Command::Next(args) => run(&args, true, &Reports::default(), &style),
        Command::Fill(args) => fill(&args, &style),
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

/// Charge les specs et les options d'exécution ; en cas d'erreur, le code de sortie.
fn prepare(args: &RunArgs, style: &Style) -> Result<(Vec<(PathBuf, Spec)>, exec::Options), u8> {
    let files = discover(&args.paths).map_err(|e| error(&e))?;
    let (specs, invalid) = load_all(&files, style);
    if invalid > 0 {
        eprintln!("{invalid} fichier(s) invalide(s) : aucun test exécuté");
        return Err(ERROR);
    }

    let cli = resolve_cli(&args.cli)
        .map_err(|e| error(&format!("--cli {} : {e}", args.cli.display())))?;
    let options = exec::Options {
        cli,
        timeout: Duration::from_secs(args.timeout),
    };
    Ok((specs, options))
}

/// Rapports demandés en plus de l'affichage.
#[derive(Default)]
struct Reports<'a> {
    junit: Option<&'a Path>,
    summary: Option<&'a Path>,
}

fn run(args: &RunArgs, stop_at_first: bool, reports: &Reports, style: &Style) -> u8 {
    let (specs, options) = match prepare(args, style) {
        Ok(prepared) => prepared,
        Err(code) => return code,
    };

    let total: usize = specs.iter().map(|(_, spec)| spec.tests.len()).sum();
    let mut counts = Counts::default();
    let mut suites = Vec::new();
    for (path, spec) in &specs {
        if !stop_at_first {
            println!("{} — {}", style.dim(&path.display().to_string()), spec.name);
        }
        let mut cases = Vec::new();
        for test in &spec.tests {
            let start = std::time::Instant::now();
            let verdict = judge(test, &options, args.runs);
            if reports.junit.is_some() || reports.summary.is_some() {
                cases.push(junit::Case {
                    name: test.name.clone(),
                    command: command_line(&options, test),
                    seconds: start.elapsed().as_secs_f64(),
                    verdict: verdict.clone(),
                });
            }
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
                    println!(
                        "      {}",
                        style.dim(&format!("$ {}", command_line(&options, test)))
                    );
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
        suites.push(junit::Suite {
            name: spec.name.clone(),
            file: path.display().to_string().replace('\\', "/"),
            cases,
        });
    }

    if let Some(path) = reports.junit
        && let Err(e) = junit::write(path, &suites)
    {
        return error(&format!("--junit {} : {e}", path.display()));
    }
    if let Some(path) = reports.summary
        && let Err(e) = summary::append(path, &suites)
    {
        return error(&format!("--summary {} : {e}", path.display()));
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

fn fill(args: &RunArgs, style: &Style) -> u8 {
    let runs = args.runs.unwrap_or(2);
    let (specs, options) = match prepare(args, style) {
        Ok(prepared) => prepared,
        Err(code) => return code,
    };

    let mut filled = 0;
    let mut refused = 0;
    for (path, spec) in &specs {
        let pending: Vec<(usize, Vec<&'static str>)> = spec
            .tests
            .iter()
            .enumerate()
            .filter_map(|(i, test)| {
                let mut channels = Vec::new();
                if matches!(test.then.stdout, Some(None)) {
                    channels.push("stdout");
                }
                if matches!(test.then.stderr, Some(None)) {
                    channels.push("stderr");
                }
                (!channels.is_empty()).then_some((i, channels))
            })
            .collect();
        if pending.is_empty() {
            continue;
        }

        println!("{} — {}", style.dim(&path.display().to_string()), spec.name);
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => return error(&format!("{} : {e}", path.display())),
        };
        let lines = match fill::pending_lines(&text) {
            Ok(lines) => lines,
            Err(e) => return error(&format!("{} : {e}", path.display())),
        };

        let mut edits = Vec::new();
        let mut names = Vec::new();
        for (i, channels) in pending {
            let test = &spec.tests[i];
            match outputs(test, &channels, runs, &options) {
                Ok(values) => {
                    for (channel, value) in channels.into_iter().zip(values) {
                        let line = match channel {
                            "stdout" => lines.get(i).and_then(|l| l.0),
                            _ => lines.get(i).and_then(|l| l.1),
                        };
                        let Some(line) = line else {
                            refused += 1;
                            println!(
                                "  {} {} : {channel} introuvable dans le fichier",
                                style.red("✗"),
                                test.name
                            );
                            continue;
                        };
                        names.push(format!("{} : {channel}", test.name));
                        edits.push(fill::Edit {
                            test: i,
                            channel,
                            line,
                            value,
                        });
                    }
                }
                Err(reason) => {
                    refused += 1;
                    println!("  {} {}", style.red("✗"), test.name);
                    for line in reason.lines() {
                        println!("      {line}");
                    }
                }
            }
        }
        if edits.is_empty() {
            continue;
        }

        match fill::apply(&text, &edits)
            .and_then(|result| std::fs::write(path, result).map_err(|e| format!("écriture : {e}")))
        {
            Ok(()) => {
                filled += edits.len();
                for name in names {
                    println!("  {} {name} rempli", style.green("✓"));
                }
            }
            Err(e) => {
                refused += edits.len();
                println!("  {} fichier non modifié : {e}", style.red("✗"));
            }
        }
    }

    if filled == 0 && refused == 0 {
        println!("Aucun attendu à remplir.");
        return OK;
    }
    println!();
    println!("{filled} attendu(s) rempli(s), {refused} refusé(s)");
    if refused > 0 { FAILED } else { OK }
}

/// Nombre d'exécutions d'un test : celui demandé (1 par défaut), et au moins 2
/// si une variable doit être stable, pour que cette stabilité soit vérifiée.
fn runs_for(test: &spec::Test, requested: Option<u32>) -> u32 {
    let runs = requested.unwrap_or(1);
    if test.has_stable_vars() {
        runs.max(2)
    } else {
        runs
    }
}

/// Exécute un test `runs` fois : il échoue si une seule exécution échoue.
///
/// L'échec rapporté est celui de la première exécution qui échoue, précédé du
/// nombre d'échecs quand il y a plusieurs exécutions (« échoue à chacune »
/// seulement si `--runs` est demandé). Les variables sans `varies` doivent
/// garder la valeur de la première exécution réussie.
fn judge(test: &spec::Test, options: &exec::Options, requested: Option<u32>) -> Verdict {
    let runs = runs_for(test, requested);
    let mut first_failure = None;
    let mut failed = 0;
    let mut pending = None;
    let mut reference: Option<(u32, template::Bindings)> = None;
    let mut unstable = None;
    for run in 1..=runs {
        let (verdict, bindings) = match exec::run(test, options) {
            Ok(outcome) => check::verdict(&test.then, &outcome),
            Err(e) => (Verdict::Fail(vec![e]), template::Bindings::new()),
        };
        match verdict {
            Verdict::Fail(failures) => {
                failed += 1;
                first_failure.get_or_insert(failures);
                continue;
            }
            Verdict::Pending(channels) => pending = Some(channels),
            Verdict::Pass => {}
        }
        match &reference {
            None => reference = Some((run, bindings)),
            Some((first_run, first)) if unstable.is_none() => {
                unstable = changed(test, *first_run, first, run, &bindings);
            }
            Some(_) => {}
        }
    }
    match (first_failure, unstable, pending) {
        (Some(mut failures), unstable, _) => {
            if failed < runs {
                failures.insert(
                    0,
                    format!("instable : échoue {failed} fois sur {runs} exécutions"),
                );
            } else if runs > 1 && requested.is_some() {
                failures.insert(0, format!("échoue à chacune des {runs} exécutions"));
            }
            failures.extend(unstable);
            Verdict::Fail(failures)
        }
        (None, Some(unstable), _) => Verdict::Fail(vec![unstable]),
        (None, None, Some(channels)) => Verdict::Pending(channels),
        (None, None, None) => Verdict::Pass,
    }
}

/// Première variable stable (sans `varies`) dont la valeur a changé entre deux exécutions.
fn changed(
    test: &spec::Test,
    first_run: u32,
    first: &template::Bindings,
    run: u32,
    bindings: &template::Bindings,
) -> Option<String> {
    test.then
        .vars
        .iter()
        .filter(|(_, var)| !var.varies)
        .find_map(|(name, _)| {
            let (a, b) = (first.get(name)?, bindings.get(name)?);
            (a != b).then(|| {
                format!(
                    "valeur instable : « {name} » vaut « {a} » à l'exécution {first_run}, \
                     « {b} » à l'exécution {run} (déclare-la varies: true si c'est voulu)"
                )
            })
        })
}

/// Exécute un test `runs` fois et renvoie la sortie de chaque canal à remplir.
///
/// Refuse si le test échoue déjà sur ses autres attendus, si la sortie change
/// d'une exécution à l'autre ou si elle n'est pas du texte UTF-8.
fn outputs(
    test: &spec::Test,
    channels: &[&str],
    runs: u32,
    options: &exec::Options,
) -> Result<Vec<String>, String> {
    let mut first: Option<exec::Outcome> = None;
    for _ in 0..runs {
        let outcome = exec::run(test, options)?;
        if let Verdict::Fail(failures) = check::verdict(&test.then, &outcome).0 {
            return Err(format!(
                "le test échoue déjà, rien n'est rempli :\n{}",
                failures.join("\n")
            ));
        }
        match &first {
            None => first = Some(outcome),
            Some(reference) => {
                for channel in channels {
                    let same = match *channel {
                        "stdout" => reference.stdout == outcome.stdout,
                        _ => reference.stderr == outcome.stderr,
                    };
                    if !same {
                        return Err(format!(
                            "{channel} : sortie différente d'une exécution à l'autre, rien n'est rempli"
                        ));
                    }
                }
            }
        }
    }
    let outcome = first.expect("au moins une exécution");
    channels
        .iter()
        .map(|channel| {
            let bytes = match *channel {
                "stdout" => outcome.stdout.clone(),
                _ => outcome.stderr.clone(),
            };
            String::from_utf8(bytes)
                .map_err(|_| format!("{channel} : sortie qui n'est pas du texte UTF-8"))
        })
        .collect()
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

/// Chemin absolu du CLI testé.
///
/// Un nom seul (`pimo`) est cherché dans le PATH, comme le ferait un shell ;
/// tout autre chemin (`./pimo`, `target/debug/pimo`) désigne un fichier.
fn resolve_cli(cli: &Path) -> Result<PathBuf, String> {
    if cli.components().count() > 1 || cli.is_absolute() {
        return if cli.is_file() {
            Ok(std::path::absolute(cli).unwrap_or_else(|_| cli.to_path_buf()))
        } else {
            Err("fichier introuvable".into())
        };
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(cli);
        if candidate.is_file() {
            return Ok(candidate);
        }
        if cfg!(windows) && cli.extension().is_none() {
            let exe = candidate.with_extension("exe");
            if exe.is_file() {
                return Ok(exe);
            }
        }
    }
    Err("introuvable dans le PATH".into())
}

/// Ligne de commande affichée dans les rapports : `pimo --seed 1`.
fn command_line(options: &exec::Options, test: &spec::Test) -> String {
    let name = options
        .cli
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let args = shlex::try_join(test.when.iter().map(String::as_str))
        .unwrap_or_else(|_| test.when.join(" "));
    if args.is_empty() {
        name
    } else {
        format!("{name} {args}")
    }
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
    // `./a.clispec.yaml` s'affiche `a.clispec.yaml`.
    for file in &mut files {
        if let Ok(stripped) = file.strip_prefix(".") {
            *file = stripped.to_path_buf();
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
