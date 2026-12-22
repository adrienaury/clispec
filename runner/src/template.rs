//! Modèles (`template`) : une sortie identique au modèle, aux variables près.
//!
//! Dans un modèle, `{{identifiant}}` est toujours une variable ; toute autre
//! forme (`{{ }}`, `{{ nom }}`, `{{.Name}}`, un `{{` seul) reste du texte.
//! Une variable a une seule valeur dans tout le test, dans toutes les sorties
//! où elle apparaît, et cette valeur correspond entièrement à son domaine.
//!
//! La correspondance se fait par retour arrière sur les segments des modèles :
//! le texte littéral est comparé à l'identique, chaque variable essaie les
//! découpages compatibles avec son domaine et avec les valeurs déjà liées,
//! d'une sortie à l'autre.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use regex::Regex;

use crate::context::clip_value;
use crate::spec::Var;

/// Valeur de chaque variable, après une correspondance réussie.
pub type Bindings = BTreeMap<String, String>;

/// Morceau d'un modèle.
#[derive(Debug, Clone, PartialEq)]
pub enum Segment {
    /// Texte comparé à l'identique.
    Literal(String),
    /// Variable `{{nom}}`.
    Var(String),
}

fn placeholder() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\{\{([A-Za-z_][A-Za-z0-9_]*)\}\}").expect("expression valide"))
}

/// Découpe un modèle en texte littéral et variables.
pub fn parse(template: &str) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut last = 0;
    for captures in placeholder().captures_iter(template) {
        let whole = captures.get(0).expect("correspondance entière");
        if whole.start() > last {
            segments.push(Segment::Literal(template[last..whole.start()].to_owned()));
        }
        segments.push(Segment::Var(captures[1].to_owned()));
        last = whole.end();
    }
    if last < template.len() {
        segments.push(Segment::Literal(template[last..].to_owned()));
    }
    segments
}

/// Noms des variables d'un modèle, dans l'ordre, avec répétitions.
pub fn names(template: &str) -> impl Iterator<Item = &str> {
    placeholder()
        .captures_iter(template)
        .map(|c| c.get(1).expect("groupe du nom").as_str())
}

/// Domaine ancré d'une variable : l'expression doit couvrir toute la valeur.
///
/// L'expression est d'abord vérifiée seule : entourée, `a)|(b` serait acceptée
/// et ne serait plus ancrée.
pub fn domain(regex: &str) -> Result<Regex, regex::Error> {
    Regex::new(regex)?;
    Regex::new(&format!(r"\A(?:{regex})\z"))
}

/// Une sortie à comparer à son modèle.
pub struct Output<'a> {
    /// Nom de la sortie dans les messages : `stdout`, `fichier out.txt`.
    pub label: String,
    pub template: &'a str,
    pub text: String,
}

/// Pourquoi les sorties ne correspondent pas à leurs modèles.
#[derive(Debug)]
pub enum Mismatch {
    /// La sortie d'indice donné ne correspond pas à son modèle, même en
    /// laissant chaque occurrence de variable libre. Le texte est le modèle
    /// tel qu'affiché dans un diff : les lignes qui correspondent y sont
    /// remplacées par la sortie, pour ne montrer que les vrais écarts.
    Shape { output: usize, expected: String },
    /// Chaque sortie correspond seule, mais pas toutes ensemble.
    Conflict(String),
    /// La recherche a dépassé son budget.
    TooComplex,
}

/// Nombre maximal d'étapes de recherche, garde-fou contre les cas pathologiques.
const BUDGET: usize = 2_000_000;

