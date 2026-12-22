//! Résumé Markdown d'une exécution, pour la page d'un job de CI
//! (`$GITHUB_STEP_SUMMARY` sur GitHub Actions).
//!
//! Le fichier est complété, jamais écrasé : plusieurs étapes d'un même job
//! peuvent y écrire chacune leur résumé.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use crate::check::Verdict;
use crate::junit::Suite;

/// Ajoute le résumé, avec le bilan des dérogations, à la fin de `path` (le fichier est créé s'il n'existe pas).
pub fn append(path: &Path, suites: &[Suite], derogations: Option<&str>) -> std::io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(render(suites, derogations).as_bytes())
}

fn render(suites: &[Suite], derogations: Option<&str>) -> String {
    let tally = |suite: &Suite| {
        suite
            .cases
            .iter()
            .fold((0, 0, 0), |(p, f, s), case| match case.verdict {
                Verdict::Pass => (p + 1, f, s),
                Verdict::Fail(_) => (p, f + 1, s),
                Verdict::Pending(_) => (p, f, s + 1),
            })
    };
    let (passed, failed, pending) = suites
        .iter()
        .map(tally)
        .fold((0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
    let total = passed + failed + pending;
    let status = if failed > 0 { "❌" } else { "✅" };

    let mut out = String::new();
    let _ = writeln!(
        out,
        "### {status} clispec : {passed} réussi(s), {failed} échoué(s), {pending} à remplir, sur {total}\n"
    );

    if !suites.is_empty() {
        out.push_str("| Spec | Réussis | Échoués | À remplir |\n|---|---:|---:|---:|\n");
        for suite in suites {
            let (p, f, s) = tally(suite);
            let mark = if f > 0 {
                "❌"
            } else if s > 0 {
                "⏳"
            } else {
                "✅"
            };
            let _ = writeln!(
                out,
                "| {mark} `{}` — {} | {p} | {f} | {s} |",
                suite.file.replace('`', "'"),
                cell(&suite.name)
            );
        }
        out.push('\n');
    }

    if let Some(line) = derogations {
        let _ = writeln!(out, "{line}\n");
    }

    let failures: Vec<_> = suites
        .iter()
        .flat_map(|suite| suite.cases.iter().map(move |case| (suite, case)))
        .filter_map(|(suite, case)| match &case.verdict {
            Verdict::Fail(lines) => Some((suite, case, lines)),
            _ => None,
        })
        .collect();
    if !failures.is_empty() {
        out.push_str("#### Échecs\n\n");
        for (suite, case, lines) in failures {
            let body = format!(
                "$ {}\n{}",
                case.command,
                [lines.as_slice(), &case.context].concat().join("\n")
            );
            let fence = fence_for(&body);
            let _ = writeln!(
                out,
                "<details><summary><code>{}</code> — {}</summary>\n\n{fence}\n{body}\n{fence}\n\n</details>\n",
                html(&suite.file),
                html(&case.name)
            );
        }
    }
    out
}

/// Texte d'une cellule de tableau Markdown, sur une ligne.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

/// Texte dans du HTML.
fn html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Une clôture de bloc de code plus longue que toute suite de ``` du texte.
fn fence_for(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    "`".repeat(longest.max(2) + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::junit::Case;

    fn case(name: &str, verdict: Verdict) -> Case {
        Case {
            name: name.into(),
            command: "outil -l".into(),
            seconds: 0.0,
            verdict,
            context: Vec::new(),
        }
    }

    #[test]
    fn summary_with_failures() {
        let suites = vec![
            Suite {
                name: "Base | aide".into(),
                file: "spec/00-basics.clispec.yaml".into(),
                cases: vec![
                    case("ok", Verdict::Pass),
                    case("à remplir", Verdict::Pending(vec!["stdout".into()])),
                ],
            },
            Suite {
                name: "Comptage".into(),
                file: "spec/10.clispec.yaml".into(),
                cases: vec![case(
                    "compte <tout>",
                    Verdict::Fail(vec!["stdout : ```\n-2\n+3".into()]),
                )],
            },
        ];
        let md = render(&suites, Some("Dérogations : 1 (random : 1)"));
        assert!(
            md.contains("|\n\nDérogations : 1 (random : 1)\n\n#### Échecs"),
            "{md}"
        );
        assert!(
            md.starts_with("### ❌ clispec : 1 réussi(s), 1 échoué(s), 1 à remplir, sur 3\n"),
            "{md}"
        );
        assert!(
            md.contains("| ⏳ `spec/00-basics.clispec.yaml` — Base \\| aide | 1 | 0 | 1 |"),
            "{md}"
        );
        assert!(
            md.contains("| ❌ `spec/10.clispec.yaml` — Comptage | 0 | 1 | 0 |"),
            "{md}"
        );
        assert!(
            md.contains(
                "<summary><code>spec/10.clispec.yaml</code> — compte &lt;tout&gt;</summary>"
            ),
            "{md}"
        );
        assert!(
            md.contains("````\n$ outil -l\nstdout : ```\n-2\n+3\n````"),
            "{md}"
        );
    }

    #[test]
    fn summary_all_green() {
        let suites = vec![Suite {
            name: "a".into(),
            file: "a.clispec.yaml".into(),
            cases: vec![case("ok", Verdict::Pass)],
        }];
        let md = render(&suites, None);
        assert!(
            md.starts_with("### ✅ clispec : 1 réussi(s), 0 échoué(s), 0 à remplir, sur 1"),
            "{md}"
        );
        assert!(!md.contains("Échecs"));
    }

    #[test]
    fn append_keeps_existing_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("summary.md");
        std::fs::write(&path, "avant\n").unwrap();
        append(&path, &[], None).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("avant\n### ✅ clispec"), "{text}");
    }
}
