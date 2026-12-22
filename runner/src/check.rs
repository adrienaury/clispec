//! Comparaison d'une exécution avec les attendus d'un test.

use similar::TextDiff;

use crate::context::clip_diff;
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
    // Un CLI arrêté en route n'a rien fini : comparer ses sorties égarerait.
    if let Some(timeout) = outcome.timeout {
        let failure = format!("délai dépassé ({} s), processus arrêté", timeout.as_secs());
        return (Verdict::Fail(vec![failure]), Bindings::new());
    }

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

/// `None` si le texte correspond, sinon l'explication de l'écart.
pub fn compare(expected: &Text, actual: &str) -> Option<String> {
    match expected {
        Text::Exact(expected) if expected == actual => None,
        Text::Exact(expected) => Some(diff(expected, actual)),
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
    if new.contains('\0') {
        return format!("{title} (contenu binaire, diff non affiché)");
    }
    let diff = TextDiff::from_lines(old, new);
    let body = diff
        .unified_diff()
        .context_radius(3)
        .header(old_label, new_label)
        .to_string();
    format!("{title}\n{}", clip_diff(body.trim_end()))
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
    fn binary_content_is_not_shown() {
        assert_eq!(
            compare(&exact("a\n"), "a\0b").unwrap(),
            "différent de l'attendu (contenu binaire, diff non affiché)"
        );
    }

    fn outcome(code: i32, stdout: &str) -> Outcome {
        Outcome {
            code: Some(code),
            stdout: stdout.as_bytes().to_vec(),
            stderr: Vec::new(),
            files: Default::default(),
            dir_name: String::new(),
            timeout: None,
            listing: Vec::new(),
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
