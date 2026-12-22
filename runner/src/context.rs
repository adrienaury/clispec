//! Contexte d'un échec : extrait des sorties non vérifiées et `--trace`.
//!
//! Une sortie peut être énorme : tout ce qui est affiché est borné, en nombre
//! de lignes et en longueur de ligne. Le contenu d'un fichier n'est jamais
//! affiché : le rapport montre son diff avec l'attendu.

use crate::exec::{Entry, Outcome};
use crate::spec::Test;

/// Lignes d'un diff affichées au plus.
const DIFF_LINES: usize = 100;
/// Caractères affichés au plus par ligne de diff.
const DIFF_WIDTH: usize = 1000;
/// Caractères affichés au plus pour la valeur d'une variable.
const VALUE_WIDTH: usize = 200;
/// Fichiers listés au plus par `--trace`.
const TRACE_FILES: usize = 100;

/// Bornes d'un extrait : premières lignes, dernières lignes, longueur d'une ligne.
struct Bounds {
    head: usize,
    tail: usize,
    width: usize,
}

/// Dans tous les rapports : la fin d'une sortie, où se trouve en général l'erreur.
const EXCERPT: Bounds = Bounds {
    head: 0,
    tail: 10,
    width: 200,
};

/// Avec `--trace`.
const TRACE: Bounds = Bounds {
    head: 100,
    tail: 100,
    width: 500,
};

/// Extrait de chaque sortie que `then` ne vérifie pas, si elle n'est pas vide.
pub fn unchecked_outputs(test: &Test, outcome: &Outcome) -> Vec<String> {
    let mut lines = Vec::new();
    for (channel, checked, bytes) in channels(test, outcome) {
        if !checked && !bytes.is_empty() {
            lines.push(format!("{channel} (unchecked):"));
            lines.extend(excerpt(bytes, &EXCERPT));
        }
    }
    lines
}

/// Tout ce que clispec sait d'une exécution, pour `--trace`.
pub fn trace(test: &Test, cli: &std::path::Path, outcome: &Outcome) -> Vec<String> {
    let mut lines = vec!["trace:".to_owned()];
    let mut push = |line: String| lines.push(format!("  {line}"));

    push(format!("cli: {}", cli.display()));
    if test.given.env.is_empty() {
        push("env: empty".into());
    } else {
        push("env:".into());
        for (name, value) in &test.given.env {
            let line = format!("{name}={}", crate::exec::env_value(value));
            push(format!("  {}", clip(&line, TRACE.width)));
        }
    }
    if let Some(zone) = outcome.time_zone {
        push(format!("env added by clispec: {}={zone}", crate::exec::TZ));
    }
    match (outcome.timeout, outcome.code) {
        (Some(_), _) => push("exit: none (timed out)".into()),
        (None, Some(code)) => push(format!("exit: {code}")),
        (None, None) => push("exit: none (killed by a signal)".into()),
    }
    for (channel, checked, bytes) in channels(test, outcome) {
        let state = if checked { "checked" } else { "unchecked" };
        if bytes.is_empty() {
            push(format!("{channel} ({state}): empty"));
        } else {
            push(format!("{channel} ({state}):"));
            for line in excerpt(bytes, &TRACE) {
                push(line);
            }
        }
    }
    if outcome.listing.is_empty() {
        push("files after the run: none".into());
    } else {
        push("files after the run:".into());
        for Entry { name, size } in outcome.listing.iter().take(TRACE_FILES) {
            let size = match size {
                Some(size) => bytes_count(*size),
                None => "link, not followed".into(),
            };
            let checked = test.then.files.contains_key(name);
            let origin = if checked {
                "checked"
            } else if test.given.files.contains_key(name) {
                "given, unchecked"
            } else {
                "written by the CLI, unchecked"
            };
            push(format!("  {} ({size}, {origin})", clip(name, TRACE.width)));
        }
        if let Some(hidden) = hidden(outcome.listing.len(), TRACE_FILES) {
            push(format!("  … {} hidden", count(hidden, "file")));
        }
    }
    lines
}

/// Chaque canal : nom, vérifié par `then` ou non, contenu.
fn channels<'a>(test: &Test, outcome: &'a Outcome) -> [(&'static str, bool, &'a [u8]); 2] {
    let checked = |expected: &Option<Option<_>>| matches!(expected, Some(Some(_)));
    [
        ("stdout", checked(&test.then.stdout), &outcome.stdout),
        ("stderr", checked(&test.then.stderr), &outcome.stderr),
    ]
}

