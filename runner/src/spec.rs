//! Lecture et validation des fichiers `*.clispec.yaml`.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::messages;

/// JSON Schema du format, partagé avec l'éditeur et les agents.
/// Texte du JSON Schema de cette version, tel que l'affiche `clispec schema`.
pub const SCHEMA: &str = include_str!("../../schema/clispec.schema.json");

/// Message pour un `regex` en position d'attendu.
const REGEX_REMOVED: &str = "regex is not an expectation: name the variable part in then.vars \
    and write the output with template, for example \
    vars: { version: { regex: '[0-9.]+' } } and stdout: { template: \"tool {{version}}\\n\" }";

/// Message pour un `contains` en position d'attendu.
const CONTAINS_REMOVED: &str = "contains is not an expectation: if this output is part of the \
    contract, write it in full (exact text, or a template where each free part is a \
    variable); otherwise, remove it from then";

/// Un fichier de spec chargé et validé.
#[derive(Debug, Deserialize)]
pub struct Spec {
    pub name: String,
    #[allow(dead_code)] // lu par l'éditeur et les agents, pas par le runner
    #[serde(default)]
    pub description: Option<String>,
    pub tests: Vec<Test>,
}

/// Un test : état initial, commande, attendus.
#[derive(Debug, Deserialize)]
pub struct Test {
    pub name: String,
    #[serde(default)]
    pub given: Given,
    /// Arguments passés au CLI testé ; vide si `when` est absent.
    #[serde(default)]
    pub when: Vec<String>,
    #[serde(default)]
    pub then: Then,
}

/// État initial d'un test.
#[derive(Debug, Default, Deserialize)]
pub struct Given {
    #[serde(default)]
    pub stdin: Option<String>,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    #[serde(default)]
    pub env: BTreeMap<String, Value>,
    /// Frontières non contrôlées : nom → raison.
    #[serde(default)]
    pub uncontrolled: BTreeMap<Boundary, String>,
}

/// Frontière du CLI que `given` peut déclarer non contrôlée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Boundary {
    /// Unseeded randomness.
    Random,
    /// Clock.
    Clock,
}

impl std::fmt::Display for Boundary {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Boundary::Random => "random",
            Boundary::Clock => "clock",
        })
    }
}

/// Attendus d'un test. Un canal absent n'est pas vérifié.
#[derive(Debug, Default, Deserialize)]
pub struct Then {
    #[serde(default)]
    pub exit: Option<i32>,
    /// Variables des modèles : nom → domaine.
    #[serde(default)]
    pub vars: BTreeMap<String, Var>,
    /// `None` : non vérifié ; `Some(None)` : à remplir par `clispec fill`.
    #[serde(default, deserialize_with = "present")]
    pub stdout: Option<Option<Text>>,
    #[serde(default, deserialize_with = "present")]
    pub stderr: Option<Option<Text>>,
    /// `None` : le fichier ne doit pas exister.
    #[serde(default)]
    pub files: BTreeMap<String, Option<Text>>,
}

/// Texte attendu.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Text {
    /// Égalité exacte.
    Exact(String),
    /// Identique au modèle, aux variables `{{nom}}` près.
    Template { template: String },
}

/// Variable d'un modèle.
#[derive(Debug, Clone, Deserialize)]
pub struct Var {
    /// Domaine : expression qui doit correspondre à la valeur entière.
    pub regex: String,
    /// Frontières non contrôlées dont dépend la valeur ; vide : elle est
    /// stable d'une exécution à l'autre.
    #[serde(default, deserialize_with = "one_or_many")]
    pub varies: Vec<Boundary>,
    /// La valeur diffère de celle de toute autre variable `distinct` du test.
    #[serde(default)]
    pub distinct: bool,
}

impl Test {
    /// Le test a-t-il une variable dont la valeur doit être stable d'une exécution à l'autre ?
    pub fn has_stable_vars(&self) -> bool {
        self.then.vars.values().any(|var| var.varies.is_empty())
    }

