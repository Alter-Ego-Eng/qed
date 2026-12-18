//! The model and patch grammar as data, exported for grammar-constrained
//! decoding: EBNF (people, prompts), GBNF (llama.cpp and compatible engines)
//! and Lark (Earley parsers and hosted CFG decoding).
//!
//! The exported grammars accept a superset of what the Rust parser accepts
//! (spacing is free, and two context rules of the parser are not expressed):
//! they prevent malformed output, the parser stays normative.
//!
//! With a vocabulary (a model), the positions that must name existing elements
//! (what a patch removes or replaces, and the model name and version) only
//! accept the model's names: an LLM cannot invent a target.

use crate::ir::Model;
use crate::language::{Grammar, Language, Role, Word};
use crate::tuml::names::{last_segment, words};

mod common;
use common::*;

mod exports;
pub use exports::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum G {
    /// A keyword or punctuation, written as is.
    Lit(String),
    /// Another rule, or a terminal (UPPER, LOWER, NUMBER, STRING).
    Ref(&'static str),
    Seq(Vec<G>),
    Alt(Vec<G>),
    Opt(Box<G>),
    /// Zero or more.
    Star(Box<G>),
}

fn lit(s: &str) -> G {
    G::Lit(s.to_string())
}
fn r(name: &'static str) -> G {
    G::Ref(name)
}
fn opt(g: G) -> G {
    G::Opt(Box::new(g))
}
fn star(g: G) -> G {
    G::Star(Box::new(g))
}
/// One or more.
fn plus(g: G) -> G {
    G::Seq(vec![g.clone(), star(g)])
}
/// A sequence of words and punctuation from a phrase: `"is one of :"`.
fn words_of(phrase: &str) -> Vec<G> {
    phrase.split(' ').map(lit).collect()
}
fn seq(items: Vec<G>) -> G {
    G::Seq(items)
}
fn phrase(p: &str) -> G {
    seq(words_of(p))
}
fn alt(items: Vec<G>) -> G {
    G::Alt(items)
}

pub const TERMINALS: [&str; 5] = ["UPPER", "LOWER", "NUMBER", "STRING", "DESCLINE"];

/// An optional description: lines starting with `>`.
fn d() -> G {
    opt(r("description"))
}

/// Start symbol: a whole model or a patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Model,
    Patch,
    /// A target model (`model/targets/*.tuml`).
    Target,
    /// A model transformation (`model/transformations/*.tuml`).
    Transformation,
}

/// The grammar rules, in order; the first rule is the start symbol.
pub fn rules(start: Start, vocabulary: Option<&Model>) -> Vec<(&'static str, G)> {
    let mut rules = vec![];
    match start {
        Start::Model => rules.push(("model", model_rule())),
        Start::Patch => rules.push(("patch", patch_rule(vocabulary))),
        Start::Transformation => {
            rules.extend(transformation_rules());
            rules.push(("description", plus(r("DESCLINE"))));
            return rules;
        }
        Start::Target => {
            rules.extend(target_rules());
            rules.push(("description", plus(r("DESCLINE"))));
            rules.push(("bound", seq(vec![opt(lit("negative")), r("NUMBER")])));
            return rules;
        }
    }
    rules.extend(common_rules());
    if start == Start::Patch {
        rules.extend(patch_rules(vocabulary));
    }
    rules
}

