//! Comparaison d'une exécution avec les attendus d'un test.

use similar::TextDiff;

use crate::exec::{FileState, Outcome};
use crate::spec::{Text, Then};
use crate::template::{self, Bindings, Mismatch};

/// Résultat d'un test.
#[derive(Clone)]
pub enum Verdict {
    /// Tous les attendus sont respectés.
    Pass,
    /// Attendus respectés, mais certains restent à remplir (`clispec fill`).
    Pending(Vec<String>),
    /// Au moins un attendu n'est pas respecté.
    Fail(Vec<String>),
}

/// Compare une exécution aux attendus ; renvoie aussi la valeur des variables des modèles.
pub fn verdict(then: &Then, outcome: &Outcome) -> (Verdict, Bindings) {
    let mut failures = Vec::new();
    let mut pending = Vec::new();
    // Les modèles sont comparés ensemble, à la fin : leurs variables sont communes.
    let mut templates: Vec<template::Output> = Vec::new();

    if let Some(expected) = then.exit
        && outcome.code != Some(expected)
    {
        let got = match outcome.code {
            Some(code) => code.to_string(),
            None => "aucun (processus tué par un signal)".into(),
        };
        failures.push(format!("exit : attendu {expected}, obtenu {got}"));
    }

    for (channel, expected, actual) in [
        ("stdout", &then.stdout, &outcome.stdout),
        ("stderr", &then.stderr, &outcome.stderr),
    ] {
        match expected {
            None => {}
            Some(None) => pending.push(channel.to_owned()),
            Some(Some(Text::Template { template })) => templates.push(template::Output {
                label: channel.to_owned(),
                template,
                text: String::from_utf8_lossy(actual).into_owned(),
            }),
            Some(Some(text)) => {
                if let Some(message) = compare(text, &String::from_utf8_lossy(actual)) {
                    failures.push(format!("{channel} : {message}"));
                }
            }
        }
    }

    for (name, expected) in &then.files {
        let actual = outcome.files.get(name).unwrap_or(&FileState::Absent);
        match (expected, actual) {
            (_, FileState::Outside) => failures.push(format!(
                "fichier {name} : lien qui sort du répertoire du test, non lu"
            )),
            (None, FileState::Absent) => {}
            (None, FileState::Content(_)) => {
                failures.push(format!("fichier {name} : ne devrait pas exister"))
            }
            (Some(_), FileState::Absent) => failures.push(format!("fichier {name} : absent")),
            (Some(Text::Template { template }), FileState::Content(content)) => {
                templates.push(template::Output {
                    label: format!("fichier {name}"),
                    template,
                    text: String::from_utf8_lossy(content).into_owned(),
                })
            }
            (Some(text), FileState::Content(content)) => {
                if let Some(message) = compare(text, &String::from_utf8_lossy(content)) {
                    failures.push(format!("fichier {name} : {message}"));
                }
            }
        }
    }

    let mut bindings = Bindings::new();
    if !templates.is_empty() {
        let outputs = templates;
        match template::check(&outputs, &then.vars) {
            Ok(found) => bindings = found,
            Err(Mismatch::Shape { output, expected }) => failures.push(format!(
                "{} : {}",
                outputs[output].label,
                diff_with(
                    "ne correspond pas au modèle",
                    "modèle",
                    &expected,
                    "obtenu",
                    &outputs[output].text
                )
            )),
            Err(Mismatch::Conflict(message)) => {
                failures.push(format!("variables incohérentes : {message}"))
            }
            Err(Mismatch::TooComplex) => failures.push(
                "modèles trop ambigus pour être comparés : précise les domaines des variables"
                    .into(),
            ),
        }
    }

    let verdict = if !failures.is_empty() {
        Verdict::Fail(failures)
    } else if !pending.is_empty() {
        Verdict::Pending(pending)
    } else {
        Verdict::Pass
    };
    (verdict, bindings)
}

/// Sorties vérifiées seulement en partie (`contains`, `regex`) : emplacement → texte entier.
///
/// Ce que ces attendus ne vérifient pas peut changer d'une exécution à l'autre
/// sans faire échouer le test : on compare donc ces sorties entre elles.
pub fn partial_outputs(then: &Then, outcome: &Outcome) -> Vec<(String, String)> {
    let mut outputs = Vec::new();
    let mut push = |label: String, bytes: &[u8]| {
        let text = String::from_utf8_lossy(bytes);
        outputs.push((label, outcome.without_dir_name(&text)));
    };
    for (channel, expected, actual) in [
        ("stdout", &then.stdout, &outcome.stdout),
        ("stderr", &then.stderr, &outcome.stderr),
    ] {
        if matches!(expected, Some(Some(text)) if text.is_partial()) {
            push(channel.to_owned(), actual);
        }
    }
    for (name, expected) in &then.files {
        if matches!(expected, Some(text) if text.is_partial())
            && let Some(FileState::Content(content)) = outcome.files.get(name)
        {
            push(format!("fichier {name}"), content);
        }
    }
    outputs
}

/// Première sortie qui diffère entre deux exécutions, avec son diff.
pub fn unstable_output(
    first_run: u32,
    first: &[(String, String)],
    run: u32,
    outputs: &[(String, String)],
) -> Option<String> {
    first
        .iter()
        .zip(outputs)
        .find(|((_, a), (_, b))| a != b)
        .map(|((label, a), (_, b))| {
            format!(
                "{label} : {}\ncontrôle la frontière dont cette sortie dépend, ou déclare-la \
                 dans given.uncontrolled",
                diff_with(
                    "la sortie change d'une exécution à l'autre",
                    &format!("exécution {first_run}"),
                    a,
                    &format!("exécution {run}"),
                    b
                )
            )
        })
}