    /// Variables qui dépendent de l'aléa : leur valeur doit changer au moins une fois.
    pub fn random_vars(&self) -> Vec<&str> {
        self.then
            .vars
            .iter()
            .filter(|(_, var)| var.varies.contains(&Boundary::Random))
            .map(|(name, _)| name.as_str())
            .collect()
    }
}

impl Then {
    /// Textes attendus de ce test, avec leur emplacement dans le fichier.
    fn texts(&self) -> Vec<(String, &Text)> {
        let mut texts = Vec::new();
        for (channel, expected) in [("stdout", &self.stdout), ("stderr", &self.stderr)] {
            if let Some(Some(text)) = expected {
                texts.push((format!("then/{channel}"), text));
            }
        }
        for (name, expected) in &self.files {
            if let Some(text) = expected {
                texts.push((format!("then/files/{name}"), text));
            }
        }
        texts
    }
}

/// Distingue une clé absente (`None`) d'une clé de valeur nulle (`Some(None)`).
fn present<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

/// `varies: random` ou `varies: [clock, random]`.
fn one_or_many<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Boundary>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(Boundary),
        Many(Vec<Boundary>),
    }
    Ok(match OneOrMany::deserialize(deserializer)? {
        OneOrMany::One(boundary) => vec![boundary],
        OneOrMany::Many(boundaries) => boundaries,
    })
}

/// Charge un fichier et renvoie la spec, ou la liste de ses erreurs.
pub fn load(path: &Path) -> Result<Spec, Vec<String>> {
    let text = messages::read_text(path).map_err(|e| vec![e])?;
    parse(&text)
}

/// Analyse le contenu d'un fichier de spec.
pub fn parse(text: &str) -> Result<Spec, Vec<String>> {
    // YAML 1.2 : seuls true et false sont des booléens (`name: y` reste un texte),
    // et une clé en double est une erreur plutôt qu'un écrasement silencieux.
    let mut options = serde_saphyr::Options::default();
    options.strict_booleans = true;
    options.duplicate_keys = serde_saphyr::DuplicateKeyPolicy::Error;
    let value: Value = serde_saphyr::from_str_with_options(text, options)
        .map_err(|e| vec![messages::yaml(&e, text)])?;

    let errors: Vec<String> = validator()
        .iter_errors(&value)
        .flat_map(|e| {
            let at = e.instance_path().to_string();
            match removed_expectation(&at, e.instance()) {
                Some(message) => vec![format!("{at}: {message}")],
                None => messages::schema(&e, schema()),
            }
        })
        .collect();
    if !errors.is_empty() {
        return Err(errors);
    }

    let spec: Spec = serde_json::from_value(value).map_err(|e| vec![e.to_string()])?;
    let errors = check(&spec);
    if errors.is_empty() {
        Ok(spec)
    } else {
        Err(errors)
    }
}

/// Le JSON Schema embarqué.
pub fn schema() -> &'static Value {
    static PARSED: OnceLock<Value> = OnceLock::new();
    PARSED.get_or_init(|| serde_json::from_str(SCHEMA).expect("schéma JSON embarqué valide"))
}

fn validator() -> &'static jsonschema::Validator {
    static VALIDATOR: OnceLock<jsonschema::Validator> = OnceLock::new();
    VALIDATOR
        .get_or_init(|| jsonschema::validator_for(schema()).expect("schéma embarqué compilable"))
}