/// Model transformations (`tuml::transformation`).
fn transformation_rules() -> Vec<(&'static str, G)> {
    let article = || alt(vec![lit("a"), lit("an")]);
    vec![
        (
            "transformation",
            seq(vec![
                lit("Transformation"),
                r("UPPER"),
                lit(","),
                lit("version"),
                r("NUMBER"),
                lit(","),
                lit("from"),
                r("UPPER"),
                star(seq(vec![lit("and"), r("UPPER")])),
                lit("to"),
                r("UPPER"),
                lit("."),
                d(),
                star(alt(vec![r("derived"), r("refusal"), r("mapping")])),
            ]),
        ),
        (
            "refusal",
            seq(vec![
                lit("Refuse"),
                article(),
                r("UPPER"),
                opt(seq(vec![lit("of"), r("UPPER")])),
                opt(seq(vec![lit("at"), r("primary")])),
                lit("if"),
                r("tcondition"),
                lit(":"),
                r("term"),
                lit("."),
                d(),
            ]),
        ),
        (
            "derived",
            seq(vec![
                lit("The"),
                r("name"),
                lit("of"),
                article(),
                r("UPPER"),
                alt(vec![lit("is"), lit("are")]),
                r("term"),
                lit("."),
                d(),
            ]),
        ),
        (
            "mapping",
            seq(vec![
                lit("Make"),
                article(),
                r("UPPER"),
                opt(r("label")),
                lit("from"),
                r("source"),
                star(seq(vec![lit("and"), r("source")])),
                lit(":"),
                d(),
                plus(r("item")),
            ]),
        ),
        (
            "source",
            seq(vec![
                article(),
                r("UPPER"),
                opt(seq(vec![lit("of"), r("UPPER")])),
                opt(seq(vec![lit("("), lit("the"), r("name"), lit(")")])),
            ]),
        ),
        (
            "label",
            seq(vec![lit(","), lit("the"), r("name"), lit(",")]),
        ),
        (
            "item",
            seq(vec![lit("-"), r("name"), lit(":"), r("term"), d()]),
        ),
        (
            "term",
            seq(vec![
                r("primary"),
                star(seq(vec![phrase("followed by"), r("primary")])),
            ]),
        ),
        (
            "tcases",
            alt(vec![
                seq(vec![
                    lit("("),
                    plus(seq(vec![r("term"), lit("if"), r("tcondition"), lit(",")])),
                    lit("otherwise"),
                    r("term"),
                    lit(")"),
                ]),
                seq(vec![lit("("), r("term"), lit(")")]),
            ]),
        ),
        (
            "primary",
            alt(vec![
                r("tcases"),
                r("NUMBER"),
                seq(vec![lit("negative"), r("NUMBER")]),
                r("STRING"),
                lit("true"),
                lit("false"),
                lit("nothing"),
                seq(vec![lit("whether"), r("tcondition")]),
                seq(vec![
                    article(),
                    r("UPPER"),
                    opt(r("label")),
                    lit("from"),
                    r("primary"),
                    star(seq(vec![lit(","), lit("and"), r("primary")])),
                ]),
                seq(vec![
                    phrase("for each"),
                    r("name"),
                    lit("of"),
                    r("primary"),
                    opt(seq(vec![phrase("such that"), r("tcondition")])),
                    lit(","),
                    r("primary"),
                ]),
                seq(vec![
                    lit("each"),
                    alt(vec![
                        seq(vec![r("UPPER"), phrase("identified by"), r("primary")]),
                        seq(vec![
                            r("name"),
                            lit("of"),
                            r("primary"),
                            opt(seq(vec![phrase("such that"), r("tcondition")])),
                            opt(seq(vec![phrase("sorted by"), r("primary")])),
                        ]),
                    ]),
                ]),
                seq(vec![
                    lit("the"),
                    alt(vec![
                        seq(vec![
                            alt(vec![lit("first"), lit("last"), lit("number")]),
                            lit("of"),
                            r("primary"),
                        ]),
                        seq(vec![
                            alt(vec![
                                phrase("snake case"),
                                phrase("kebab case"),
                                lit("plural"),
                            ]),
                            lit("of"),
                            r("primary"),
                        ]),
                        seq(vec![r("UPPER"), phrase("identified by"), r("primary")]),
                        seq(vec![
                            opt(lit("distinct")),
                            r("name"),
                            lit("of"),
                            r("primary"),
                        ]),
                        r("name"),
                    ]),
                ]),
            ]),
        ),
        (
            "tcondition",
            seq(vec![
                r("tclause"),
                alt(vec![
                    star(seq(vec![lit("and"), r("tclause")])),
                    plus(seq(vec![lit("or"), r("tclause")])),
                ]),
            ]),
        ),
        (
            "tclause",
            alt(vec![
                seq(vec![lit("not"), lit("("), r("tcondition"), lit(")")]),
                seq(vec![lit("("), r("tcondition"), lit(")")]),
                seq(vec![
                    lit("there"),
                    lit("is"),
                    article(),
                    alt(vec![
                        seq(vec![r("UPPER"), lit("within"), r("term")]),
                        seq(vec![r("name"), lit("of"), r("term")]),
                    ]),
                    phrase("such that"),
                    r("tcondition"),
                ]),
                seq(vec![
                    r("term"),
                    lit("has"),
                    alt(vec![article(), lit("no")]),
                    r("name"),
                ]),
                seq(vec![r("term"), lit("is"), article(), r("UPPER")]),
                seq(vec![r("term"), lit("is"), r("relation"), r("term")]),
            ]),
        ),
        (
            "relation",
            alt(vec![
                phrase("equal to"),
                phrase("not equal to"),
                phrase("greater than"),
                phrase("less than"),
                phrase("at least"),
                phrase("at most"),
            ]),
        ),
        ("name", plus(r("LOWER"))),
    ]
}