/// Compare les sorties à leurs modèles ; en cas de succès, la valeur de chaque variable.
pub fn check(outputs: &[Output], vars: &BTreeMap<String, Var>) -> Result<Bindings, Mismatch> {
    let domains: HashMap<&str, Regex> = vars
        .iter()
        .filter_map(|(name, var)| domain(&var.regex).ok().map(|re| (name.as_str(), re)))
        .collect();
    let distinct: Vec<&str> = vars
        .iter()
        .filter(|(_, var)| var.distinct)
        .map(|(name, _)| name.as_str())
        .collect();
    let jobs: Vec<Job> = outputs
        .iter()
        .map(|o| Job {
            segments: parse(o.template),
            text: &o.text,
        })
        .collect();

    // Chaque sortie seule, chaque occurrence libre : un écart ici est un écart de forme.
    // Les valeurs trouvées servent ensuite à nommer une variable en conflit.
    let mut free = Vec::new();
    for (i, job) in jobs.iter().enumerate() {
        match solve(std::slice::from_ref(job), &domains, None)? {
            Some(found) => free.extend(found.into_iter().map(|b| Binding { job: i, ..b })),
            None => {
                return Err(Mismatch::Shape {
                    output: i,
                    expected: display(outputs[i].template, &outputs[i].text, &domains),
                });
            }
        }
    }

    if let Some(found) = solve(&jobs, &domains, Some(&distinct))? {
        return Ok(found
            .into_iter()
            .map(|b| (b.name.to_owned(), b.value.to_owned()))
            .collect());
    }

    let mut seen: BTreeMap<&str, Vec<&Binding>> = BTreeMap::new();
    for binding in &free {
        seen.entry(binding.name).or_default().push(binding);
    }
    let at = |b: &Binding| {
        let text = jobs[b.job].text;
        let line = text[..b.start].matches('\n').count() + 1;
        format!("{}, line {line}", outputs[b.job].label)
    };
    for (name, occurrences) in &seen {
        let first = occurrences[0];
        if let Some(other) = occurrences.iter().find(|b| b.value != first.value) {
            return Err(Mismatch::Conflict(format!(
                "`{name}` is \"{}\" ({}) but \"{}\" ({})",
                clip_value(first.value),
                at(first),
                clip_value(other.value),
                at(other)
            )));
        }
    }
    for (i, a) in distinct.iter().enumerate() {
        for b in &distinct[i + 1..] {
            if let (Some(x), Some(y)) = (seen.get(a), seen.get(b))
                && x[0].value == y[0].value
            {
                return Err(Mismatch::Conflict(format!(
                    "`{a}` ({}) and `{b}` ({}) are both \"{}\", \
                     but they are declared distinct",
                    at(x[0]),
                    at(y[0]),
                    clip_value(x[0].value)
                )));
            }
        }
    }
    Err(Mismatch::Conflict(
        "no variable values satisfy all the templates at once".into(),
    ))
}

struct Job<'a> {
    segments: Vec<Segment>,
    text: &'a str,
}

/// Une variable liée pendant la recherche.
#[derive(Debug, Clone)]
struct Binding<'a> {
    name: &'a str,
    value: &'a str,
    job: usize,
    start: usize,
}

/// Cherche une liaison des variables qui fait correspondre toutes les sorties.
///
/// `strict` : les variables dont les valeurs doivent différer (`distinct`) ;
/// `None` : chaque occurrence de variable est libre, seul son domaine compte.
fn solve<'a>(
    jobs: &'a [Job<'a>],
    domains: &HashMap<&str, Regex>,
    strict: Option<&[&str]>,
) -> Result<Option<Vec<Binding<'a>>>, Mismatch> {
    let mut search = Search {
        jobs,
        domains,
        distinct: strict.unwrap_or(&[]),
        free: strict.is_none(),
        bindings: Vec::new(),
        budget: BUDGET,
    };
    Ok(search.go(0, 0, 0)?.then_some(search.bindings))
}

struct Search<'a, 'd> {
    jobs: &'a [Job<'a>],
    domains: &'d HashMap<&'d str, Regex>,
    distinct: &'d [&'d str],
    free: bool,
    bindings: Vec<Binding<'a>>,
    budget: usize,
}

