//! `clispec` : exécute des spécifications comportementales de CLI écrites en YAML.

mod check;
mod context;
mod exec;
mod fill;
mod junit;
mod messages;
mod spec;
mod summary;
mod template;

use std::collections::BTreeMap;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::{Args, Parser, Subcommand};

use crate::check::Verdict;
use crate::context::count;
use crate::spec::{Boundary, Spec};

/// Extension des fichiers de spec.
const EXTENSION: &str = ".clispec.yaml";

/// Délai maximal d'une exécution, en secondes.
const DEFAULT_TIMEOUT: u64 = 10;

/// Exécutions au bout desquelles une variable `varies: random` toujours égale
/// est jugée constante. À ce nombre, un pile ou face correct n'est accusé à tort
/// que 2 fois sur un million.
const MAX_RUNS_TO_VARY: u32 = 20;

/// Codes de sortie.
const OK: u8 = 0;
const FAILED: u8 = 1;
const ERROR: u8 = 2;

#[derive(Parser)]
#[command(
    version,
    about = "Runs behavioral specifications of command-line tools",
    after_help = "Spec format: run `clispec schema`, or see https://github.com/adrienaury/clispec"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check that spec files are well-formed.
    Validate {
        /// *.clispec.yaml files, or directories to search.
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,
        #[command(flatten)]
        strict: StrictArgs,
    },
    /// Run all tests, in path order.
    Run(RunCommand),
    /// Show only the first failing test: the next thing to implement.
    Next(NextCommand),
    /// Write actual output into the specs where `stdout:` or `stderr:` is left empty.
    Fill(RunArgs),
    /// Print the JSON Schema of the spec format (*.clispec.yaml).
    Schema,
}

#[derive(Args)]
struct RunCommand {
    #[command(flatten)]
    args: RunArgs,
    #[command(flatten)]
    strict: StrictArgs,
    #[command(flatten)]
    trace: TraceArgs,
    /// Also write a JUnit XML report to this file (for CI).
    #[arg(long, value_name = "FILE")]
    junit: Option<PathBuf>,
    /// Append a Markdown summary to this file
    /// (for example `$GITHUB_STEP_SUMMARY` on GitHub Actions).
    #[arg(long, value_name = "FILE")]
    summary: Option<PathBuf>,
}

#[derive(Args)]
struct NextCommand {
    #[command(flatten)]
    args: RunArgs,
    #[command(flatten)]
    trace: TraceArgs,
}

#[derive(Args, Default, Clone, Copy)]
struct TraceArgs {
    /// Show each failure in detail: environment, outputs and list of files.
    /// Very long outputs are truncated.
    #[arg(long)]
    trace: bool,
}

#[derive(Args, Default)]
struct StrictArgs {
    /// Refuse uncontrolled boundaries (`given.uncontrolled`):
    /// a spec that declares any is invalid.
    #[arg(long)]
    strict: bool,
    /// With --strict, a boundary to accept anyway (repeatable).
    #[arg(long, value_name = "BOUNDARY", requires = "strict")]
    allow: Vec<Boundary>,
}

impl StrictArgs {
    /// Dérogations de la spec que --strict refuse.
    fn refused(&self, spec: &Spec) -> Vec<String> {
        if !self.strict {
            return Vec::new();
        }
        let mut errors = Vec::new();
        for (i, test) in spec.tests.iter().enumerate() {
            for (boundary, reason) in &test.given.uncontrolled {
                if !self.allow.contains(boundary) {
                    errors.push(format!(
                        "/tests/{i}/given/uncontrolled/{boundary}: refused by --strict (reason: {})",
                        reason.trim()
                    ));
                }
            }
        }
        errors
    }
}

#[derive(Args)]
struct RunArgs {
    /// *.clispec.yaml files, or directories to search.
    #[arg(default_value = ".")]
    paths: Vec<PathBuf>,
    /// CLI under test: a path (`target/debug/pimo`) or a name looked up in PATH (`pimo`).
    #[arg(long, value_name = "CLI")]
    cli: PathBuf,
    /// Time limit for one run, in seconds.
    #[arg(long, default_value_t = DEFAULT_TIMEOUT, value_name = "SECONDS", value_parser = seconds)]
    timeout: u64,
    /// Number of runs per test (default: 1 for run and next, 2 for fill).
    /// A test fails if any run fails, which reveals unstable tests.
    /// A test with a stable variable (without `varies`) runs at least twice;
    /// one with a `varies: random` variable, until its value changes (20 runs at most).
    #[arg(long, value_name = "N", value_parser = at_least_one)]
    runs: Option<u32>,
}

