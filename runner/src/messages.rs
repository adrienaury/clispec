//! Messages des erreurs venues des bibliothèques.
//!
//! Seul endroit qui transforme une erreur de `jsonschema`, de l'analyseur YAML,
//! de `regex` ou du système en texte. Un message dit ce qui ne va pas, puis quoi
//! écrire. Il part du type de l'erreur, jamais de son texte ; un cas non prévu
//! garde le message de la bibliothèque.

use std::io::ErrorKind as Io;

use jsonschema::error::{TypeKind, ValidationErrorKind as Kind};
use jsonschema::{JsonType, ValidationError};
use serde_json::Value;
use serde_saphyr::granit_parser::ErrorKind as Syntax;
use serde_saphyr::{Error as Yaml, ExternalMessageSource, MessageFormatter, UserMessageFormatter};

use crate::context::{clip_line, clip_value};

/// Contraintes `pattern` du schéma, et leur message.
const PATTERNS: [(&str, &str); 2] = [
    (r"\S", "cannot be blank"),
    (
        "^[A-Za-z_][A-Za-z0-9_]*$",
        "use letters, digits and _, and do not start with a digit",
    ),
];

/// Écart entre une spec et le JSON Schema : emplacement et message.
pub fn schema(error: &ValidationError<'_>, schema: &Value) -> Vec<String> {
    let at = match error.instance_path().to_string() {
        at if at.is_empty() => "/".to_owned(),
        at => at,
    };
    // Aucune des formes admises ne convient : un objet ne peut viser que la
    // forme objet, dont les erreurs sont plus précises.
    if let Kind::OneOfNotValid { context } = error.kind()
        && error.instance().is_object()
    {
        let precise: Vec<String> = context
            .iter()
            .flatten()
            .filter(|e| !matches!(e.kind(), Kind::Type { .. }) || e.instance_path().as_str() != at)
            .flat_map(|e| self::schema(e, schema))
            .collect();
        if !precise.is_empty() {
            return precise;
        }
    }
    vec![format!("{at}: {}", constraint(error, schema))]
}