impl<'a> Search<'a, '_> {
    fn go(&mut self, job: usize, segment: usize, pos: usize) -> Result<bool, Mismatch> {
        if self.budget == 0 {
            return Err(Mismatch::TooComplex);
        }
        self.budget -= 1;

        let Some(current) = self.jobs.get(job) else {
            return Ok(true);
        };
        let text = current.text;
        let Some(seg) = current.segments.get(segment) else {
            return if pos == text.len() {
                self.go(job + 1, 0, 0)
            } else {
                Ok(false)
            };
        };
        match seg {
            Segment::Literal(literal) => {
                if text[pos..].starts_with(literal.as_str()) {
                    self.go(job, segment + 1, pos + literal.len())
                } else {
                    Ok(false)
                }
            }
            Segment::Var(name) => {
                let bound = if self.free {
                    None
                } else {
                    self.bindings.iter().find(|b| b.name == name)
                };
                if let Some(bound) = bound {
                    let value = bound.value;
                    return if text[pos..].starts_with(value) {
                        self.go(job, segment + 1, pos + value.len())
                    } else {
                        Ok(false)
                    };
                }
                let Some(domain) = self.domains.get(name.as_str()) else {
                    return Ok(false);
                };
                let is_distinct = self.distinct.contains(&name.as_str());
                for end in candidate_ends(text, pos, current.segments.get(segment + 1)) {
                    let value = &text[pos..end];
                    if !domain.is_match(value) {
                        continue;
                    }
                    if is_distinct
                        && self
                            .bindings
                            .iter()
                            .any(|b| b.value == value && self.distinct.contains(&b.name))
                    {
                        continue;
                    }
                    self.bindings.push(Binding {
                        name,
                        value,
                        job,
                        start: pos,
                    });
                    if self.go(job, segment + 1, end)? {
                        return Ok(true);
                    }
                    self.bindings.pop();
                }
                Ok(false)
            }
        }
    }
}

/// Fins possibles de la valeur d'une variable qui commence à `pos`, de la plus courte à la plus longue.
fn candidate_ends(text: &str, pos: usize, next: Option<&Segment>) -> Vec<usize> {
    match next {
        // Fin du modèle : la variable couvre le reste de la sortie.
        None => vec![text.len()],
        // La variable s'arrête là où commence le texte qui la suit.
        Some(Segment::Literal(literal)) => {
            let mut ends = Vec::new();
            let mut from = pos;
            while let Some(found) = text[from..].find(literal.as_str()) {
                let at = from + found;
                ends.push(at);
                // Occurrences qui se chevauchent : on repart au caractère suivant.
                match text[at..].chars().next() {
                    Some(c) => from = at + c.len_utf8(),
                    None => break,
                }
            }
            ends
        }
        // Deux variables accolées : toutes les coupures sont possibles.
        Some(Segment::Var(_)) => (pos..=text.len())
            .filter(|&i| text.is_char_boundary(i))
            .collect(),
    }
}

