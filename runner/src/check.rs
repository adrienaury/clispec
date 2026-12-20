//! Comparaison d'une exécution avec les attendus d'un test.

use similar::TextDiff;

use crate::exec::{FileState, Outcome};
use crate::spec::{Text, Then};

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

/// Compare une exécution aux attendus.
pub fn verdict(then: &Then, outcome: &Outcome) -> Verdict {
    let mut failures = Vec::new();
    let mut pending = Vec::new();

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
            (Some(text), FileState::Content(content)) => {
                if let Some(message) = compare(text, &String::from_utf8_lossy(content)) {
                    failures.push(format!("fichier {name} : {message}"));
                }
            }
        }
    }

    if !failures.is_empty() {
        Verdict::Fail(failures)
    } else if !pending.is_empty() {
        Verdict::Pending(pending)
    } else {
        Verdict::Pass
    }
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
    }
}

fn diff(expected: &str, actual: &str) -> String {
    let diff = TextDiff::from_lines(expected, actual);
    let body = diff
        .unified_diff()
        .context_radius(3)
        .header("attendu", "obtenu")
        .to_string();
    format!("différent de l'attendu\n{}", body.trim_end())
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
        }
    }

    #[test]
    fn verdicts() {
        let then = Then {
            exit: Some(0),
            stdout: Some(Some(exact("ok\n"))),
            ..Default::default()
        };
        assert!(matches!(verdict(&then, &outcome(0, "ok\n")), Verdict::Pass));
        let Verdict::Fail(failures) = verdict(&then, &outcome(1, "ko\n")) else {
            panic!("échec attendu");
        };
        assert_eq!(failures.len(), 2);

        let pending = Then {
            stdout: Some(None),
            ..Default::default()
        };
        assert!(matches!(
            verdict(&pending, &outcome(0, "x")),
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
        let Verdict::Fail(failures) = verdict(&then, &run) else {
            panic!("échec attendu");
        };
        assert_eq!(failures.len(), 2, "{failures:?}");
    }
}