/// Le `match` est exhaustif : une nouvelle sorte d'erreur doit être examinée.
fn constraint(error: &ValidationError<'_>, schema: &Value) -> String {
    let value = error.instance().as_ref();
    let got = type_name(value);
    match error.kind() {
        Kind::Type { .. } if value.is_null() && error.instance_path().as_str().is_empty() => {
            "the file is empty: a spec needs `name` and `tests`".into()
        }
        Kind::Type { kind } => {
            let path = error.schema_path().as_str();
            if path.ends_with("/when/type") {
                return format!(
                    "expected a list of arguments, got {got}: write one item per argument, like [-l, file.txt]"
                );
            }
            if path.ends_with("/varies/type") {
                return format!("expected `random`, `clock` or a list of them, got {got}");
            }
            let types: Vec<JsonType> = match kind {
                TypeKind::Single(one) => vec![*one],
                TypeKind::Multiple(set) => set.iter().collect(),
            };
            let hint = match types[..] {
                [JsonType::String] => quote_hint(value),
                [JsonType::Integer] if value.as_str().is_some_and(is_integer) => {
                    ": remove the quotes"
                }
                _ => "",
            };
            format!("expected {}, got {got}{hint}", expected(&types))
        }
        Kind::OneOfNotValid { .. } => format!(
            "expected text or {{ template: \"…\" }}, got {got}{}",
            quote_hint(value)
        ),
        Kind::AdditionalProperties { unexpected } => {
            let unknown = names(unexpected.iter().map(String::as_str));
            let plural = if unexpected.len() > 1 { "s" } else { "" };
            match allowed(error.schema_path().as_str(), schema) {
                Some(allowed) => {
                    format!("unknown keyword{plural} {unknown}; allowed here: {allowed}")
                }
                None => format!("unknown keyword{plural} {unknown}"),
            }
        }
        Kind::Required { property } => format!("missing keyword {}", literal(property)),
        Kind::Maximum { limit } => format!("must be at most {limit}, got {value}"),
        Kind::Minimum { limit } => format!("must be at least {limit}, got {value}"),
        Kind::MinItems { limit: 1 }
        | Kind::MinLength { limit: 1 }
        | Kind::MinProperties { limit: 1 } => "cannot be empty".into(),
        Kind::Enum { options } => {
            let options = options.as_array().map(Vec::as_slice).unwrap_or_default();
            format!(
                "unknown value {}; possible values: {}",
                clip_value(&value.to_string()),
                options.iter().map(literal).collect::<Vec<_>>().join(", ")
            )
        }
        Kind::UniqueItems => "the same item appears twice".into(),
        Kind::PropertyNames { error: inner } => match inner.kind() {
            Kind::Pattern { pattern } if known_pattern(pattern).is_some() => format!(
                "invalid variable name `{}`: {}",
                clip_value(inner.instance().as_str().unwrap_or_default()),
                known_pattern(pattern).unwrap_or_default()
            ),
            _ => error.to_string(),
        },
        Kind::Pattern { pattern } => {
            known_pattern(pattern).map_or_else(|| error.to_string(), str::to_owned)
        }
        // Absentes de notre schéma : le test `every_constraint_has_a_message`
        // échoue si l'une d'elles y entre.
        Kind::AdditionalItems { .. }
        | Kind::AnyOf { .. }
        | Kind::BacktrackLimitExceeded { .. }
        | Kind::Constant { .. }
        | Kind::Contains
        | Kind::ContentEncoding { .. }
        | Kind::ContentMediaType { .. }
        | Kind::Custom { .. }
        | Kind::ExclusiveMaximum { .. }
        | Kind::ExclusiveMinimum { .. }
        | Kind::FalseSchema
        | Kind::Format { .. }
        | Kind::FromUtf8 { .. }
        | Kind::MaxContains { .. }
        | Kind::MaxItems { .. }
        | Kind::MaxLength { .. }
        | Kind::MaxProperties { .. }
        | Kind::MinContains { .. }
        | Kind::MinItems { .. }
        | Kind::MinLength { .. }
        | Kind::MinProperties { .. }
        | Kind::MultipleOf { .. }
        | Kind::Not { .. }
        | Kind::OneOfMultipleValid { .. }
        | Kind::UnevaluatedItems { .. }
        | Kind::UnevaluatedProperties { .. }
        | Kind::Referencing(_) => error.to_string(),
    }
}

fn known_pattern(pattern: &str) -> Option<&'static str> {
    PATTERNS
        .iter()
        .find(|(known, _)| *known == pattern)
        .map(|(_, message)| *message)
}

fn is_integer(text: &str) -> bool {
    text.parse::<i64>().is_ok()
}

fn quote_hint(value: &Value) -> &'static str {
    match value {
        Value::Number(_) | Value::Bool(_) => ": put it in quotes",
        _ => "",
    }
}

fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "nothing",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "text",
        Value::Array(_) => "a list",
        Value::Object(_) => "a mapping",
    }
}

