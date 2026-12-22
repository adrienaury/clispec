//! Rapport JUnit XML, lu par GitHub, GitLab, Jenkins…
//!
//! Une spec devient un `<testsuite>`, un test un `<testcase>`. Un test en échec
//! porte un `<failure>` ; un test « à remplir » un `<skipped>`.

use std::fmt::Write as _;
use std::path::Path;

use crate::check::Verdict;

/// Un test exécuté.
pub struct Case {
    pub name: String,
    /// Commande lancée, telle qu'affichée dans les rapports (`outil -l`).
    pub command: String,
    pub seconds: f64,
    pub verdict: Verdict,
    /// Contexte d'un échec : extrait des sorties non vérifiées.
    pub context: Vec<String>,
}

/// Une spec exécutée.
pub struct Suite {
    pub name: String,
    pub file: String,
    pub cases: Vec<Case>,
}

/// Écrit le rapport dans `path`.
pub fn write(path: &Path, suites: &[Suite]) -> std::io::Result<()> {
    std::fs::write(path, render(suites))
}

fn render(suites: &[Suite]) -> String {
    let count = |suite: &Suite, kind: fn(&Verdict) -> bool| {
        suite.cases.iter().filter(|c| kind(&c.verdict)).count()
    };
    let is_fail = |v: &Verdict| matches!(v, Verdict::Fail(_));
    let is_skip = |v: &Verdict| matches!(v, Verdict::Pending(_));
    let time = |suite: &Suite| suite.cases.iter().map(|c| c.seconds).sum::<f64>();

    let tests: usize = suites.iter().map(|s| s.cases.len()).sum();
    let failures: usize = suites.iter().map(|s| count(s, is_fail)).sum();
    let skipped: usize = suites.iter().map(|s| count(s, is_skip)).sum();
    let total_time: f64 = suites.iter().map(time).sum();

    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        "<testsuites name=\"clispec\" tests=\"{tests}\" failures=\"{failures}\" errors=\"0\" skipped=\"{skipped}\" time=\"{total_time:.3}\">"
    );
    for suite in suites {
        let _ = writeln!(
            out,
            "  <testsuite name=\"{}\" file=\"{}\" tests=\"{}\" failures=\"{}\" errors=\"0\" skipped=\"{}\" time=\"{:.3}\">",
            escape(&suite.name),
            escape(&suite.file),
            suite.cases.len(),
            count(suite, is_fail),
            count(suite, is_skip),
            time(suite)
        );
        for case in &suite.cases {
            let open = format!(
                "    <testcase name=\"{}\" classname=\"{}\" file=\"{}\" time=\"{:.3}\"",
                escape(&case.name),
                escape(&suite.file),
                escape(&suite.file),
                case.seconds
            );
            match &case.verdict {
                Verdict::Pass => {
                    let _ = writeln!(out, "{open}/>");
                }
                Verdict::Pending(channels) => {
                    let _ = writeln!(out, "{open}>");
                    let _ = writeln!(
                        out,
                        "      <skipped message=\"{} à remplir\"/>",
                        escape(&channels.join(", "))
                    );
                    let _ = writeln!(out, "    </testcase>");
                }
                Verdict::Fail(failures) => {
                    let message = failures
                        .first()
                        .and_then(|f| f.lines().next())
                        .unwrap_or_default();
                    let _ = writeln!(out, "{open}>");
                    let _ = writeln!(
                        out,
                        "      <failure message=\"{}\">{}</failure>",
                        escape(message),
                        escape(&[failures.as_slice(), &case.context].concat().join("\n"))
                    );
                    let _ = writeln!(out, "    </testcase>");
                }
            }
        }
        let _ = writeln!(out, "  </testsuite>");
    }
    out.push_str("</testsuites>\n");
    out
}

/// Échappe le texte pour un attribut ou un contenu XML, et retire les caractères
/// interdits en XML 1.0 (la plupart des caractères de contrôle).
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\n' => out.push_str("&#10;"),
            '\t' | '\r' => out.push(c),
            c if (c as u32) < 0x20 => out.push('\u{fffd}'),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suite() -> Suite {
        Suite {
            name: "Options <de> comptage".into(),
            file: "spec/10-comptage.clispec.yaml".into(),
            cases: vec![
                Case {
                    name: "passe".into(),
                    command: "outil".into(),
                    seconds: 0.01,
                    verdict: Verdict::Pass,
                    context: Vec::new(),
                },
                Case {
                    name: "à remplir".into(),
                    command: "outil".into(),
                    seconds: 0.02,
                    verdict: Verdict::Pending(vec!["stdout".into()]),
                    context: Vec::new(),
                },
                Case {
                    name: "échoue & \"cite\"".into(),
                    command: "outil".into(),
                    seconds: 0.03,
                    verdict: Verdict::Fail(vec![
                        "exit : attendu 0, obtenu 1".into(),
                        "stdout : contrôle \u{1b}".into(),
                    ]),
                    context: vec!["stderr (non vérifié) :".into(), "  | cause".into()],
                },
            ],
        }
    }

    #[test]
    fn counts_and_structure() {
        let xml = render(&[suite()]);
        assert!(xml.contains(r#"<testsuites name="clispec" tests="3" failures="1" errors="0" skipped="1" time="0.060">"#), "{xml}");
        assert!(
            xml.contains(r#"name="Options &lt;de&gt; comptage""#),
            "{xml}"
        );
        assert!(
            xml.contains(r#"<testcase name="passe" classname="spec/10-comptage.clispec.yaml""#),
            "{xml}"
        );
        assert!(
            xml.contains(r#"<skipped message="stdout à remplir"/>"#),
            "{xml}"
        );
        assert!(
            xml.contains(r#"name="échoue &amp; &quot;cite&quot;""#),
            "{xml}"
        );
        assert!(xml.contains(r#"<failure message="exit : attendu 0, obtenu 1">exit : attendu 0, obtenu 1&#10;stdout : contrôle �&#10;stderr (non vérifié) :&#10;  | cause</failure>"#), "{xml}");
    }

    #[test]
    fn empty_report_is_well_formed() {
        let xml = render(&[]);
        assert!(xml.ends_with("</testsuites>\n"));
        assert!(xml.contains(r#"tests="0""#));
    }
}