fn seconds(text: &str) -> Result<u64, String> {
    text.parse()
        .map_err(|_| "expected a whole number of seconds".into())
}

fn at_least_one(text: &str) -> Result<u32, String> {
    text.parse()
        .ok()
        .filter(|n| *n >= 1)
        .ok_or_else(|| "expected a whole number, 1 or more".into())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let style = Style::detect();
    let code = match cli.command {
        Command::Validate { paths, strict } => validate(&paths, &strict, &style),
        Command::Run(cmd) => {
            let reports = Reports {
                junit: cmd.junit.as_deref(),
                summary: cmd.summary.as_deref(),
            };
            run(&cmd.args, &cmd.strict, cmd.trace, false, &reports, &style)
        }
        Command::Next(cmd) => run(
            &cmd.args,
            &StrictArgs::default(),
            cmd.trace,
            true,
            &Reports::default(),
            &style,
        ),
        Command::Fill(args) => fill(&args, &style),
        Command::Schema => schema(),
    };
    ExitCode::from(code)
}

fn schema() -> u8 {
    use std::io::{ErrorKind, Write};
    let mut out = std::io::stdout().lock();
    match out
        .write_all(spec::SCHEMA.as_bytes())
        .and_then(|()| out.flush())
    {
        Ok(()) => OK,
        // Le lecteur a fermé le tube (`clispec schema | head`) : il a ce qu'il voulait.
        Err(e) if e.kind() == ErrorKind::BrokenPipe => OK,
        Err(e) => error(&format!("cannot write to stdout: {}", messages::io(&e))),
    }
}

fn validate(paths: &[PathBuf], strict: &StrictArgs, style: &Style) -> u8 {
    let files = match discover(paths) {
        Ok(files) => files,
        Err(e) => return error(&e),
    };
    let (specs, invalid) = load_all(&files, strict, style);
    if invalid > 0 {
        eprintln!("{invalid} of {} invalid", count(files.len(), "file"));
        FAILED
    } else {
        println!("{}", count(files.len(), "valid file"));
        if let Some(line) = derogations(&specs) {
            println!("{line}");
        }
        OK
    }
}

/// Charge les specs et les options d'exécution ; en cas d'erreur, le code de sortie.
fn prepare(
    args: &RunArgs,
    strict: &StrictArgs,
    style: &Style,
) -> Result<(Vec<(PathBuf, Spec)>, exec::Options), u8> {
    let files = discover(&args.paths).map_err(|e| error(&e))?;
    let (specs, invalid) = load_all(&files, strict, style);
    if invalid > 0 {
        eprintln!("{}: no test was run", count(invalid, "invalid file"));
        return Err(ERROR);
    }

    let cli =
        resolve_cli(&args.cli).map_err(|e| error(&format!("--cli {}: {e}", args.cli.display())))?;
    let options = exec::Options {
        cli,
        timeout: Duration::from_secs(args.timeout),
        list_files: false,
    };
    Ok((specs, options))
}

/// Rapports demandés en plus de l'affichage.
#[derive(Default)]
struct Reports<'a> {
    junit: Option<&'a Path>,
    summary: Option<&'a Path>,
}