/// Target models: storage, reserved words and statuses (`tuml::target`).
fn target_rules() -> Vec<(&'static str, G)> {
    vec![
        (
            "target",
            seq(vec![
                lit("Target"),
                r("UPPER"),
                lit(","),
                lit("version"),
                r("NUMBER"),
                lit("."),
                d(),
                opt(r("language")),
                r("storage"),
                opt(r("reserved")),
                opt(r("statuses")),
                opt(r("refused")),
                opt(r("emulated")),
                opt(r("idioms")),
            ]),
        ),
        (
            "idioms",
            seq(vec![
                lit("Idioms"),
                lit(":"),
                plus(seq(vec![
                    lit("-"),
                    alt(crate::tuml::target::IDIOMS
                        .iter()
                        .map(|(_, w)| phrase(w))
                        .collect()),
                    r("description"),
                ])),
            ]),
        ),
        (
            "storage",
            seq(vec![
                phrase("Integers are stored"),
                alt(vec![
                    phrase("as unbounded integers ."),
                    phrase("in registers exactly as wide as their range ."),
                    seq(vec![
                        phrase("in the first type that holds their range :"),
                        plus(r("storage_type")),
                    ]),
                ]),
            ]),
        ),
        (
            "storage_type",
            seq(vec![
                lit("-"),
                r("STRING"),
                lit(":"),
                alt(vec![lit("signed"), lit("unsigned")]),
                r("NUMBER"),
                lit("bits"),
                lit(","),
                lit("from"),
                r("bound"),
                lit("to"),
                r("bound"),
                opt(seq(vec![
                    phrase(", also written"),
                    r("STRING"),
                    star(seq(vec![lit(","), r("STRING")])),
                ])),
            ]),
        ),
        (
            "language",
            seq(vec![
                lit("Language"),
                lit(":"),
                plus(seq(vec![lit("-"), r("fact"), d()])),
            ]),
        ),
        (
            "fact",
            alt(crate::tuml::target::facts()
                .iter()
                .map(|(_, w)| phrase(w))
                .collect()),
        ),
        (
            "reserved",
            seq(vec![
                phrase("Reserved words , written with the"),
                alt(vec![
                    seq(vec![
                        lit("prefix"),
                        r("STRING"),
                        opt(seq(vec![phrase("and the suffix"), r("STRING")])),
                    ]),
                    seq(vec![lit("suffix"), r("STRING")]),
                ]),
                lit(":"),
                r("STRING"),
                star(seq(vec![lit(","), r("STRING")])),
                lit("."),
            ]),
        ),
        (
            "statuses",
            seq(vec![lit("Statuses"), lit(":"), plus(r("status"))]),
        ),
        (
            "status",
            seq(vec![
                lit("-"),
                r("outcome"),
                lit(":"),
                r("STRING"),
                r("description"),
            ]),
        ),
        (
            "refused",
            seq(vec![
                lit("Refused"),
                lit(":"),
                plus(seq(vec![lit("-"), r("construct"), r("description")])),
            ]),
        ),
        (
            "emulated",
            seq(vec![
                lit("Emulated"),
                lit(":"),
                plus(seq(vec![
                    lit("-"),
                    alt(vec![
                        phrase("lists unrolled"),
                        phrase("quantifiers as loops"),
                    ]),
                    r("description"),
                ])),
            ]),
        ),
        (
            "construct",
            alt(vec![
                phrase("an integer without a range"),
                phrase("a range wider than 32 bits"),
                phrase("a value without an initial value"),
                phrase("a decimal"),
                lit("text"),
                phrase("an identifier"),
                phrase("a reference to an object"),
                phrase("an optional value"),
                phrase("several values"),
                phrase("a list without a maximum"),
                phrase("an association"),
                phrase("a class hierarchy"),
                phrase("a call to an operation"),
                phrase("a recursive operation"),
                phrase("a value computed in rounds"),
            ]),
        ),
        (
            "outcome",
            alt(vec![
                lit("ok"),
                phrase("invalid argument"),
                phrase("out of range"),
                phrase("not allowed"),
                lit("refused"),
                phrase("rule broken"),
            ]),
        ),
    ]
}

