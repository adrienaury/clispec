//! `clispec fill` : écrit dans la spec les sorties des attendus laissés vides.
//!
//! Le fichier est modifié ligne à ligne : seule la ligne `stdout:` ou `stderr:`
//! vide est remplacée, le reste (commentaires, mise en forme) est conservé.
//! Après modification, le fichier est relu et chaque valeur écrite est comparée
//! à la sortie obtenue : en cas d'écart, rien n'est écrit.

use serde::{Deserialize, Deserializer};
use serde_saphyr::Spanned;

use crate::spec::{Spec, Text};

/// Un attendu à remplir : sa ligne dans le fichier et la valeur à y écrire.
pub struct Edit {
    /// Index du test dans `tests`.
    pub test: usize,
    /// `stdout` ou `stderr`.
    pub channel: &'static str,
    /// Ligne de la valeur vide (1 pour la première), telle que la donne le parseur.
    pub line: usize,
    /// Sortie à écrire.
    pub value: String,
}

/// Lignes des attendus vides d'un test : `(stdout, stderr)`.
pub type PendingLines = (Option<usize>, Option<usize>);

/// Lignes des attendus vides, test par test.
pub fn pending_lines(text: &str) -> Result<Vec<PendingLines>, String> {
    let file: LocFile = serde_saphyr::from_str(text).map_err(|e| e.to_string())?;
    Ok(file
        .tests
        .into_iter()
        .map(|test| {
            let then = test.then.unwrap_or_default();
            (null_line(then.stdout), null_line(then.stderr))
        })
        .collect())
}

fn null_line(value: Option<Spanned<Option<serde::de::IgnoredAny>>>) -> Option<usize> {
    value
        .filter(|v| v.value.is_none())
        .map(|v| v.referenced.line() as usize)
}

#[derive(Deserialize)]
struct LocFile {
    tests: Vec<LocTest>,
}

#[derive(Deserialize)]
struct LocTest {
    #[serde(default)]
    then: Option<LocThen>,
}

#[derive(Default, Deserialize)]
struct LocThen {
    #[serde(default, deserialize_with = "spanned")]
    stdout: Option<Spanned<Option<serde::de::IgnoredAny>>>,
    #[serde(default, deserialize_with = "spanned")]
    stderr: Option<Spanned<Option<serde::de::IgnoredAny>>>,
}

fn spanned<'de, D>(d: D) -> Result<Option<Spanned<Option<serde::de::IgnoredAny>>>, D::Error>
where
    D: Deserializer<'de>,
{
    Spanned::<Option<serde::de::IgnoredAny>>::deserialize(d).map(Some)
}

/// Applique les modifications au texte du fichier, puis vérifie le résultat.
pub fn apply(text: &str, edits: &[Edit]) -> Result<String, String> {
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    let mut sorted: Vec<&Edit> = edits.iter().collect();
    // De bas en haut : remplacer une ligne ne décale pas celles du dessus.
    sorted.sort_by_key(|edit| std::cmp::Reverse(edit.line));
    for edit in sorted {
        let index = key_line(&lines, edit)?;
        let line = &lines[index];
        let indent = line.len() - line.trim_start().len();
        let rendered = render(&edit.value, indent);
        let replacement = format!("{}{}:{rendered}", &line[..indent], edit.channel);
        lines.splice(index..=index, replacement.split('\n').map(str::to_owned));
    }
    let result = lines.join("\n");

    let spec = crate::spec::parse(&result)
        .map_err(|errors| format!("le fichier modifié est invalide : {}", errors.join(" ; ")))?;
    for edit in edits {
        if read_back(&spec, edit) != Some(edit.value.as_str()) {
            return Err(format!(
                "tests[{}].{} : la valeur relue diffère de la sortie, rien n'est écrit",
                edit.test, edit.channel
            ));
        }
    }
    Ok(result)
}

fn read_back<'a>(spec: &'a Spec, edit: &Edit) -> Option<&'a str> {
    let then = &spec.tests.get(edit.test)?.then;
    let expected = match edit.channel {
        "stdout" => &then.stdout,
        _ => &then.stderr,
    };
    match expected {
        Some(Some(Text::Exact(value))) => Some(value),
        _ => None,
    }
}

/// Trouve la ligne `channel:` vide, à la ligne indiquée par le parseur ou juste au-dessus.
fn key_line(lines: &[String], edit: &Edit) -> Result<usize, String> {
    let key = format!("{}:", edit.channel);
    let start = edit
        .line
        .saturating_sub(1)
        .min(lines.len().saturating_sub(1));
    for index in (start.saturating_sub(3)..=start).rev() {
        let trimmed = lines[index].trim_start();
        if let Some(rest) = trimmed.strip_prefix(&key) {
            return if is_null(rest) {
                Ok(index)
            } else {
                Err(format!(
                    "tests[{}].{} : ligne {} non modifiable automatiquement (style YAML non pris en charge)",
                    edit.test,
                    edit.channel,
                    index + 1
                ))
            };
        }
    }
    Err(format!(
        "tests[{}].{} : clé introuvable près de la ligne {} (style YAML non pris en charge)",
        edit.test, edit.channel, edit.line
    ))
}