/// Règles que le JSON Schema n'exprime pas.
fn check(spec: &Spec) -> Vec<String> {
    let mut errors = Vec::new();
    for (i, test) in spec.tests.iter().enumerate() {
        let at = format!("/tests/{i}");
        for name in test.given.files.keys() {
            if let Err(e) = relative_path(name) {
                errors.push(format!("{at}/given/files/{name}: {e}"));
            }
        }
        for name in test.then.files.keys() {
            if let Err(e) = relative_path(name) {
                errors.push(format!("{at}/then/files/{name}: {e}"));
            }
        }
        let mut used = std::collections::BTreeSet::new();
        for (place, text) in test.then.texts() {
            if let Text::Template { template } = text {
                for name in crate::template::names(template) {
                    // Une variable non déclarée n'est signalée qu'à sa première occurrence.
                    if used.insert(name) && !test.then.vars.contains_key(name) {
                        errors.push(format!(
                            "{at}/{place}/template: variable {{{{{name}}}}} is not declared in then.vars"
                        ));
                    }
                }
            }
        }
        for (name, var) in &test.then.vars {
            if !used.contains(name.as_str()) {
                errors.push(format!(
                    "{at}/then/vars/{name}: variable not used in any template"
                ));
            }
            if let Err(e) = crate::template::domain(&var.regex) {
                errors.push(format!(
                    "{at}/then/vars/{name}/regex: {}",
                    messages::regex(&e)
                ));
            }
            for boundary in &var.varies {
                if !test.given.uncontrolled.contains_key(boundary) {
                    errors.push(format!(
                        "{at}/then/vars/{name}/varies: boundary `{boundary}` is not declared in given.uncontrolled"
                    ));
                }
            }
        }
        for boundary in test.given.uncontrolled.keys() {
            let cited = |var: &Var| var.varies.contains(boundary);
            if !test.then.vars.values().any(cited) {
                errors.push(format!(
                    "{at}/given/uncontrolled/{boundary}: boundary not referenced by any variable (varies)"
                ));
            }
        }
    }
    errors
}

/// `regex` et `contains` ont été des attendus (jusqu'à la 0.2 et la 0.3) :
/// l'erreur montre comment les remplacer.
fn removed_expectation(at: &str, value: &Value) -> Option<&'static str> {
    let (_, expected) = at.split_once("/then/")?;
    if expected.starts_with("vars/") {
        None
    } else if value.get("regex").is_some() {
        Some(REGEX_REMOVED)
    } else if value.get("contains").is_some() {
        Some(CONTAINS_REMOVED)
    } else {
        None
    }
}