fn expected(types: &[JsonType]) -> String {
    if types == [JsonType::Boolean] {
        return "true or false".into();
    }
    // Du plus courant au moins courant, quel que soit l'ordre de la bibliothèque.
    let names: Vec<&str> = [
        (JsonType::String, "text"),
        (JsonType::Integer, "an integer"),
        (JsonType::Number, "a number"),
        (JsonType::Boolean, "a boolean"),
        (JsonType::Array, "a list"),
        (JsonType::Object, "a mapping"),
        (JsonType::Null, "nothing"),
    ]
    .into_iter()
    .filter(|(t, _)| types.contains(t))
    .map(|(_, name)| name)
    .collect();
    match names.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// Mots-clés admis à l'emplacement d'un `additionalProperties: false`.
fn allowed(schema_path: &str, schema: &Value) -> Option<String> {
    let (parent, _) = schema_path.rsplit_once('/')?;
    let properties = schema.pointer(parent)?.get("properties")?.as_object()?;
    let mut keys: Vec<&str> = properties.keys().map(String::as_str).collect();
    keys.sort_unstable();
    Some(names(keys.into_iter()))
}

fn names<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names
        .map(|name| format!("`{}`", clip_value(name)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn literal(value: &Value) -> String {
    match value {
        Value::String(text) => format!("`{text}`"),
        other => format!("`{other}`"),
    }
}

/// Erreur de syntaxe YAML : position, message, et la ligne fautive.
pub fn yaml(error: &Yaml, text: &str) -> String {
    let error = error.original_error();
    let message = syntax(error).unwrap_or_else(|| {
        UserMessageFormatter
            .format_message(error)
            .escape_debug()
            .to_string()
    });
    let Some(location) = error.location() else {
        return format!("invalid YAML: {message}");
    };
    let (line, column) = (location.line(), location.column());
    let mut out = format!("invalid YAML at line {line}, column {column}: {message}");
    let index = usize::try_from(line)
        .unwrap_or(usize::MAX)
        .saturating_sub(1);
    if let Some(source) = text.lines().nth(index) {
        let gutter = " ".repeat(line.to_string().len());
        out.push_str(&format!("\n  {line} | {}", clip_line(source)));
        let before = usize::try_from(column).unwrap_or(1).saturating_sub(1);
        if before <= clip_line(source).chars().count() {
            // Une tabulation est recopiée, pour que le repère reste aligné.
            let pad: String = source
                .chars()
                .take(before)
                .map(|c| if c == '\t' { '\t' } else { ' ' })
                .collect();
            out.push_str(&format!("\n  {gutter} | {pad}^"));
        }
    }
    out
}

/// `None` : cas non prévu, le message de la bibliothèque est gardé.
fn syntax(error: &Yaml) -> Option<String> {
    if let Yaml::ExternalMessage { source, .. } = error
        && let ExternalMessageSource::Parser(error) = &**source
    {
        return Some(match error.kind() {
            Syntax::TabInBlockIndentation | Syntax::TabInIndentation | Syntax::TabNotAllowed => {
                "tabs cannot be used for indentation: use spaces".into()
            }
            Syntax::ExpectedBlockSequenceEntry
            | Syntax::ExpectedBlockMappingKey
            | Syntax::InvalidIndentation => "wrong indentation, or missing `-`".into(),
            Syntax::MappingValueNotAllowed => {
                "unexpected `:`: put the text in quotes, or check the indentation".into()
            }
            Syntax::InvalidColonPlacement => {
                "unexpected `:`: check that the `[` or `{` above is closed".into()
            }
            Syntax::UnclosedQuotedScalar => "this quote is never closed".into(),
            Syntax::UnclosedFlowCollection { open } => format!("this `{open}` is never closed"),
            Syntax::InvalidTrailingSingleQuotedScalar
            | Syntax::InvalidTrailingDoubleQuotedScalar => {
                "unexpected text after the closing quote".into()
            }
            Syntax::UnexpectedCharacter { character } if !character.is_control() => {
                format!("a text cannot start with `{character}`: put it in quotes")
            }
            Syntax::UnknownQuotedScalarEscape => {
                "unknown escape in double quotes: use single quotes instead".into()
            }
            Syntax::SimpleKeyExpected => "expected `key: value`".into(),
            Syntax::BlockSequenceEntryNotAllowed => "a list must start on its own line".into(),
            _ => return None,
        });
    }
    Some(match error {
        Yaml::DuplicateMappingKey { key: Some(key), .. } => {
            format!("the key `{}` is written twice", clip_value(key))
        }
        Yaml::MultipleDocuments { .. } => "a file contains a single spec: remove `---`".into(),
        Yaml::UnknownAnchor { .. } => {
            "this alias refers to an anchor that is not defined above".into()
        }
        // La seule valeur dont le type est imposé pendant la lecture est une clé.
        Yaml::Unexpected { .. } | Yaml::ExpectedStringKeyForExternallyTaggedEnum { .. } => {
            "a text that starts with `{` or `[` must be in quotes".into()
        }
        Yaml::NullIntoString { .. } => "a key cannot be empty".into(),
        Yaml::InvalidScalar { .. } => "the value does not match its type tag".into(),
        _ => return None,
    })
}

/// Contenu d'un fichier de spec, qui doit être en UTF-8.
pub fn read_text(path: &std::path::Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read: {}", io(&e)))?;
    String::from_utf8(bytes).map_err(|e| {
        let valid = &e.as_bytes()[..e.utf8_error().valid_up_to()];
        let line = valid.iter().filter(|byte| **byte == b'\n').count() + 1;
        format!("line {line}: not valid UTF-8 text")
    })
}

/// Erreur du système : le texte d'origine dépend de la plateforme et de la langue.
pub fn io(error: &std::io::Error) -> String {
    match error.kind() {
        Io::NotFound => "not found".into(),
        Io::PermissionDenied => "permission denied".into(),
        Io::IsADirectory => "is a directory".into(),
        Io::NotADirectory => "a parent of this path is not a directory".into(),
        Io::AlreadyExists => "already exists".into(),
        Io::StorageFull => "no space left on the disk".into(),
        Io::ReadOnlyFilesystem => "read-only file system".into(),
        _ => error.to_string(),
    }
}

/// Comme [`io`], pour un fichier à écrire : c'est son dossier qui n'existe pas.
pub fn io_write(error: &std::io::Error) -> String {
    match error.kind() {
        Io::NotFound => "directory not found".into(),
        _ => io(error),
    }
}

/// Expression refusée par `regex`, telle que l'auteur l'a écrite.
pub fn regex(error: &regex::Error) -> String {
    let text = error.to_string();
    text.strip_prefix("regex parse error:\n").map_or_else(
        || text.clone(),
        |details| format!("invalid regex\n{details}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{parse, schema as spec_schema};

    /// Première erreur de la spec, sans l'extrait du fichier.
    fn message(spec: &str) -> String {
        let errors = parse(spec).expect_err(spec);
        assert_eq!(errors.len(), 1, "{spec}\n{errors:?}");
        errors[0].lines().next().unwrap().to_owned()
    }

    fn test(body: &str) -> String {
        message(&format!("name: a\ntests:\n  - name: t\n    {body}\n"))
    }

    #[test]
    fn schema_messages() {
        for (spec, expected) in [
            ("", "/: the file is empty: a spec needs `name` and `tests`"),
            ("- a", "/: expected a mapping, got a list"),
            ("name: a", "/: missing keyword `tests`"),
            ("name: a\ntests: []", "/tests: cannot be empty"),
            ("name: a\ntests: x", "/tests: expected a list, got text"),
            (
                "name: 12\ntests: [{ name: t }]",
                "/name: expected text, got a number: put it in quotes",
            ),
            ("name: ''\ntests: [{ name: t }]", "/name: cannot be empty"),
        ] {
            assert_eq!(message(spec), expected, "{spec}");
        }
        for (body, expected) in [
            (
                "expect: {}",
                "/tests/0: unknown keyword `expect`; allowed here: `given`, `name`, `then`, `when`",
            ),
            (
                "a: 1\n    b: 2",
                "/tests/0: unknown keywords `a`, `b`; allowed here: `given`, `name`, `then`, `when`",
            ),
            ("given: x", "/tests/0/given: expected a mapping, got text"),
            (
                "given: { stdin: true }",
                "/tests/0/given/stdin: expected text, got a boolean: put it in quotes",
            ),
            (
                "given: { env: { A: [1] } }",
                "/tests/0/given/env/A: expected text, a number or a boolean, got a list",
            ),
            (
                "given: { env: { A: } }",
                "/tests/0/given/env/A: expected text, a number or a boolean, got nothing",
            ),
            (
                "given: { uncontrolled: {} }",
                "/tests/0/given/uncontrolled: cannot be empty",
            ),
            (
                "given: { uncontrolled: { host: x } }",
                "/tests/0/given/uncontrolled: unknown keyword `host`; allowed here: `clock`, `random`",
            ),
            (
                "given: { uncontrolled: { random: ' ' } }",
                "/tests/0/given/uncontrolled/random: cannot be blank",
            ),
            (
                "when: -l",
                "/tests/0/when: expected a list of arguments, got text: write one item per argument, like [-l, file.txt]",
            ),
            (
                "when: [-n, 3]",
                "/tests/0/when/1: expected text, got a number: put it in quotes",
            ),
            (
                "then: { exit: '0' }",
                "/tests/0/then/exit: expected an integer, got text: remove the quotes",
            ),
            (
                "then: { exit: ok }",
                "/tests/0/then/exit: expected an integer, got text",
            ),
            (
                "then: { exit: 300 }",
                "/tests/0/then/exit: must be at most 255, got 300",
            ),
            (
                "then: { exit: -1 }",
                "/tests/0/then/exit: must be at least 0, got -1",
            ),
            (
                "then: { stdout: 3 }",
                "/tests/0/then/stdout: expected text or { template: \"…\" }, got a number: put it in quotes",
            ),
            (
                "then: { stdout: [a] }",
                "/tests/0/then/stdout: expected text or { template: \"…\" }, got a list",
            ),
            (
                "then: { files: { f: true } }",
                "/tests/0/then/files/f: expected text or { template: \"…\" }, got a boolean: put it in quotes",
            ),
            (
                "then: { stdout: { template: x, vars: 1 } }",
                "/tests/0/then/stdout: unknown keyword `vars`; allowed here: `template`",
            ),
            (
                "then: { stdout: { template: 3 } }",
                "/tests/0/then/stdout/template: expected text, got a number: put it in quotes",
            ),
            (
                "then: { stdout: {} }",
                "/tests/0/then/stdout: missing keyword `template`",
            ),
            (
                "then: { vars: { a: {} } }",
                "/tests/0/then/vars/a: missing keyword `regex`",
            ),
            (
                "then: { vars: { a-b: { regex: x } } }",
                "/tests/0/then/vars: invalid variable name `a-b`: use letters, digits and _, and do not start with a digit",
            ),
            (
                "then: { vars: { a: { regex: x, distinct: oui } } }",
                "/tests/0/then/vars/a/distinct: expected true or false, got text",
            ),
            (
                "then: { vars: { a: { regex: x, varies: true } } }",
                "/tests/0/then/vars/a/varies: expected `random`, `clock` or a list of them, got a boolean",
            ),
            (
                "then: { vars: { a: { regex: x, varies: host } } }",
                "/tests/0/then/vars/a/varies: unknown value \"host\"; possible values: `random`, `clock`",
            ),
            (
                "then: { vars: { a: { regex: x, varies: [] } } }",
                "/tests/0/then/vars/a/varies: cannot be empty",
            ),
            (
                "then: { vars: { a: { regex: x, varies: [clock, clock] } } }",
                "/tests/0/then/vars/a/varies: the same item appears twice",
            ),
        ] {
            assert_eq!(test(body), expected, "{body}");
        }
    }

    /// Un mot-clé inconnu écrit `templat` manque aussi `template` : les deux sont dits.
    #[test]
    fn misspelled_template() {
        let spec = "name: a\ntests:\n  - name: t\n    then: { stdout: { templat: x } }\n";
        let mut errors = parse(spec).unwrap_err();
        errors.sort();
        assert_eq!(
            errors,
            [
                "/tests/0/then/stdout: missing keyword `template`",
                "/tests/0/then/stdout: unknown keyword `templat`; allowed here: `template`",
            ]
        );
    }

    /// Une contrainte ajoutée au schéma doit avoir son message, et un cas ci-dessus.
    #[test]
    fn every_constraint_has_a_message() {
        const CONSTRAINTS: [&str; 11] = [
            "additionalProperties",
            "enum",
            "maximum",
            "minItems",
            "minLength",
            "minProperties",
            "minimum",
            "oneOf",
            "propertyNames",
            "required",
            "type",
        ];
        // Sans message propre : structure, documentation, ou vérifié ailleurs.
        const OTHERS: [&str; 10] = [
            "$defs",
            "$ref",
            "$schema",
            "description",
            "format",
            "if",
            "items",
            "properties",
            "then",
            "title",
        ];
        fn walk(schema: &Value, at: &str) {
            let Some(keywords) = schema.as_object() else {
                return;
            };
            for (keyword, value) in keywords {
                let at = format!("{at}/{keyword}");
                match keyword.as_str() {
                    "pattern" => assert!(known_pattern(value.as_str().unwrap()).is_some(), "{at}"),
                    "minItems" | "minLength" | "minProperties" => assert_eq!(value, 1, "{at}"),
                    "uniqueItems" => {}
                    other => assert!(
                        CONSTRAINTS.contains(&other) || OTHERS.contains(&other),
                        "{at} : contrainte sans message dans messages.rs"
                    ),
                }
                match keyword.as_str() {
                    "properties" | "$defs" => {
                        for (name, schema) in value.as_object().unwrap() {
                            walk(schema, &format!("{at}/{name}"));
                        }
                    }
                    "oneOf" => {
                        for (i, schema) in value.as_array().unwrap().iter().enumerate() {
                            walk(schema, &format!("{at}/{i}"));
                        }
                    }
                    "additionalProperties" | "propertyNames" | "items" | "if" | "then" => {
                        walk(value, &at);
                    }
                    _ => {}
                }
            }
        }
        walk(spec_schema(), "");
    }

    #[test]
    fn yaml_messages() {
        for (spec, position, expected) in [
            (
                "name: a\nname: b\n",
                (2, 1),
                "the key `name` is written twice",
            ),
            (
                "tests:\n\t- name: t\n",
                (2, 2),
                "tabs cannot be used for indentation: use spaces",
            ),
            (
                "tests:\n  - name: t\n   when: [a]\n",
                (3, 4),
                "wrong indentation, or missing `-`",
            ),
            (
                "name: a: b\n",
                (1, 8),
                "unexpected `:`: put the text in quotes, or check the indentation",
            ),
            (
                "tests: [a\nname: b\n",
                (2, 5),
                "unexpected `:`: check that the `[` or `{` above is closed",
            ),
            (
                "name: \"a\ntests: []\n",
                (1, 7),
                "this quote is never closed",
            ),
            ("tests: [\n", (1, 8), "this `[` is never closed"),
            ("tests: {\n", (1, 8), "this `{` is never closed"),
            (
                "name: \"a\" b\n",
                (1, 11),
                "unexpected text after the closing quote",
            ),
            (
                "name: 'a'b'\n",
                (1, 10),
                "unexpected text after the closing quote",
            ),
            (
                "t: { template: {{a}} }\n",
                (1, 17),
                "a text that starts with `{` or `[` must be in quotes",
            ),
            (
                "name: @x\n",
                (1, 7),
                "a text cannot start with `@`: put it in quotes",
            ),
            (
                "name: %x\n",
                (1, 7),
                "a text cannot start with `%`: put it in quotes",
            ),
            (
                "name: \"\\d\"\n",
                (1, 7),
                "unknown escape in double quotes: use single quotes instead",
            ),
            ("name: a\nfoo\n", (2, 1), "expected `key: value`"),
            ("tests: - b\n", (1, 8), "a list must start on its own line"),
            (
                "name: *x\n",
                (1, 7),
                "this alias refers to an anchor that is not defined above",
            ),
            (
                "name: a\n---\nname: b\n",
                (3, 1),
                "a file contains a single spec: remove `---`",
            ),
            ("~: b\n", (1, 1), "a key cannot be empty"),
            (
                "name: !!int a\n",
                (1, 13),
                "the value does not match its type tag",
            ),
            // Repli : le message de la bibliothèque, avec la position.
            (
                "a: >3z\n b\n",
                (1, 4),
                "while scanning a block scalar, did not find expected comment or line break",
            ),
        ] {
            let (line, column) = position;
            assert_eq!(
                message(spec),
                format!("invalid YAML at line {line}, column {column}: {expected}"),
                "{spec}"
            );
        }
    }

    #[test]
    fn yaml_excerpt_shows_the_position() {
        let errors = parse("name: a\nname: b\n").unwrap_err();
        assert!(
            errors[0].ends_with("\n  2 | name: b\n    | ^"),
            "{}",
            errors[0]
        );
        let long = format!("name: \"{}\n", "x".repeat(100_000));
        let errors = parse(&long).unwrap_err();
        assert!(errors[0].len() < 1000, "{}", errors[0].len());
    }

    #[test]
    fn text_that_is_not_utf8() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), b"name: a\nx: \xff\n").unwrap();
        assert_eq!(
            read_text(file.path()).unwrap_err(),
            "line 2: not valid UTF-8 text"
        );
        let absent = file.path().join("absent");
        assert!(read_text(&absent).unwrap_err().starts_with("cannot read: "));
    }

    #[test]
    fn regex_is_shown_as_written() {
        let error = |regex| self::regex(&crate::template::domain(regex).unwrap_err());
        assert_eq!(
            error("[a"),
            "invalid regex\n    [a\n    ^\nerror: unclosed character class"
        );
        assert!(error("a)|(b").contains("unopened group"));
    }
}
