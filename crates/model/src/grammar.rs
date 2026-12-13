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
                star(alt(vec![r("derived"), r("mapping")])),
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
            ]),
        ),
        (
            "item",
            seq(vec![lit("-"), r("name"), lit(":"), r("term"), d()]),
        ),
        (
            "term",
            alt(vec![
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
                    lit("from"),
                    r("term"),
                    star(seq(vec![lit(","), lit("and"), r("term")])),
                ]),
                seq(vec![
                    lit("each"),
                    alt(vec![
                        seq(vec![r("UPPER"), phrase("identified by"), r("term")]),
                        seq(vec![
                            r("name"),
                            lit("of"),
                            r("term"),
                            opt(seq(vec![phrase("such that"), r("tcondition")])),
                        ]),
                    ]),
                ]),
                seq(vec![
                    lit("the"),
                    alt(vec![
                        seq(vec![lit("first"), lit("of"), r("term")]),
                        seq(vec![r("UPPER"), phrase("identified by"), r("term")]),
                        seq(vec![opt(lit("distinct")), r("name"), lit("of"), r("term")]),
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

fn common_rules() -> Vec<(&'static str, G)> {
    vec![
        ("description", plus(r("DESCLINE"))),
        (
            "uses",
            seq(vec![
                lit("uses"),
                alt(vec![
                    seq(vec![
                        r("UPPER"),
                        star(seq(vec![alt(vec![lit(","), lit("and")]), r("UPPER")])),
                        opt(seq(vec![lit("and"), r("libraries")])),
                    ]),
                    r("libraries"),
                ]),
            ]),
        ),
        (
            "libraries",
            seq(vec![
                lit("the"),
                alt(vec![lit("library"), lit("libraries")]),
                r("UPPER"),
                star(seq(vec![alt(vec![lit(","), lit("and")]), r("UPPER")])),
            ]),
        ),
        (
            "code_element",
            seq(vec![
                alt(vec![
                    // `An Attribute is defined in Qed.`: a type of another
                    // model, named before it is known (step 32a).
                    seq(vec![
                        r("article"),
                        r("UPPER"),
                        phrase("is defined in"),
                        r("UPPER"),
                        lit("."),
                    ]),
                    seq(vec![
                        r("article"),
                        alt(vec![r("UPPER"), r("STRING")]),
                        phrase("is defined in code ."),
                    ]),
                    seq(vec![
                        lit("Operation"),
                        alt(vec![r("name"), r("STRING")]),
                        phrase("is defined in code ."),
                    ]),
                ]),
                d(),
            ]),
        ),
        (
            "declaration",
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
            ]),
        ),
        (
            "query",
            seq(vec![
                lit("Query"),
                r("name"),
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
            ]),
        ),
        (
            "requirement",
            seq(vec![
                lit("Requirement"),
                r("STRING"),
                opt(seq(vec![lit("for"), r("small_article"), r("UPPER")])),
                r("requirement_rest"),
            ]),
        ),
        (
            "requirement_rest",
            seq(vec![
                opt(seq(vec![
                    lit(","),
                    lit("refining"),
                    r("STRING"),
                    star(seq(vec![lit("and"), r("STRING")])),
                ])),
                alt(vec![
                    seq(vec![lit("."), d()]),
                    seq(vec![
                        lit(":"),
                        d(),
                        plus(seq(vec![lit("-"), r("trace_item")])),
                    ]),
                ]),
            ]),
        ),
        (
            "trace_item",
            alt(vec![
                seq(vec![lit("Rule"), r("STRING")]),
                seq(vec![phrase("State machine"), r("UPPER")]),
                seq(vec![lit("state"), r("UPPER")]),
                seq(vec![
                    r("trigger"),
                    lit(","),
                    r("UPPER"),
                    lit("becomes"),
                    r("UPPER"),
                ]),
                seq(vec![lit("operation"), r("name")]),
                seq(vec![lit("query"), r("name")]),
                seq(vec![lit("the"), r("name")]),
                r("UPPER"),
            ]),
        ),
        (
            "selection",
            seq(vec![
                opt(seq(vec![
                    lit("the"),
                    opt(lit("distinct")),
                    r("name"),
                    lit("of"),
                ])),
                lit("each"),
                alt(vec![
                    r("UPPER"),
                    seq(vec![r("name"), lit("of"), lit("the"), r("name")]),
                ]),
                opt(seq(vec![phrase("such that"), r("condition")])),
            ]),
        ),
        (
            "bridge",
            seq(vec![
                lit("Operation"),
                r("name"),
                opt(seq(vec![
                    lit("with"),
                    r("bridge_parameter"),
                    star(seq(vec![lit("and"), r("bridge_parameter")])),
                ])),
                lit("gives"),
                r("bridge_type"),
                opt(phrase("or refuses")),
                r("bridge_end"),
            ]),
        ),
        (
            "bridge_end",
            alt(vec![
                seq(vec![lit("."), d()]),
                seq(vec![lit(":"), d(), plus(r("case"))]),
            ]),
        ),
        (
            "case",
            seq(vec![
                lit("-"),
                alt(vec![lit("refuses"), r("value")]),
                alt(vec![lit("otherwise"), seq(vec![lit("if"), r("condition")])]),
            ]),
        ),
        (
            "bridge_parameter",
            seq(vec![r("name"), lit("("), r("bridge_type"), lit(")")]),
        ),
        (
            "bridge_type",
            seq(vec![
                opt(seq(vec![phrase("list of at most"), r("NUMBER")])),
                r("typename"),
                opt(r("range")),
            ]),
        ),
        ("article", alt(vec![lit("A"), lit("An")])),
        ("small_article", alt(vec![lit("a"), lit("an")])),
        (
            "enumeration",
            seq(vec![
                r("article"),
                r("UPPER"),
                phrase("is one of :"),
                r("literals"),
            ]),
        ),
        (
            "literals",
            alt(vec![
                seq(vec![
                    r("UPPER"),
                    star(seq(vec![lit(","), r("UPPER")])),
                    lit("."),
                    d(),
                ]),
                seq(vec![d(), plus(seq(vec![lit("-"), r("UPPER"), d()]))]),
            ]),
        ),
        (
            "class",
            seq(vec![r("article"), r("UPPER"), r("class_body")]),
        ),
        (
            "class_body",
            alt(vec![
                seq(vec![lit("has"), lit(":"), d(), r("attributes")]),
                seq(vec![
                    lit("has"),
                    lit("no"),
                    lit("attributes"),
                    lit("."),
                    d(),
                ]),
                seq(vec![
                    lit("is"),
                    r("kind"),
                    alt(vec![
                        seq(vec![lit("and"), lit("has"), lit(":"), d(), r("attributes")]),
                        seq(vec![lit("."), d()]),
                    ]),
                ]),
            ]),
        ),
        (
            "kind",
            alt(vec![
                lit("abstract"),
                seq(vec![
                    r("small_article"),
                    opt(lit("abstract")),
                    phrase("kind of"),
                    r("UPPER"),
                ]),
            ]),
        ),
        ("attributes", plus(r("attribute"))),
        (
            "attribute",
            seq(vec![
                lit("-"),
                r("name"),
                lit(":"),
                r("type"),
                opt(r("range")),
                opt(seq(vec![lit(","), lit("initially"), r("literal")])),
                d(),
            ]),
        ),
        (
            "range",
            seq(vec![lit("from"), r("bound"), lit("to"), r("bound")]),
        ),
        ("bound", seq(vec![opt(lit("negative")), r("NUMBER")])),
        (
            "literal",
            alt(vec![
                r("bound"),
                r("STRING"),
                lit("true"),
                lit("false"),
                r("UPPER"),
            ]),
        ),
        (
            "type",
            seq(vec![
                opt(r("multiplicity")),
                opt(seq(vec![
                    alt(vec![lit("reference"), lit("references")]),
                    lit("to"),
                ])),
                r("typename"),
            ]),
        ),
        (
            "multiplicity",
            alt(vec![
                lit("optional"),
                seq(vec![
                    phrase("list of"),
                    opt(seq(vec![phrase("at most"), r("NUMBER")])),
                ]),
                phrase("one or more"),
            ]),
        ),
        (
            "typename",
            alt(vec![
                seq(vec![lit("text"), opt(r("text_length"))]),
                lit("integer"),
                lit("decimal"),
                lit("boolean"),
                lit("identifier"),
                r("UPPER"),
            ]),
        ),
        (
            "text_length",
            seq(vec![
                lit("of"),
                phrase("at most"),
                r("NUMBER"),
                lit("characters"),
            ]),
        ),
        (
            "derived",
            seq(vec![
                lit("The"),
                r("name"),
                lit("of"),
                r("small_article"),
                r("UPPER"),
                lit("is"),
                r("value"),
                lit("."),
                d(),
            ]),
        ),
        (
            "rule",
            seq(vec![
                lit("Rule"),
                r("STRING"),
                lit("for"),
                r("small_article"),
                r("UPPER"),
                lit(":"),
                r("condition"),
                lit("."),
                d(),
            ]),
        ),
        (
            "statemachine",
            seq(vec![r("machine_head"), r("states"), star(r("transition"))]),
        ),
        (
            "machine_head",
            seq(vec![
                phrase("State machine"),
                r("UPPER"),
                lit("for"),
                r("small_article"),
                r("UPPER"),
                lit(":"),
                d(),
            ]),
        ),
        (
            "states",
            seq(vec![
                phrase("- states :"),
                alt(vec![
                    seq(vec![r("state"), star(seq(vec![lit(","), r("state")]))]),
                    plus(seq(vec![lit("-"), r("state"), d()])),
                ]),
            ]),
        ),
        (
            "state",
            seq(vec![
                r("UPPER"),
                opt(seq(vec![
                    lit("("),
                    alt(vec![
                        seq(vec![lit("initial"), opt(phrase("and final"))]),
                        lit("final"),
                    ]),
                    lit(")"),
                ])),
            ]),
        ),
        (
            "trigger",
            alt(vec![
                seq(vec![lit("on"), r("name")]),
                seq(vec![lit("after"), r("duration")]),
            ]),
        ),
        (
            "duration",
            seq(vec![
                r("NUMBER"),
                alt(crate::tuml::names::UNITS
                    .iter()
                    .flat_map(|(one, many, _)| [lit(one), lit(many)])
                    .collect()),
            ]),
        ),
        (
            "transition",
            seq(vec![
                lit("-"),
                alt(vec![
                    seq(vec![
                        lit("on"),
                        r("name"),
                        opt(seq(vec![
                            lit("with"),
                            r("parameter"),
                            star(seq(vec![lit("and"), r("parameter")])),
                        ])),
                    ]),
                    seq(vec![lit("after"), r("duration")]),
                ]),
                lit(","),
                r("UPPER"),
                lit("becomes"),
                r("UPPER"),
                opt(seq(vec![lit("if"), r("condition")])),
                opt(seq(vec![
                    lit(","),
                    lit("then"),
                    r("effect"),
                    star(seq(vec![lit("and"), r("effect")])),
                ])),
                opt(seq(vec![lit(","), lit("afterwards"), r("condition")])),
                d(),
            ]),
        ),
        (
            "parameter",
            seq(vec![
                r("name"),
                lit("("),
                r("typename"),
                opt(r("range")),
                lit(")"),
            ]),
        ),
        (
            "effect",
            alt(vec![
                seq(vec![
                    lit("set"),
                    lit("the"),
                    r("name"),
                    lit("to"),
                    alt(vec![r("call"), r("value")]),
                ]),
                seq(vec![
                    lit("add"),
                    r("value"),
                    lit("to"),
                    lit("the"),
                    r("name"),
                ]),
                seq(vec![lit("clear"), lit("the"), r("name")]),
            ]),
        ),
        (
            "call",
            seq(vec![
                phrase("the result of"),
                r("name"),
                opt(seq(vec![
                    lit("with"),
                    lit("("),
                    r("value"),
                    star(seq(vec![lit(","), r("value")])),
                    lit(")"),
                ])),
                opt(phrase("or refuse")),
            ]),
        ),
        (
            "association",
            seq(vec![
                lit("Association"),
                r("UPPER"),
                lit(":"),
                d(),
                r("end"),
                plus(r("end")),
            ]),
        ),
        (
            "end",
            seq(vec![
                lit("-"),
                r("name"),
                lit(":"),
                opt(r("multiplicity")),
                r("UPPER"),
                d(),
            ]),
        ),
        (
            "condition",
            seq(vec![
                r("clause"),
                opt(alt(vec![
                    plus(seq(vec![lit("and"), r("clause")])),
                    plus(seq(vec![lit("or"), r("clause")])),
                ])),
            ]),
        ),
        (
            "clause",
            alt(vec![
                // The list may be left out: the one whose elements the
                // name names (step 29e).
                seq(vec![
                    phrase("there is"),
                    alt(vec![r("small_article"), lit("no")]),
                    r("name"),
                    opt(seq(vec![phrase("of the"), r("name")])),
                    phrase("such that"),
                    r("condition"),
                ]),
                seq(vec![
                    phrase("for each"),
                    r("name"),
                    opt(seq(vec![phrase("of the"), r("name")])),
                    lit(","),
                    r("condition"),
                ]),
                // `no two states have the same name` (31a).
                seq(vec![
                    phrase("no two"),
                    r("name"),
                    opt(seq(vec![phrase("such that"), r("condition")])),
                    lit("have"),
                    r("same_key"),
                    star(seq(vec![lit("and"), r("same_key")])),
                ]),
                seq(vec![lit("not"), lit("("), r("condition"), lit(")")]),
                seq(vec![lit("("), r("condition"), lit(")")]),
                r("comparison"),
            ]),
        ),
        (
            "same_key",
            seq(vec![
                phrase("the same"),
                r("name"),
                star(seq(vec![phrase("of the"), r("name")])),
            ]),
        ),
        (
            "comparison",
            alt(vec![
                seq(vec![r("value"), lit("is"), r("relation"), r("value")]),
                // `the upper of the multiplicity is absent`: an optional value.
                seq(vec![
                    r("value"),
                    lit("is"),
                    alt(vec![lit("present"), lit("absent")]),
                ]),
                // `… is reachable from the initial through the transitions
                // from the source to the target`.
                seq(vec![
                    r("value"),
                    phrase("is reachable from"),
                    r("value"),
                    phrase("through the"),
                    r("name"),
                    phrase("from the"),
                    r("name"),
                    phrase("to the"),
                    r("name"),
                ]),
                seq(vec![r("value"), lit("contains"), r("value")]),
                // `the name starts with a capital letter`.
                seq(vec![
                    r("value"),
                    phrase("starts with"),
                    alt(vec![lit("a"), lit("an")]),
                    alt(vec![lit("capital"), lit("lowercase")]),
                    lit("letter"),
                ]),
                seq(vec![r("value"), phrase("has only letters and digits")]),
                // An accepted phrase for a comparison (`does not exceed`).
                seq(vec![r("value"), r("accepted"), r("value")]),
                // Compact comparisons (step 29e).
                seq(vec![
                    r("value"),
                    lit("is"),
                    opt(lit("not")),
                    lit("between"),
                    r("value"),
                    lit("and"),
                    r("value"),
                ]),
                seq(vec![
                    r("value"),
                    lit("is"),
                    opt(lit("not")),
                    alt(vec![lit("positive"), lit("empty")]),
                ]),
                seq(vec![
                    r("value"),
                    lit("is"),
                    opt(lit("not")),
                    phrase("one of"),
                    r("value"),
                    star(seq(vec![lit(","), r("literal")])),
                ]),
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
        (
            // Step 29c: read as the canonical comparison (`tuml::fix::TOLERATED`).
            "accepted",
            alt(crate::tuml::fix::TOLERATED
                .iter()
                .filter(|(_, _, accepted)| *accepted)
                .map(|(written, _, _)| phrase(written))
                .collect()),
        ),
        (
            "value",
            seq(vec![
                r("term"),
                star(seq(vec![alt(vec![lit("plus"), lit("minus")]), r("term")])),
            ]),
        ),
        (
            "term",
            seq(vec![
                r("factor"),
                star(seq(vec![lit("times"), r("factor")])),
            ]),
        ),
        (
            "factor",
            alt(vec![
                r("NUMBER"),
                r("STRING"),
                lit("true"),
                lit("false"),
                seq(vec![lit("negative"), r("factor")]),
                r("UPPER"),
                seq(vec![phrase("the number of the"), r("name")]),
                seq(vec![phrase("the sum of the"), r("name")]),
                seq(vec![phrase("the largest of the"), r("name")]),
                seq(vec![phrase("the smallest of the"), r("name")]),
                seq(vec![phrase("the length of"), r("factor")]),
                // `the source of the transition`: an attribute of an object.
                seq(vec![lit("the"), r("name"), lit("of"), r("factor")]),
                seq(vec![lit("the"), r("name"), opt(phrase("before the event"))]),
                // The element of the innermost quantifier, else the object.
                seq(vec![lit("its"), r("name")]),
                seq(vec![lit("("), r("value"), opt(r("cases")), lit(")")]),
            ]),
        ),
        // A conditional value: `(5 if …, 2 if …, otherwise 0)`.
        (
            "cases",
            seq(vec![
                lit("if"),
                r("condition"),
                lit(","),
                star(seq(vec![r("value"), lit("if"), r("condition"), lit(",")])),
                lit("otherwise"),
                r("value"),
            ]),
        ),
        ("name", plus(r("LOWER"))),
    ]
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

/// The words of the language and their roles, computed from the grammars of
/// models, patches and target models (`qed language`): a word in the
/// `typename` rule is a type word, `true` and `false` in `literal` are values,
/// a capitalised word opens a declaration or operation, and every other word
/// connects the parts of a sentence. Words are sorted by spelling.
pub fn language() -> Language {
    use std::collections::BTreeMap;
    let mut words: BTreeMap<String, (Role, Vec<Grammar>)> = BTreeMap::new();
    for (start, grammar) in [
        (Start::Model, Grammar::ModelText),
        (Start::Patch, Grammar::PatchText),
        (Start::Target, Grammar::TargetText),
    ] {
        let rules = rules(start, None);
        let in_rule = |name: &str| {
            let mut out = std::collections::BTreeSet::new();
            for (_, g) in rules.iter().filter(|(n, _)| *n == name) {
                literals(g, &mut out);
            }
            out
        };
        let (types, values) = (in_rule("typename"), in_rule("literal"));
        let mut all = std::collections::BTreeSet::new();
        for (_, g) in &rules {
            literals(g, &mut all);
        }
        for w in all.into_iter().filter(|w| {
            w.starts_with(|c: char| c.is_ascii_alphabetic())
                && w.chars().all(|c| c.is_ascii_alphanumeric())
        }) {
            let role = if types.contains(&w) {
                Role::TypeWord
            } else if values.contains(&w) {
                Role::Value
            } else if w.starts_with(|c: char| c.is_ascii_uppercase()) {
                Role::Opener
            } else {
                Role::Connector
            };
            let entry = words.entry(w).or_insert((role, Vec::new()));
            entry.1.push(grammar.clone());
        }
    }
    Language {
        name: "qed".into(),
        scope: "source.tuml".into(),
        extensions: vec!["tuml".into(), "tpatch".into()],
        description_marker: ">".into(),
        tolerances: crate::tuml::fix::TOLERATED
            .iter()
            .map(
                |(written, canonical, accepted)| crate::language::Tolerance {
                    written: (*written).to_string(),
                    canonical: (*canonical).to_string(),
                    accepted: *accepted,
                },
            )
            .collect(),
        words: words
            .into_iter()
            .map(|(spelling, (role, grammars))| Word {
                spelling,
                role,
                grammars,
            })
            .collect(),
    }
}

/// A TextMate grammar for editors (VS Code, and others that read TextMate
/// grammars), generated from the language's words, so syntax colouring knows
/// exactly the language's words. Descriptions are Markdown.
pub fn textmate(language: &Language) -> String {
    let alt = |roles: &[Role]| {
        language
            .words
            .iter()
            .filter(|w| roles.contains(&w.role))
            .map(|w| w.spelling.as_str())
            .collect::<Vec<_>>()
            .join("|")
    };
    let marker = regex_escape(&language.description_marker);
    let grammar = serde_json::json!({
        "$comment": "Generated by `qed language --format textmate` from the language's words (model/self/language.tuml). Do not edit.",
        "name": language.name,
        "scopeName": language.scope,
        "fileTypes": language.extensions,
        "patterns": [
            {"include": "#description"},
            {"include": "#string"},
            {"include": "#number"},
            {"include": "#opener"},
            {"include": "#type"},
            {"include": "#value"},
            {"include": "#connector"},
            {"include": "#name"},
            {"include": "#punctuation"}
        ],
        "repository": {
            "description": {
                "name": "comment.block.documentation.tuml",
                "match": format!("^\\s*{marker}.*$")
            },
            "string": {"name": "string.quoted.double.tuml", "match": "\"[^\"\\n]*\""},
            "number": {"name": "constant.numeric.tuml", "match": "\\b[0-9]+(\\.[0-9]+)?\\b"},
            "opener": {
                "name": "keyword.control.tuml",
                "match": format!("\\b({})\\b", alt(&[Role::Opener]))
            },
            "type": {
                "name": "support.type.tuml",
                "match": format!("\\b({})\\b", alt(&[Role::TypeWord]))
            },
            "value": {
                "name": "constant.language.tuml",
                "match": format!("\\b({})\\b", alt(&[Role::Value]))
            },
            "connector": {
                "name": "keyword.other.tuml",
                "match": format!("\\b({})\\b", alt(&[Role::Connector]))
            },
            "name": {
                "name": "entity.name.type.tuml",
                "match": "\\b[A-Z][A-Za-z0-9]*\\b"
            },
            "punctuation": {"name": "punctuation.separator.tuml", "match": "[:,.()\\-]"}
        }
    });
    let mut out = serde_json::to_string_pretty(&grammar).expect("a grammar is JSON");
    out.push('\n');
    out
}

/// The editor's language settings (VS Code `language-configuration.json`):
/// brackets, quotes, what a word is, and indentation after a line ending with
/// a colon.
pub fn editor_settings(language: &Language) -> String {
    let settings = serde_json::json!({
        "$comment": format!("Generated by `qed language --format editor` for {} files. Do not edit.", language.name),
        "brackets": [["(", ")"]],
        "autoClosingPairs": [
            {"open": "(", "close": ")"},
            {"open": "\"", "close": "\""}
        ],
        "surroundingPairs": [["(", ")"], ["\"", "\""]],
        "wordPattern": "[A-Za-z][A-Za-z0-9]*",
        "onEnterRules": [{
            "beforeText": format!("^\\s*{}", regex_escape(&language.description_marker)),
            "action": {"indent": "none", "appendText": format!("{} ", language.description_marker)}
        }],
        "indentationRules": {
            "increaseIndentPattern": ":\\s*$",
            "decreaseIndentPattern": "^\\s*$"
        }
    });
    let mut out = serde_json::to_string_pretty(&settings).expect("settings are JSON");
    out.push('\n');
    out
}

fn regex_escape(s: &str) -> String {
    s.chars()
        .flat_map(|c| {
            let special = "\\.^$|?*+()[]{}".contains(c);
            special
                .then_some('\\')
                .into_iter()
                .chain(std::iter::once(c))
        })
        .collect()
}

pub fn ebnf(rules: &[(&'static str, G)]) -> String {
    fn go(g: &G, top: bool) -> String {
        match g {
            G::Lit(s) => quote(s),
            G::Ref(n) => n.to_string(),
            G::Seq(v) => v.iter().map(|x| go(x, false)).collect::<Vec<_>>().join(" "),
            G::Alt(v) => {
                let s = v
                    .iter()
                    .map(|x| go(x, false))
                    .collect::<Vec<_>>()
                    .join(" | ");
                if top { s } else { format!("( {s} )") }
            }
            G::Opt(x) => format!("[ {} ]", go(x, true)),
            G::Star(x) => format!("{{ {} }}", go(x, true)),
        }
    }
    let mut out = String::from(
        "(* Generated by `qed grammar`. Terminals:\n   UPPER = [A-Z][A-Za-z0-9]* ; LOWER = [a-z][a-z0-9]* (not a reserved word) ;\n   NUMBER = [0-9]+ [\".\" [0-9]+] ; STRING = '\"' ... '\"' ;\n   DESCLINE = a line starting with \">\" (free Markdown text) *)\n\n",
    );
    for (name, g) in rules {
        out += &format!("{name} = {} ;\n", go(g, true));
    }
    out
}

/// GBNF for llama.cpp-compatible engines. Spacing is optional between tokens.
pub fn gbnf(rules: &[(&'static str, G)]) -> String {
    fn name(n: &str) -> String {
        match n {
            "UPPER" => "upper".into(),
            "LOWER" => "lower".into(),
            "NUMBER" => "number".into(),
            "STRING" => "string".into(),
            "DESCLINE" => "descline".into(),
            other => other.replace('_', "-"),
        }
    }
    fn go(g: &G) -> String {
        match g {
            G::Lit(s) => format!("{} ws", quote(s)),
            G::Ref(n) => name(n),
            G::Seq(v) => v.iter().map(go).collect::<Vec<_>>().join(" "),
            G::Alt(v) => format!("( {} )", v.iter().map(go).collect::<Vec<_>>().join(" | ")),
            G::Opt(x) => format!("( {} )?", go(x)),
            G::Star(x) => format!("( {} )*", go(x)),
        }
    }
    let mut out = String::from("# Generated by `qed grammar --format gbnf`.\n");
    out += &format!("root ::= ws {}\n", name(rules[0].0));
    for (n, g) in rules {
        out += &format!("{} ::= {}\n", name(n), go(g));
    }
    out += "upper ::= [A-Z] [A-Za-z0-9]* ws\n";
    out += "lower ::= [a-z] [a-z0-9]* ws\n";
    out += "number ::= [0-9]+ (\".\" [0-9]+)? ws\n";
    out += "string ::= \"\\\"\" ( [^\"\\\\] | \"\\\\\" [\"\\\\] )* \"\\\"\" ws\n";
    out += "descline ::= \">\" [^\\n]* ws\n";
    out += "ws ::= [ \\t\\n]*\n";
    out
}

/// Lark grammar (Earley). Whitespace is ignored between tokens.
pub fn lark(rules: &[(&'static str, G)]) -> String {
    fn go(g: &G) -> String {
        match g {
            G::Lit(s) => quote(s),
            G::Ref(n) => n.to_string(),
            G::Seq(v) => v.iter().map(go).collect::<Vec<_>>().join(" "),
            G::Alt(v) => format!("({})", v.iter().map(go).collect::<Vec<_>>().join(" | ")),
            G::Opt(x) => format!("[{}]", go(x)),
            G::Star(x) => format!("({})*", go(x)),
        }
    }
    let mut out = String::from("// Generated by `qed grammar --format lark`.\n");
    out += &format!("start: {}\n", rules[0].0);
    for (n, g) in rules {
        out += &format!("{n}: {}\n", go(g));
    }
    out += "UPPER: /[A-Z][A-Za-z0-9]*/\n";
    out += "LOWER: /[a-z][a-z0-9]*/\n";
    out += "NUMBER: /[0-9]+(\\.[0-9]+)?/\n";
    out += "STRING: /\"([^\"\\\\]|\\\\[\"\\\\])*\"/\n";
    out += "DESCLINE: />[^\\n]*/\n";
    out += "%import common.WS\n%ignore WS\n";
    out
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