/// Un chemin de fichier doit rester dans le répertoire du test.
pub fn relative_path(name: &str) -> Result<PathBuf, String> {
    if name.is_empty() {
        return Err("empty path".into());
    }
    if name.ends_with('/') || name.ends_with('\\') {
        return Err("a file path cannot end with /".into());
    }
    let path = PathBuf::from(name);
    for component in path.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            _ => {
                return Err("the path must be relative and stay inside the test directory".into());
            }
        }
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_spec() {
        let spec = parse("name: x\ntests:\n  - name: t\n    when: [-l, \"1\"]\n").unwrap();
        assert_eq!(spec.tests[0].when, ["-l", "1"]);
        let spec = parse("name: x\ntests:\n  - name: sans argument\n").unwrap();
        assert!(spec.tests[0].when.is_empty());
        assert!(spec.tests[0].then.stdout.is_none());
    }

    #[test]
    fn null_stdout_is_pending_and_null_file_is_absent() {
        let spec = parse(
            "name: x\ntests:\n  - name: t\n    when: [a]\n    then:\n      stdout:\n      files:\n        f.txt:\n",
        )
        .unwrap();
        let then = &spec.tests[0].then;
        assert!(matches!(then.stdout, Some(None)));
        assert!(then.files["f.txt"].is_none());
    }

    #[test]
    fn matchers() {
        let spec = parse(
            "name: x\ntests:\n  - name: t\n    when: [a]\n    then:\n      stdout: b\n      stderr: { template: c }\n",
        )
        .unwrap();
        let then = &spec.tests[0].then;
        assert!(matches!(then.stdout, Some(Some(Text::Exact(_)))));
        assert!(matches!(then.stderr, Some(Some(Text::Template { .. }))));
    }

    #[test]
    fn unknown_keyword_is_rejected() {
        let errors =
            parse("name: x\ntests:\n  - name: t\n    when: [a]\n    expect: {}\n").unwrap_err();
        assert!(errors[0].starts_with("/tests/0"), "{errors:?}");
    }

    #[test]
    fn removed_expectations_and_paths_are_rejected() {
        let errors = parse(
            "name: x\ntests:\n  - name: t\n    when: [a]\n    given:\n      files:\n        ../x: a\n    then:\n      stdout: x\n",
        )
        .unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        let errors = parse(
            "name: x\ntests:\n  - name: t\n    then:\n      stdout: { regex: a }\n      files:\n        vars/f: { regex: a }\n",
        )
        .unwrap_err();
        assert_eq!(errors.len(), 2, "{errors:?}");
        for error in errors {
            assert!(error.contains("regex is not an expectation"), "{error}");
        }
        let errors = parse(
            "name: x\ntests:\n  - name: t\n    then:\n      stderr: { contains: a }\n      files:\n        f: { contains: a }\n",
        )
        .unwrap_err();
        assert_eq!(errors.len(), 2, "{errors:?}");
        for error in errors {
            assert!(error.contains("contains is not an expectation"), "{error}");
        }
    }

    #[test]
    fn when_is_a_list_of_strings() {
        let errors = parse("name: x\ntests:\n  - name: t\n    when: -l\n").unwrap_err();
        assert!(errors[0].starts_with("/tests/0/when"), "{errors:?}");
        let errors = parse("name: x\ntests:\n  - name: t\n    when: [-n, 3]\n").unwrap_err();
        assert!(errors[0].starts_with("/tests/0/when/1"), "{errors:?}");
    }

    #[test]
    fn yaml_1_2_booleans_and_duplicate_keys() {
        let spec = parse("name: y\ntests:\n  - name: on\n    when: [a]\n").unwrap();
        assert_eq!(spec.name, "y");
        assert_eq!(spec.tests[0].name, "on");
        let errors = parse("name: x\nname: z\ntests: []\n").unwrap_err();
        assert!(errors[0].starts_with("invalid YAML"), "{errors:?}");
    }

    #[test]
    fn templates_and_vars() {
        let spec = parse(
            "name: x\ntests:\n  - name: t\n    given: { uncontrolled: { random: jeton } }\n    then:\n      vars:\n        p: { regex: 'A|B', varies: random }\n      stdout: { template: '{{p}}' }\n      files:\n        f: { template: '{{p}} {{ q }}' }\n",
        )
        .unwrap();
        let then = &spec.tests[0].then;
        assert!(matches!(then.stdout, Some(Some(Text::Template { .. }))));
        assert_eq!(then.vars["p"].varies, [Boundary::Random]);
        assert!(!spec.tests[0].has_stable_vars());
        assert_eq!(spec.tests[0].random_vars(), ["p"]);
    }

    #[test]
    fn varies_accepts_one_boundary_or_a_list() {
        let load = |varies: &str| {
            parse(&format!(
                "name: x\ntests:\n  - name: t\n    given: {{ uncontrolled: {{ random: a, clock: b }} }}\n    then:\n      vars:\n        p: {{ regex: 'A', varies: {varies} }}\n      stdout: {{ template: '{{{{p}}}}' }}\n"
            ))
        };
        let spec = load("[clock, random]").unwrap();
        assert_eq!(
            spec.tests[0].then.vars["p"].varies,
            [Boundary::Clock, Boundary::Random]
        );
        for invalid in ["true", "[]", "host", "[clock, clock]", "[host]"] {
            let errors = load(invalid).unwrap_err();
            assert!(
                errors[0].starts_with("/tests/0/then/vars/p/varies"),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn undeclared_unused_and_invalid_vars_are_rejected() {
        let errors = parse(
            "name: x\ntests:\n  - name: t\n    then:\n      vars:\n        a: { regex: '(' }\n        b: { regex: x }\n      stdout: { template: '{{a}}{{c}}{{c}}' }\n",
        )
        .unwrap_err();
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(errors[0].contains("{{c}} is not declared"), "{errors:?}");
        assert!(errors[1].contains("vars/a/regex"), "{errors:?}");
        assert!(
            errors[2].contains("vars/b: variable not used in any template"),
            "{errors:?}"
        );
    }

    #[test]
    fn relative_paths() {
        assert!(relative_path("a/b.txt").is_ok());
        assert!(relative_path("/etc/passwd").is_err());
        assert!(relative_path("a/../../b").is_err());
        assert!(relative_path("dir/").is_err());
    }
}