/// Modèle à afficher dans un diff : chaque ligne du modèle qui correspond à la
/// ligne de même rang de la sortie est remplacée par celle-ci.
fn display(template: &str, text: &str, domains: &HashMap<&str, Regex>) -> String {
    let actual: Vec<&str> = text.split('\n').collect();
    template
        .split('\n')
        .enumerate()
        .map(|(i, line)| {
            let Some(got) = actual.get(i) else {
                return line.to_owned();
            };
            let job = Job {
                segments: parse(line),
                text: got,
            };
            let has_var = job.segments.iter().any(|s| matches!(s, Segment::Var(_)));
            match solve(std::slice::from_ref(&job), domains, None) {
                Ok(Some(_)) if has_var => (*got).to_owned(),
                _ => line.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn var(regex: &str) -> Var {
        Var {
            regex: regex.into(),
            varies: Vec::new(),
            distinct: false,
        }
    }

    fn vars(list: &[(&str, Var)]) -> BTreeMap<String, Var> {
        list.iter()
            .map(|(n, v)| ((*n).to_owned(), v.clone()))
            .collect()
    }

    fn out<'a>(label: &str, template: &'a str, text: &str) -> Output<'a> {
        Output {
            label: label.into(),
            template,
            text: text.into(),
        }
    }

    #[test]
    fn only_identifiers_are_variables() {
        assert_eq!(
            parse("{\"a\":{{x}}} {{ y }} {{.Name}} {{ {{1z}}"),
            vec![
                Segment::Literal("{\"a\":".into()),
                Segment::Var("x".into()),
                Segment::Literal("} {{ y }} {{.Name}} {{ {{1z}}".into()),
            ]
        );
        assert_eq!(
            names("{{a}}-{{b}}-{{a}}").collect::<Vec<_>>(),
            ["a", "b", "a"]
        );
    }

    #[test]
    fn same_variable_same_value() {
        let v = vars(&[("p", var("A|B|C"))]);
        let ok = check(&[out("stdout", "{{p}}-{{p}}\n", "B-B\n")], &v).unwrap();
        assert_eq!(ok["p"], "B");
        let err = check(&[out("stdout", "{{p}}\n{{p}}\n", "B\nC\n")], &v).unwrap_err();
        let Mismatch::Conflict(message) = err else {
            panic!("conflit attendu : {err:?}");
        };
        assert!(message.contains("\"B\" (stdout, line 1)"), "{message}");
        assert!(message.contains("\"C\" (stdout, line 2)"), "{message}");
    }

    #[test]
    fn domain_covers_the_whole_value() {
        let v = vars(&[("n", var(r"\d+"))]);
        assert!(check(&[out("stdout", "n={{n}}", "n=42")], &v).is_ok());
        assert!(matches!(
            check(&[out("stdout", "n={{n}}", "n=42a")], &v),
            Err(Mismatch::Shape { .. })
        ));
    }

    #[test]
    fn across_outputs() {
        let v = vars(&[("p", var("[A-Z][a-z]+"))]);
        let outputs = [
            out(
                "stdout",
                "{\"name\":\"{{p}}\"}\n",
                "{\"name\":\"Marcel\"}\n",
            ),
            out("file cache.jsonl", "value={{p}}\n", "value=Mathieu\n"),
        ];
        let Err(Mismatch::Conflict(message)) = check(&outputs, &v) else {
            panic!("conflit attendu");
        };
        assert!(message.contains("file cache.jsonl, line 1"), "{message}");
    }

    #[test]
    fn backtracking_finds_the_right_split() {
        // `a` peut valoir `x` ou `x,x` : seule la seconde coupure satisfait `b`.
        let v = vars(&[("a", var("[x,]+")), ("b", var("y"))]);
        let ok = check(&[out("stdout", "{{a}},{{b}}", "x,x,y")], &v).unwrap();
        assert_eq!(ok["a"], "x,x");
    }

    #[test]
    fn distinct_values() {
        let mut d = var("[a-z]");
        d.distinct = true;
        let v = vars(&[("i", d.clone()), ("j", d)]);
        assert!(check(&[out("stdout", "{{i}}{{j}}", "ab")], &v).is_ok());
        let Err(Mismatch::Conflict(message)) = check(&[out("stdout", "{{i}} {{j}}", "a a")], &v)
        else {
            panic!("conflit attendu");
        };
        assert!(message.contains("distinct"), "{message}");
        // Sans distinct, deux variables peuvent avoir la même valeur.
        let v = vars(&[("i", var("[a-z]")), ("j", var("[a-z]"))]);
        assert!(check(&[out("stdout", "{{i}} {{j}}", "a a")], &v).is_ok());
    }

    #[test]
    fn shape_mismatch_shows_only_real_differences() {
        let v = vars(&[("p", var("A|B"))]);
        let err = check(&[out("stdout", "{{p}}\nfin\n", "A\nautre\n")], &v).unwrap_err();
        let Mismatch::Shape { expected, .. } = err else {
            panic!("écart de forme attendu");
        };
        assert_eq!(expected, "A\nfin\n");
    }
}