fn model_rule() -> G {
    seq(vec![
        lit("Model"),
        r("UPPER"),
        lit(","),
        lit("version"),
        r("NUMBER"),
        opt(seq(vec![lit(","), r("uses")])),
        lit("."),
        d(),
        star(r("declaration")),
    ])
}

fn patch_rule(vocabulary: Option<&Model>) -> G {
    let (name, version) = match vocabulary {
        Some(m) => (lit(&m.name), lit(&m.version.to_string())),
        None => (r("UPPER"), r("NUMBER")),
    };
    seq(vec![
        lit("Patch"),
        lit("for"),
        name,
        lit(","),
        lit("version"),
        version,
        lit("."),
        d(),
        plus(r("operation")),
    ])
}

fn article_for(name: &str) -> &'static str {
    let first = name.chars().next().unwrap_or('x').to_ascii_lowercase();
    if "aeiou".contains(first) { "an" } else { "a" }
}

fn quoted(rule_name: &str) -> String {
    format!("\"{}\"", words(rule_name))
}

fn patch_rules(vocabulary: Option<&Model>) -> Vec<(&'static str, G)> {
    let mut operations = vec![
        seq(vec![lit("Add"), lit(":"), plus(r("patch_declaration"))]),
        seq(vec![lit("Replace"), lit(":"), plus(r("replacement"))]),
        seq(vec![lit("Remove"), r("removable"), lit(".")]),
    ];
    // Only a model with operations has operations to remove.
    if vocabulary.is_none_or(|m| !m.operations.is_empty()) {
        operations.push(seq(vec![
            phrase("Remove operation"),
            r("removable_operation"),
            lit("."),
        ]));
    }
    // Only a model with queries has queries to remove.
    if vocabulary.is_none_or(|m| !m.queries.is_empty()) {
        operations.push(seq(vec![
            phrase("Remove query"),
            r("removable_query"),
            lit("."),
        ]));
    }
    // Only a model with requirements has requirements to remove.
    if vocabulary.is_none_or(|m| !m.requirements.is_empty()) {
        operations.push(seq(vec![
            phrase("Remove requirement"),
            r("removable_requirement"),
            lit("."),
        ]));
    }
    operations.push(seq(vec![phrase("Remove from"), r("removal")]));
    // Declarations to another model (a patch of its own; step 32b).
    operations.push(seq(vec![
        lit("Move"),
        r("removable"),
        star(seq(vec![alt(vec![lit(","), lit("and")]), r("removable")])),
        lit("to"),
        r("UPPER"),
        lit("."),
        d(),
    ]));
    // Models of the directory the model then uses (step 38a).
    operations.push(seq(vec![
        lit("Use"),
        r("UPPER"),
        star(seq(vec![alt(vec![lit(","), lit("and")]), r("UPPER")])),
        lit("."),
    ]));
    let mut rules = vec![
        ("operation", alt(operations)),
        (
            "patch_declaration",
            alt(vec![
                r("enumeration"),
                r("class"),
                r("rule"),
                r("derived"),
                r("patch_statemachine"),
                r("association"),
                r("bridge"),
                r("query"),
                r("requirement"),
                r("code_element"),
                r("instance"),
            ]),
        ),
        (
            "patch_statemachine",
            seq(vec![
                r("machine_head"),
                opt(r("states")),
                star(r("transition")),
            ]),
        ),
    ];
    match vocabulary {
        None => rules.extend([
            (
                "replacement",
                alt(vec![
                    r("enumeration"),
                    r("class"),
                    r("rule"),
                    r("derived"),
                    r("statemachine"),
                    r("association"),
                    r("bridge"),
                    r("query"),
                    r("requirement"),
                    r("code_element"),
                    r("instance"),
                ]),
            ),
            ("removable", r("UPPER")),
            ("removable_operation", r("name")),
            ("removable_query", r("name")),
            ("removable_requirement", r("STRING")),
            (
                "removal",
                alt(vec![
                    seq(vec![
                        phrase("state machine"),
                        r("UPPER"),
                        lit("for"),
                        r("small_article"),
                        r("UPPER"),
                        lit(":"),
                        plus(seq(vec![lit("-"), r("machine_item")])),
                    ]),
                    seq(vec![
                        r("small_article"),
                        r("UPPER"),
                        lit(":"),
                        plus(seq(vec![lit("-"), r("type_item")])),
                    ]),
                ]),
            ),
            (
                "machine_item",
                alt(vec![
                    seq(vec![lit("state"), r("UPPER")]),
                    seq(vec![
                        r("trigger"),
                        lit(","),
                        r("UPPER"),
                        lit("becomes"),
                        r("UPPER"),
                    ]),
                ]),
            ),
            (
                "type_item",
                alt(vec![
                    seq(vec![lit("Rule"), r("STRING")]),
                    seq(vec![lit("the"), r("name")]),
                    seq(vec![phrase("State machine"), r("UPPER")]),
                    r("UPPER"),
                    r("name"),
                ]),
            ),
        ]),
        Some(m) => rules.extend(vocabulary_rules(m)),
    }
    rules
}