/// Lignes d'une sortie, dans les bornes données.
fn excerpt(bytes: &[u8], bounds: &Bounds) -> Vec<String> {
    if bytes.contains(&0) {
        return vec![format!(
            "  binary content not shown ({})",
            bytes_count(bytes.len() as u64)
        )];
    }
    let lines: Vec<&[u8]> = bytes
        .strip_suffix(b"\n")
        .unwrap_or(bytes)
        .split(|byte| *byte == b'\n')
        .collect();
    let show = |line: &&[u8]| format!("  | {}", clip(&String::from_utf8_lossy(line), bounds.width));
    let Some(hidden) = hidden(lines.len(), bounds.head + bounds.tail) else {
        return lines.iter().map(show).collect();
    };
    let mut out: Vec<String> = lines[..bounds.head].iter().map(show).collect();
    out.push(format!("  … {} hidden", count(hidden, "line")));
    out.extend(lines[lines.len() - bounds.tail..].iter().map(show));
    out
}

/// Borne le corps d'un diff.
pub fn clip_diff(diff: &str) -> String {
    let mut out: Vec<String> = diff
        .lines()
        .take(DIFF_LINES)
        .map(|line| shorten(line, DIFF_WIDTH))
        .collect();
    if let Some(hidden) = hidden(diff.lines().count(), DIFF_LINES) {
        out.push(format!("… {} hidden", count(hidden, "diff line")));
    }
    out.join("\n")
}

/// Borne la valeur d'une variable citée dans un message.
pub fn clip_value(value: &str) -> String {
    shorten(value, VALUE_WIDTH)
}

/// Une ligne d'un fichier de spec citée dans un message.
pub fn clip_line(line: &str) -> String {
    clip(line, VALUE_WIDTH)
}

/// Une ligne bornée, sans caractère de contrôle : une sortie ne doit pas agir
/// sur le terminal.
fn clip(line: &str, width: usize) -> String {
    shorten(line.strip_suffix('\r').unwrap_or(line), width)
        .chars()
        .map(|c| {
            if c.is_control() && c != '\t' {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}

fn shorten(text: &str, width: usize) -> String {
    match text.char_indices().nth(width) {
        None => text.to_owned(),
        Some((end, _)) => format!(
            "{}… ({} hidden)",
            &text[..end],
            count(text[end..].chars().count(), "character")
        ),
    }
}

fn hidden(total: usize, shown: usize) -> Option<usize> {
    total.checked_sub(shown).filter(|hidden| *hidden > 0)
}

/// Un nombre et son nom, au pluriel s'il le faut.
pub fn count<N: std::fmt::Display + PartialEq + From<u8>>(n: N, noun: &str) -> String {
    let plural = if n == N::from(1) { "" } else { "s" };
    format!("{n} {noun}{plural}")
}

fn bytes_count(n: u64) -> String {
    count(n, "byte")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excerpt_keeps_the_end_and_counts_hidden_lines() {
        let text: String = (1..=12).map(|i| format!("l{i}\n")).collect();
        let lines = excerpt(text.as_bytes(), &EXCERPT);
        assert_eq!(lines.len(), 11, "{lines:?}");
        assert_eq!(lines[0], "  … 2 lines hidden");
        assert_eq!(lines[1], "  | l3");
        assert_eq!(lines[10], "  | l12");
    }

    #[test]
    fn trace_keeps_both_ends() {
        let text: String = (1..=1000).map(|i| format!("l{i}\n")).collect();
        let lines = excerpt(text.as_bytes(), &TRACE);
        assert_eq!(lines.len(), 201);
        assert_eq!(lines[0], "  | l1");
        assert_eq!(lines[100], "  … 800 lines hidden");
        assert_eq!(lines[200], "  | l1000");
    }

    #[test]
    fn long_lines_binary_and_control_characters() {
        let lines = excerpt("é".repeat(250).as_bytes(), &EXCERPT);
        assert_eq!(
            lines,
            [format!("  | {}… (50 characters hidden)", "é".repeat(200))]
        );
        assert_eq!(
            excerpt(b"a\0b", &EXCERPT),
            ["  binary content not shown (3 bytes)"]
        );
        assert_eq!(excerpt(b"\x1b[31ma\r\n", &EXCERPT), ["  | \u{fffd}[31ma"]);
    }

    #[test]
    fn diff_is_bounded() {
        let diff: String = (0..150).map(|i| format!("+{i}\n")).collect();
        let clipped = clip_diff(&diff);
        assert_eq!(clipped.lines().count(), 101);
        assert!(clipped.ends_with("+99\n… 50 diff lines hidden"));
        assert_eq!(clip_diff("-a\n+b"), "-a\n+b");
    }
}