/// Ce qui suit `stdout:` sur la ligne : rien, `~` ou `null`, et éventuellement un commentaire.
fn is_null(rest: &str) -> bool {
    let value = match rest.find(" #") {
        Some(i) => &rest[..i],
        None if rest.trim_start().starts_with('#') => "",
        None => rest,
    };
    matches!(value.trim(), "" | "~" | "null" | "Null" | "NULL")
}

/// Valeur YAML à écrire après `channel:` (espace initial compris).
///
/// Bloc littéral (`|`) pour un texte sur plusieurs lignes ou terminé par un retour
/// à la ligne, chaîne entre guillemets sinon.
fn render(value: &str, indent: usize) -> String {
    let printable = value
        .chars()
        .all(|c| c == '\n' || c == '\t' || !c.is_control());
    let body = value.trim_end_matches('\n');
    if body.is_empty() || !value.contains('\n') || !printable {
        // Une chaîne JSON est une chaîne YAML entre guillemets valide.
        return format!(
            " {}",
            serde_json::to_string(value).expect("chaîne sérialisable")
        );
    }

    let trailing = value.len() - body.len();
    let chomping = match trailing {
        0 => "-",
        1 => "",
        _ => "+",
    };
    let indicator = if body.starts_with(' ') { "2" } else { "" };
    let pad = " ".repeat(indent + 2);
    let mut out = format!(" |{indicator}{chomping}");
    for line in body.split('\n') {
        out.push('\n');
        if !line.is_empty() {
            out.push_str(&pad);
            out.push_str(line);
        }
    }
    for _ in 1..trailing {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &str = "\
name: x
tests:
  - name: a
    when: [a]
    then:
      exit: 0
      stdout:
      stderr: ~ # à remplir
  - name: b
    when: [b]
    then:
      stdout: déjà là
";

    fn fill(value: &str) -> String {
        let lines = pending_lines(SPEC).unwrap();
        let edits = [Edit {
            test: 0,
            channel: "stdout",
            line: lines[0].0.unwrap(),
            value: value.into(),
        }];
        apply(SPEC, &edits).unwrap()
    }

    #[test]
    fn finds_pending_lines() {
        let lines = pending_lines(SPEC).unwrap();
        assert_eq!(lines[0], (Some(7), Some(8)));
        assert_eq!(lines[1], (None, None));
    }

    #[test]
    fn block_scalar_for_lines() {
        let out = fill("{\"name\":\"Mickael\"}\n{\"name\":\"Marcel\"}\n");
        assert!(
            out.contains("      stdout: |\n        {\"name\":\"Mickael\"}\n        {\"name\":\"Marcel\"}\n      stderr: ~"),
            "{out}"
        );
    }

    #[test]
    fn round_trips_tricky_values() {
        for value in [
            "",
            "sans retour",
            "a\n",
            "a",
            "a\nb",
            "a\n\n",
            "  indenté\n",
            "a\n\nb\n",
            "# pas un commentaire\n",
            "tab\tet \"guillemets\"\n",
            "contrôle \u{1b}[31m\n",
            "\n",
            "\n\n",
            "x: y\n- z\n",
        ] {
            let out = fill(value);
            let spec = crate::spec::parse(&out).unwrap();
            assert!(
                matches!(&spec.tests[0].then.stdout, Some(Some(Text::Exact(v))) if v == value),
                "{value:?} =>\n{out}"
            );
            // Le reste du fichier est intact.
            assert!(out.contains("      stderr: ~ # à remplir\n"), "{out}");
            assert!(out.ends_with("      stdout: déjà là\n"), "{out}");
        }
    }

    #[test]
    fn both_channels_at_once() {
        let lines = pending_lines(SPEC).unwrap();
        let edits = [
            Edit {
                test: 0,
                channel: "stdout",
                line: lines[0].0.unwrap(),
                value: "1\n2\n".into(),
            },
            Edit {
                test: 0,
                channel: "stderr",
                line: lines[0].1.unwrap(),
                value: String::new(),
            },
        ];
        let out = apply(SPEC, &edits).unwrap();
        assert!(
            out.contains("      stdout: |\n        1\n        2\n      stderr: \"\"\n"),
            "{out}"
        );
    }

    #[test]
    fn null_detection() {
        assert!(is_null(""));
        assert!(is_null("   "));
        assert!(is_null(" ~"));
        assert!(is_null(" null  # commentaire"));
        assert!(is_null(" # commentaire"));
        assert!(!is_null(" x"));
        assert!(!is_null(" { contains: x }"));
    }
}