/// Removal and replacement targets restricted to the elements of `m`.
fn vocabulary_rules(m: &Model) -> Vec<(&'static str, G)> {
    let mut top: Vec<String> = m.enums.iter().map(|e| e.name.clone()).collect();
    top.extend(m.classes.iter().map(|c| c.name.clone()));
    top.extend(m.associations.iter().map(|a| a.name.clone()));
    top.extend(m.instances.iter().map(|i| i.name.clone()));
    let removable = alt(top.iter().map(|n| lit(n)).collect());

    let mut removals = Vec::new();
    for e in &m.enums {
        let items = e.literals.iter().map(|l| lit(&l.name)).collect();
        removals.push(seq(vec![
            lit(article_for(&e.name)),
            lit(&e.name),
            lit(":"),
            plus(seq(vec![lit("-"), alt(items)])),
        ]));
    }
    for c in &m.classes {
        let mut items: Vec<G> = c
            .attrs
            .iter()
            .map(|a| seq(words(&a.name).split(' ').map(lit).collect()))
            .collect();
        items.extend(
            c.invariants
                .iter()
                .map(|i| seq(vec![lit("Rule"), lit(&quoted(&i.name))])),
        );
        items.extend(c.derived.iter().map(|d| {
            let mut g = vec![lit("the")];
            g.extend(words(&d.name).split(' ').map(lit));
            seq(g)
        }));
        if let Some(sm) = &c.statemachine {
            items.push(seq(vec![phrase("State machine"), lit(&sm.name)]));
            let mut sm_items: Vec<G> = sm
                .states
                .iter()
                .map(|s| seq(vec![lit("state"), lit(&s.name)]))
                .collect();
            for t in &sm.transitions {
                let mut g = Vec::new();
                match t.after {
                    Some(ms) => {
                        g.push(lit("after"));
                        g.extend(crate::tuml::names::duration_words(ms).split(' ').map(lit));
                    }
                    None => {
                        g.push(lit("on"));
                        g.extend(words(&t.event.name).split(' ').map(lit));
                    }
                }
                g.extend([
                    lit(","),
                    lit(last_segment(&t.source)),
                    lit("becomes"),
                    lit(last_segment(&t.target)),
                ]);
                sm_items.push(seq(g));
            }
            removals.push(seq(vec![
                phrase("state machine"),
                lit(&sm.name),
                lit("for"),
                lit(article_for(&c.name)),
                lit(&c.name),
                lit(":"),
                plus(seq(vec![lit("-"), alt(sm_items)])),
            ]));
        }
        if !items.is_empty() {
            removals.push(seq(vec![
                lit(article_for(&c.name)),
                lit(&c.name),
                lit(":"),
                plus(seq(vec![lit("-"), alt(items)])),
            ]));
        }
    }

    // Replacements: the head of each replaced element names an existing one.
    let mut heads = Vec::new();
    for e in &m.enums {
        heads.push(seq(vec![
            r("article"),
            lit(&e.name),
            phrase("is one of :"),
            r("literals"),
        ]));
    }
    for c in &m.classes {
        heads.push(seq(vec![r("article"), lit(&c.name), r("class_body")]));
        for dv in &c.derived {
            let mut g = vec![lit("The")];
            g.extend(words(&dv.name).split(' ').map(lit));
            g.extend([
                lit("of"),
                lit(article_for(&c.name)),
                lit(&c.name),
                lit("is"),
                r("value"),
                lit("."),
                d(),
            ]);
            heads.push(seq(g));
        }
        for i in &c.invariants {
            heads.push(seq(vec![
                lit("Rule"),
                lit(&quoted(&i.name)),
                lit("for"),
                lit(article_for(&c.name)),
                lit(&c.name),
                lit(":"),
                r("condition"),
                lit("."),
                d(),
            ]));
        }
        if let Some(sm) = &c.statemachine {
            heads.push(seq(vec![
                phrase("State machine"),
                lit(&sm.name),
                lit("for"),
                lit(article_for(&c.name)),
                lit(&c.name),
                lit(":"),
                d(),
                r("states"),
                star(r("transition")),
            ]));
        }
    }
    for a in &m.associations {
        heads.push(seq(vec![
            lit("Association"),
            lit(&a.name),
            lit(":"),
            d(),
            r("end"),
            plus(r("end")),
        ]));
    }
    let op_name = |name: &str| seq(words(name).split(' ').map(lit).collect());
    let mut operations: Vec<G> = Vec::new();
    for o in &m.operations {
        operations.push(op_name(&o.name));
        heads.push(seq(vec![
            lit("Operation"),
            op_name(&o.name),
            opt(seq(vec![
                lit("with"),
                r("bridge_parameter"),
                star(seq(vec![lit("and"), r("bridge_parameter")])),
            ])),
            lit("gives"),
            r("bridge_type"),
            opt(phrase("or refuses")),
            r("bridge_end"),
        ]));
    }
    let mut queries: Vec<G> = Vec::new();
    for q in &m.queries {
        queries.push(op_name(&q.name));
        heads.push(seq(vec![
            lit("Query"),
            op_name(&q.name),
            opt(seq(vec![lit("for"), r("small_article"), r("UPPER")])),
            opt(seq(vec![
                lit("with"),
                r("parameter"),
                star(seq(vec![lit("and"), r("parameter")])),
            ])),
            lit(":"),
            r("selection"),
            lit("."),
            d(),
        ]));
    }
    let mut requirements: Vec<G> = Vec::new();
    for q in &m.requirements {
        let name = lit(&format!("\"{}\"", q.name));
        requirements.push(name.clone());
        heads.push(seq(vec![
            lit("Requirement"),
            name,
            opt(seq(vec![lit("for"), r("small_article"), r("UPPER")])),
            r("requirement_rest"),
        ]));
    }
    if !m.instances.is_empty() {
        heads.push(r("instance"));
    }
    let mut rules = vec![
        ("replacement", alt(heads)),
        ("removable", removable),
        ("removal", alt(removals)),
    ];
    if !operations.is_empty() {
        rules.push(("removable_operation", alt(operations)));
    }
    if !queries.is_empty() {
        rules.push(("removable_query", alt(queries)));
    }
    if !requirements.is_empty() {
        rules.push(("removable_requirement", alt(requirements)));
    }
    rules
}