/// `None` si le texte correspond, sinon l'explication de l'écart.
pub fn compare(expected: &Text, actual: &str) -> Option<String> {
    match expected {
        Text::Exact(expected) if expected == actual => None,
        Text::Exact(expected) => Some(diff(expected, actual)),
        Text::Contains { contains } if actual.contains(contains.as_str()) => None,
        Text::Contains { contains } => Some(format!(
            "devrait contenir « {contains} »\n{}",
            quote(actual)
        )),
        Text::Regex { regex } => match regex::Regex::new(regex) {
            Ok(re) if re.is_match(actual) => None,
            Ok(_) => Some(format!(
                "devrait correspondre à /{regex}/\n{}",
                quote(actual)
            )),
            Err(e) => Some(format!("expression invalide : {e}")),
        },
        Text::Template { .. } => Some("modèle comparé hors de son test".into()),
    }
}

fn diff(expected: &str, actual: &str) -> String {
    diff_with(
        "différent de l'attendu",
        "attendu",
        expected,
        "obtenu",
        actual,
    )
}

fn diff_with(title: &str, old_label: &str, old: &str, new_label: &str, new: &str) -> String {
    let diff = TextDiff::from_lines(old, new);
    let body = diff
        .unified_diff()
        .context_radius(3)
        .header(old_label, new_label)
        .to_string();
    format!("{title}\n{}", body.trim_end())
}

fn quote(actual: &str) -> String {
    if actual.is_empty() {
        return "  (sortie vide)".into();
    }
    let mut out = String::from("  obtenu :");
    for line in actual.lines() {
        out.push_str("\n  | ");
        out.push_str(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exact(s: &str) -> Text {
        Text::Exact(s.into())
    }

    #[test]
    fn exact_match_is_byte_for_byte() {
        assert!(compare(&exact("3\n"), "3\n").is_none());
        assert!(compare(&exact("3"), "3\n").is_some());
    }

    #[test]
    fn diff_shows_both_sides() {
        let message = compare(&exact("a\nb\n"), "a\nc\n").unwrap();
        assert!(message.contains("-b"), "{message}");
        assert!(message.contains("+c"), "{message}");
    }

    #[test]
    fn contains_and_regex() {
        let contains = Text::Contains {
            contains: "missing".into(),
        };
        assert!(compare(&contains, "file missing.txt").is_none());
        assert!(compare(&contains, "ok").is_some());
        let regex = Text::Regex {
            regex: r"^v\d+".into(),
        };
        assert!(compare(&regex, "v12\n").is_none());
        assert!(compare(&regex, "x v12").is_some());
    }

    fn outcome(code: i32, stdout: &str) -> Outcome {
        Outcome {
            code: Some(code),
            stdout: stdout.as_bytes().to_vec(),
            stderr: Vec::new(),
            files: Default::default(),
            dir_name: String::new(),
        }
    }

    #[test]
    fn verdicts() {
        let then = Then {
            exit: Some(0),
            stdout: Some(Some(exact("ok\n"))),
            ..Default::default()
        };
        assert!(matches!(
            verdict(&then, &outcome(0, "ok\n")).0,
            Verdict::Pass
        ));
        let Verdict::Fail(failures) = verdict(&then, &outcome(1, "ko\n")).0 else {
            panic!("échec attendu");
        };
        assert_eq!(failures.len(), 2);

        let pending = Then {
            stdout: Some(None),
            ..Default::default()
        };
        assert!(matches!(
            verdict(&pending, &outcome(0, "x")).0,
            Verdict::Pending(_)
        ));
    }

    #[test]
    fn files() {
        let mut then = Then::default();
        then.files.insert("absent.txt".into(), None);
        then.files.insert("out.txt".into(), Some(exact("2\n")));
        let mut run = outcome(0, "");
        run.files
            .insert("absent.txt".into(), FileState::Content(b"x".to_vec()));
        run.files.insert("out.txt".into(), FileState::Absent);
        let Verdict::Fail(failures) = verdict(&then, &run).0 else {
            panic!("échec attendu");
        };
        assert_eq!(failures.len(), 2, "{failures:?}");
    }

    #[test]
    fn templates_share_variables_across_outputs() {
        let mut then = Then::default();
        then.vars.insert(
            "p".into(),
            crate::spec::Var {
                regex: "A|B".into(),
                varies: Vec::new(),
                distinct: false,
            },
        );
        then.stdout = Some(Some(Text::Template {
            template: "{{p}}\n".into(),
        }));
        then.files.insert(
            "out.txt".into(),
            Some(Text::Template {
                template: "p={{p}}".into(),
            }),
        );
        let mut run = outcome(0, "B\n");
        run.files
            .insert("out.txt".into(), FileState::Content(b"p=B".to_vec()));
        let (verdict_ok, bindings) = verdict(&then, &run);
        assert!(matches!(verdict_ok, Verdict::Pass));
        assert_eq!(bindings["p"], "B");

        run.files
            .insert("out.txt".into(), FileState::Content(b"p=A".to_vec()));
        let Verdict::Fail(failures) = verdict(&then, &run).0 else {
            panic!("échec attendu");
        };
        assert!(
            failures[0].contains("variables incohérentes"),
            "{failures:?}"
        );
    }
}