fn run(
    args: &RunArgs,
    strict: &StrictArgs,
    TraceArgs { trace }: TraceArgs,
    stop_at_first: bool,
    reports: &Reports,
    style: &Style,
) -> u8 {
    let (specs, mut options) = match prepare(args, strict, style) {
        Ok(prepared) => prepared,
        Err(code) => return code,
    };
    options.list_files = trace;

    let total: usize = specs.iter().map(|(_, spec)| spec.tests.len()).sum();
    let mut counts = Counts::default();
    let mut suites = Vec::new();
    let mut first_failure = None;
    for (path, spec) in &specs {
        if !stop_at_first {
            println!("{} — {}", style.dim(&path.display().to_string()), spec.name);
        }
        let mut cases = Vec::new();
        for test in &spec.tests {
            let start = std::time::Instant::now();
            let (verdict, outcome) = judge(test, &options, args.runs);
            let context = outcome
                .as_ref()
                .map(|outcome| context::unchecked_outputs(test, outcome))
                .unwrap_or_default();
            if reports.junit.is_some() || reports.summary.is_some() {
                cases.push(junit::Case {
                    name: test.name.clone(),
                    command: command_line(&options, test),
                    seconds: start.elapsed().as_secs_f64(),
                    verdict: verdict.clone(),
                    context: context.clone(),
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
                            style.dim(&format!("({} to fill)", channels.join(", ")))
                        );
                    }
                }
                Verdict::Fail(failures) => {
                    counts.failed += 1;
                    first_failure.get_or_insert(path);
                    if stop_at_first {
                        println!("Next test to make pass:\n");
                        println!("{} — {}", style.dim(&path.display().to_string()), spec.name);
                    }
                    println!("  {} {}", style.red("✗"), test.name);
                    println!(
                        "      {}",
                        style.dim(&format!("$ {}", command_line(&options, test)))
                    );
                    let details = match &outcome {
                        Some(outcome) if trace => context::trace(test, &options.cli, outcome),
                        _ => context,
                    };
                    for line in failures
                        .iter()
                        .chain(&details)
                        .flat_map(|text| text.lines())
                    {
                        println!("      {line}");
                    }
                    if stop_at_first {
                        println!(
                            "\nPassing before this one: {} of {total}.",
                            counts.passed + counts.pending
                        );
                        if !trace {
                            suggest_trace(args, path);
                        }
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
        return error(&format!(
            "--junit {}: {}",
            path.display(),
            messages::io_write(&e)
        ));
    }
    if let Some(path) = reports.summary
        && let Err(e) = summary::append(path, &suites, derogations(&specs).as_deref())
    {
        return error(&format!(
            "--summary {}: {}",
            path.display(),
            messages::io_write(&e)
        ));
    }

    if stop_at_first {
        println!("All tests pass ({total}).");
        return OK;
    }
    println!();
    println!(
        "{} passed, {} failed, {} to fill, {total} total",
        counts.passed, counts.failed, counts.pending
    );
    if let Some(line) = derogations(&specs) {
        println!("{line}");
    }
    if let Some(path) = first_failure {
        if !trace {
            suggest_trace(args, path);
        }
        return FAILED;
    }
    OK
}

/// Indique sur stderr, hors du rapport, comment détailler le premier échec :
/// c'est celui que `next` trouve dans ce fichier.
fn suggest_trace(args: &RunArgs, path: &Path) {
    let mut words = vec![
        "clispec".to_owned(),
        "next".into(),
        path.display().to_string(),
        "--cli".into(),
        args.cli.display().to_string(),
    ];
    if args.timeout != DEFAULT_TIMEOUT {
        words.extend(["--timeout".into(), args.timeout.to_string()]);
    }
    if let Some(runs) = args.runs {
        words.extend(["--runs".into(), runs.to_string()]);
    }
    words.push("--trace".into());
    let command =
        shlex::try_join(words.iter().map(String::as_str)).unwrap_or_else(|_| words.join(" "));
    eprintln!("To see the first failure in detail: {command}");
}

/// Bilan des dérogations : une par test et par frontière non contrôlée ; `None` sans dérogation.
fn derogations(specs: &[(PathBuf, Spec)]) -> Option<String> {
    let mut counts = BTreeMap::new();
    for boundary in specs
        .iter()
        .flat_map(|(_, spec)| &spec.tests)
        .flat_map(|test| test.given.uncontrolled.keys())
    {
        *counts.entry(boundary).or_insert(0) += 1;
    }
    if counts.is_empty() {
        return None;
    }
    let total: usize = counts.values().sum();
    let details: Vec<String> = counts.iter().map(|(b, n)| format!("{b}: {n}")).collect();
    Some(format!(
        "Uncontrolled boundaries: {total} ({})",
        details.join(", ")
    ))
}

fn fill(args: &RunArgs, style: &Style) -> u8 {
    let runs = args.runs.unwrap_or(2);
    let (specs, options) = match prepare(args, &StrictArgs::default(), style) {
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
        let text = match messages::read_text(path) {
            Ok(text) => text,
            Err(e) => return error(&format!("{}: {e}", path.display())),
        };
        let lines = match fill::pending_lines(&text) {
            Ok(lines) => lines,
            Err(e) => return error(&format!("{}: {e}", path.display())),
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
                                "  {} {}: {channel} not found in the file",
                                style.red("✗"),
                                test.name
                            );
                            continue;
                        };
                        names.push(format!("{}: {channel}", test.name));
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

        match fill::apply(&text, &edits).and_then(|result| {
            std::fs::write(path, result)
                .map_err(|e| format!("cannot write: {}", messages::io_write(&e)))
        }) {
            Ok(()) => {
                filled += edits.len();
                for name in names {
                    println!("  {} {name} filled", style.green("✓"));
                }
            }
            Err(e) => {
                refused += edits.len();
                println!("  {} file not modified: {e}", style.red("✗"));
            }
        }
    }

    if filled == 0 && refused == 0 {
        println!("Nothing to fill.");
        return OK;
    }
    println!();
    println!("{filled} filled, {refused} refused");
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

/// Fuseaux essayés en plus de celui de l'hôte. Ils ont 25 h d'écart : à tout
/// instant leurs dates diffèrent, donc l'une au moins diffère de celle de l'hôte.
const TIME_ZONES: [&str; 2] = ["Pacific/Kiritimati", "Pacific/Pago_Pago"];

/// Relances, avec et sans `TZ`, avant d'accuser le fuseau horaire.
const TIME_ZONE_CONFIRMATIONS: u32 = 3;

/// Fuseaux à essayer pour un test : aucun s'il contrôle déjà cette frontière.
fn time_zones(test: &spec::Test) -> &'static [&'static str] {
    let declared = test
        .given
        .env
        .keys()
        .any(|name| name == exec::TZ || (cfg!(windows) && name.eq_ignore_ascii_case(exec::TZ)));
    if declared { &[] } else { &TIME_ZONES }
}

/// Juge un test, puis, s'il réussit, vérifie qu'il ne dépend pas du fuseau horaire.
///
/// Renvoie aussi, pour un échec, l'exécution qu'il décrit.
fn judge(
    test: &spec::Test,
    options: &exec::Options,
    requested: Option<u32>,
) -> (Verdict, Option<exec::Outcome>) {
    let repeated = repeat(test, options, requested);
    if let (Verdict::Pass | Verdict::Pending(_), Some(reference)) =
        (&repeated.verdict, &repeated.reference)
        && let Some((failures, outcome)) =
            time_zone_dependency(test, options, reference, repeated.runs)
    {
        return (Verdict::Fail(failures), outcome);
    }
    (repeated.verdict, repeated.shown)
}

/// Relance un test qui réussit avec d'autres fuseaux : le résultat doit rester le même.
///
/// Avant d'accuser le fuseau, l'écart est confirmé en alternant des exécutions
/// sans et avec `TZ` : un test instable pour une autre raison est signalé comme tel.
fn time_zone_dependency(
    test: &spec::Test,
    options: &exec::Options,
    reference: &Observed,
    mut runs: u32,
) -> Option<(Vec<String>, Option<exec::Outcome>)> {
    let mut failed = 0;
    let mut attempt = |zone| {
        runs += 1;
        let result = differs(test, options, reference, zone, runs);
        failed += u32::from(result.is_some());
        (result, failed, runs)
    };
    let unstable = |(mut failures, outcome): Difference, failed: u32, runs: u32| {
        failures.insert(0, format!("unstable: failed {failed} of {runs} runs"));
        Some((failures, outcome))
    };
    for zone in time_zones(test) {
        let (Some((mut failures, outcome)), ..) = attempt(Some(zone)) else {
            continue;
        };
        for _ in 0..TIME_ZONE_CONFIRMATIONS {
            if let (Some(difference), failed, runs) = attempt(None) {
                return unstable(difference, failed, runs);
            }
            if let (None, failed, runs) = attempt(Some(zone)) {
                return unstable((failures, outcome), failed, runs);
            }
        }
        failures.insert(
            0,
            format!(
                "depends on the time zone of the host: different result with TZ={zone} \
                 (make the CLI independent of it, or control it: declare TZ in given.env)"
            ),
        );
        return Some((failures, outcome));
    }
    None
}

/// Ce qui ne va pas dans une exécution, et cette exécution.
type Difference = (Vec<String>, Option<exec::Outcome>);

/// Relance un test qui a réussi ; `None` s'il réussit encore, avec les mêmes valeurs stables.
fn differs(
    test: &spec::Test,
    options: &exec::Options,
    reference: &Observed,
    zone: Option<&'static str>,
    run: u32,
) -> Option<Difference> {
    let (verdict, observed, outcome) = attempt(test, options, zone, run);
    let failures = match verdict {
        Verdict::Fail(failures) => failures,
        _ if zone.is_none() => vec![changed(test, reference, &observed)?],
        _ => {
            let (name, a, b) = first_change(test, reference, &observed)?;
            vec![format!("`{name}` is \"{a}\" without TZ, \"{b}\" with it")]
        }
    };
    Some((failures, outcome))
}

/// Exécute un test une fois et le compare à ses attendus.
fn attempt(
    test: &spec::Test,
    options: &exec::Options,
    zone: Option<&'static str>,
    run: u32,
) -> (Verdict, Observed, Option<exec::Outcome>) {
    match exec::run(test, options, zone) {
        Ok(outcome) => {
            let (verdict, mut bindings) = check::verdict(&test.then, &outcome);
            for value in bindings.values_mut() {
                *value = outcome.without_dir_name(value);
            }
            (verdict, Observed { run, bindings }, Some(outcome))
        }
        Err(e) => (Verdict::Fail(vec![e]), Observed::default(), None),
    }
}

/// Bilan des exécutions d'un test, dans l'environnement qu'il déclare.
struct Repeated {
    verdict: Verdict,
    /// Pour un échec, l'exécution qu'il décrit.
    shown: Option<exec::Outcome>,
    /// Première exécution réussie.
    reference: Option<Observed>,
    runs: u32,
}

/// Exécute un test `runs` fois : il échoue si une seule exécution échoue.
///
/// L'échec rapporté est celui de la première exécution qui échoue, précédé du
/// nombre d'échecs quand il y a plusieurs exécutions (« échoue à chacune »
/// seulement si `--runs` est demandé). Les variables sans `varies` doivent
/// garder la valeur de la première exécution réussie. Celles qui dépendent de
/// `random` doivent au contraire changer au moins une fois : tant qu'une seule
/// ne l'a pas fait et que rien n'a échoué, le test est relancé, jusqu'à
/// `MAX_RUNS_TO_VARY` exécutions.
fn repeat(test: &spec::Test, options: &exec::Options, requested: Option<u32>) -> Repeated {
    let minimum = runs_for(test, requested);
    let mut constant = test.random_vars();
    let mut runs = 0;
    let mut first_failure = None;
    let mut failed = 0;
    let mut pending = None;
    let mut reference: Option<Observed> = None;
    let mut unstable = None;
    let mut shown = None;
    while runs < minimum
        || (runs < MAX_RUNS_TO_VARY
            && !constant.is_empty()
            && first_failure.is_none()
            && unstable.is_none())
    {
        runs += 1;
        let (verdict, observed, outcome) = attempt(test, options, None, runs);
        match verdict {
            Verdict::Fail(failures) => {
                failed += 1;
                if first_failure.is_none() {
                    first_failure = Some(failures);
                    shown = outcome;
                }
                continue;
            }
            Verdict::Pending(channels) => pending = Some(channels),
            Verdict::Pass => {}
        }
        match &reference {
            None => {
                reference = Some(observed);
                // Montrée si une variable reste constante ; un échec la remplace.
                if !constant.is_empty() && first_failure.is_none() {
                    shown = outcome;
                }
            }
            Some(first) => {
                constant.retain(|name| first.bindings.get(*name) == observed.bindings.get(*name));
                if unstable.is_none() {
                    unstable = changed(test, first, &observed);
                    if unstable.is_some() && first_failure.is_none() {
                        shown = outcome;
                    }
                }
            }
        }
    }
    // Un test qui échoue déjà n'a pas été relancé assez pour conclure.
    let constant: Vec<String> = match &reference {
        Some(first) if first_failure.is_none() && unstable.is_none() => constant
            .iter()
            .filter_map(|name| Some(never_changed(name, first.bindings.get(*name)?, runs)))
            .collect(),
        _ => Vec::new(),
    };
    let verdict = match (first_failure, unstable, pending) {
        (Some(mut failures), unstable, _) => {
            if failed < runs {
                failures.insert(0, format!("unstable: failed {failed} of {runs} runs"));
            } else if runs > 1 && requested.is_some() {
                failures.insert(0, format!("failed all {runs} runs"));
            }
            failures.extend(unstable);
            Verdict::Fail(failures)
        }
        (None, Some(unstable), _) => Verdict::Fail(vec![unstable]),
        (None, None, _) if !constant.is_empty() => Verdict::Fail(constant),
        (None, None, Some(channels)) => Verdict::Pending(channels),
        (None, None, None) => Verdict::Pass,
    };
    Repeated {
        verdict,
        shown,
        reference,
        runs,
    }
}

/// Ce qu'on compare d'une exécution à l'autre.
#[derive(Default)]
struct Observed {
    run: u32,
    bindings: template::Bindings,
}

/// Première variable stable (sans `varies`) qui a changé entre deux exécutions.
fn changed(test: &spec::Test, first: &Observed, other: &Observed) -> Option<String> {
    let (first_run, run) = (first.run, other.run);
    let (name, a, b) = first_change(test, first, other)?;
    Some(format!(
        "unstable value: `{name}` is \"{a}\" in run {first_run}, \
         \"{b}\" in run {run} \
         (make this output deterministic; if it depends on randomness or \
         the clock, control them with an input, or declare them in \
         given.uncontrolled and reference them with varies)"
    ))
}

/// Nom et valeurs, bornées, de la première variable stable qui diffère.
fn first_change<'a>(
    test: &'a spec::Test,
    first: &Observed,
    other: &Observed,
) -> Option<(&'a str, String, String)> {
    test.then
        .vars
        .iter()
        .filter(|(_, var)| var.varies.is_empty())
        .find_map(|(name, _)| {
            let (a, b) = (first.bindings.get(name)?, other.bindings.get(name)?);
            (a != b).then(|| {
                (
                    name.as_str(),
                    context::clip_value(a),
                    context::clip_value(b),
                )
            })
        })
}

/// Message pour une variable `varies: random` qui a gardé la même valeur.
fn never_changed(name: &str, value: &str, runs: u32) -> String {
    format!(
        "constant value: `{name}` is \"{}\" in all {runs} runs, but it is declared \
         varies: random (make the CLI draw it at random; if it must be fixed, write it \
         in the template or remove varies)",
        context::clip_value(value)
    )
}

/// Exécute un test `runs` fois et renvoie la sortie de chaque canal à remplir.
///
/// Refuse si le test échoue déjà sur ses autres attendus, si la sortie change
/// d'une exécution à l'autre ou avec le fuseau horaire, ou si elle n'est pas du texte UTF-8.
fn outputs(
    test: &spec::Test,
    channels: &[&str],
    runs: u32,
    options: &exec::Options,
) -> Result<Vec<String>, String> {
    let mut first: Option<exec::Outcome> = None;
    let zones = time_zones(test).iter().map(|zone| Some(*zone));
    for zone in (0..runs).map(|_| None).chain(zones) {
        let outcome = exec::run(test, options, zone)?;
        if let Verdict::Fail(failures) = check::verdict(&test.then, &outcome).0 {
            let reason = match zone {
                None => "the test already fails".to_owned(),
                Some(zone) => format!("the test fails with TZ={zone} (declare TZ in given.env)"),
            };
            return Err(format!(
                "{reason}, nothing was filled:\n{}",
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
                        return Err(match zone {
                            None => format!(
                                "{channel}: output differs from one run to the next, \
                                 nothing was filled"
                            ),
                            Some(zone) => format!(
                                "{channel}: output differs with TZ={zone}, nothing was filled \
                                 (make the CLI independent of the time zone, or declare TZ \
                                 in given.env)"
                            ),
                        });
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
            String::from_utf8(bytes).map_err(|_| format!("{channel}: output is not UTF-8 text"))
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
fn load_all(
    files: &[PathBuf],
    strict: &StrictArgs,
    style: &Style,
) -> (Vec<(PathBuf, Spec)>, usize) {
    let mut specs = Vec::new();
    let mut invalid = 0;
    for path in files {
        let loaded = spec::load(path).and_then(|spec| {
            let refused = strict.refused(&spec);
            if refused.is_empty() {
                Ok(spec)
            } else {
                Err(refused)
            }
        });
        match loaded {
            Ok(spec) => specs.push((path.clone(), spec)),
            Err(errors) => {
                invalid += 1;
                eprintln!("{} {}", style.red("✗"), path.display());
                for line in errors.iter().flat_map(|e| e.lines()) {
                    eprintln!("    {line}");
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
            Err("file not found".into())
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
    Err("not found in PATH".into())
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
            walk(path, &mut files)
                .map_err(|e| format!("{}: {}", path.display(), messages::io(&e)))?;
        } else if path.is_file() {
            files.push(path.clone());
        } else {
            return Err(format!("{}: not found", path.display()));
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
        return Err(format!("no *{EXTENSION} file found"));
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
    eprintln!("error: {message}");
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