// ---------------------------------------------------------------- emitters

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// ISO-style EBNF, as in `model/grammar/tuml.ebnf`.
fn literals(g: &G, out: &mut std::collections::BTreeSet<String>) {
    match g {
        G::Lit(s) => {
            out.insert(s.clone());
        }
        G::Ref(_) => {}
        G::Seq(v) | G::Alt(v) => v.iter().for_each(|x| literals(x, out)),
        G::Opt(x) | G::Star(x) => literals(x, out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refs(g: &G, out: &mut Vec<&'static str>) {
        match g {
            G::Lit(_) => {}
            G::Ref(n) => out.push(n),
            G::Seq(v) | G::Alt(v) => v.iter().for_each(|x| refs(x, out)),
            G::Opt(x) | G::Star(x) => refs(x, out),
        }
    }

    fn shop() -> Model {
        let text = include_str!("../../../model/domain/shop.tuml");
        crate::tuml::parse(text).unwrap()
    }

    #[test]
    fn every_reference_is_defined_once() {
        let m = shop();
        for start in [Start::Model, Start::Patch] {
            for vocabulary in [None, Some(&m)] {
                let rules = rules(start, vocabulary);
                let names: Vec<_> = rules.iter().map(|r| r.0).collect();
                for (i, n) in names.iter().enumerate() {
                    assert!(!names[..i].contains(n), "rule {n} defined twice");
                }
                for (n, g) in &rules {
                    let mut used = Vec::new();
                    refs(g, &mut used);
                    for u in used {
                        assert!(
                            names.contains(&u) || TERMINALS.contains(&u),
                            "{n} refers to undefined {u}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn exports_are_deterministic_and_name_every_rule() {
        let m = shop();
        let rules = rules(Start::Patch, Some(&m));
        for text in [ebnf(&rules), gbnf(&rules), lark(&rules)] {
            for (n, _) in &rules {
                assert!(text.contains(&n.replace('_', "-")) || text.contains(n));
            }
        }
        assert_eq!(gbnf(&rules), gbnf(&super::rules(Start::Patch, Some(&m))));
        assert!(gbnf(&rules).starts_with("# Generated"));
        assert!(gbnf(&rules).contains("root ::= ws patch\n"));
    }

    #[test]
    fn vocabulary_restricts_removals_to_existing_names() {
        let m = shop();
        let text = lark(&rules(Start::Patch, Some(&m)));
        assert!(text.contains("removable: (\"Currency\" | \"Customer\" | \"Order\" | \"Places\")"));
        assert!(text.contains("\"Patch\" \"for\" \"Shop\" \",\" \"version\" \"1\""));
    }
}
