//! The rules every grammar shares: declarations, items, conditions and values.

use super::*;

pub(super) fn common_rules() -> Vec<(&'static str, G)> {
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
                r("instance"),
                r("preference"),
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
                    // `each Part reachable through the components` (step 35d).
                    seq(vec![
                        r("UPPER"),
                        opt(seq(vec![phrase("reachable through the"), r("name")])),
                    ]),
                    seq(vec![r("name"), lit("of"), lit("the"), r("name")]),
                ]),
                opt(seq(vec![phrase("such that"), r("condition")])),
                // `, ordered by the total, highest first` (step 27).
                opt(seq(vec![
                    lit(","),
                    phrase("ordered by the"),
                    r("name"),
                    opt(seq(vec![lit(","), phrase("highest first")])),
                ])),
            ]),
        ),
        (
            "bridge",
            seq(vec![
                lit("Operation"),
                r("name"),
                // An operation of a class (step 35d).
                opt(seq(vec![lit("for"), r("small_article"), r("UPPER")])),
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
                // `, decreasing the n:`: a body calling the operation itself.
                seq(vec![
                    opt(seq(vec![lit(","), phrase("decreasing the"), r("name")])),
                    lit(":"),
                    d(),
                    plus(r("case")),
                ]),
            ]),
        ),
        (
            "case",
            seq(vec![
                lit("-"),
                alt(vec![lit("refuses"), r("value")]),
                alt(vec![
                    lit("otherwise"),
                    seq(vec![
                        lit("if"),
                        alt(vec![
                            // `if the e is a Binary [and …]`: the kind of the
                            // object the operation decreases (step 35e).
                            seq(vec![
                                r("kind_test"),
                                opt(seq(vec![lit("and"), r("condition")])),
                            ]),
                            r("condition"),
                        ]),
                    ]),
                ]),
            ]),
        ),
        (
            "kind_test",
            seq(vec![
                lit("the"),
                r("name"),
                lit("is"),
                r("small_article"),
                r("UPPER"),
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
                alt(vec![r("decimal_measure"), r("typename")]),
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
                alt(vec![r("decimal_measure"), r("typename")]),
            ]),
        ),
        // A measure with decimals (attributes and parameters): its resolution.
        (
            "decimal_measure",
            seq(vec![
                r("measure"),
                lit("with"),
                r("NUMBER"),
                lit("decimals"),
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
                r("measure"),
                r("UPPER"),
            ]),
        ),
        // A measure (step 48): whole numbers of a unit, an integer in the IR.
        ("measure", seq(vec![lit("measure"), lit("in"), r("unit")])),
        // The unit of a measure: names from `model/units/units.tuml`.
        (
            "unit",
            seq(vec![
                opt(r("unit_power")),
                r("name"),
                opt(seq(vec![lit("per"), opt(r("unit_power")), r("name")])),
            ]),
        ),
        ("unit_power", alt(vec![lit("square"), lit("cubic")])),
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
        // An instance (step 38a): `The House Courtyard has:` and its values.
        (
            "instance",
            seq(vec![
                lit("The"),
                r("UPPER"),
                r("UPPER"),
                alt(vec![
                    seq(vec![lit("."), d()]),
                    seq(vec![lit("has"), lit(":"), d(), plus(r("slot"))]),
                ]),
            ]),
        ),
        (
            "slot",
            seq(vec![
                lit("-"),
                r("name"),
                lit(":"),
                r("datum"),
                star(seq(vec![alt(vec![lit(","), lit("and")]), r("datum")])),
            ]),
        ),
        (
            "datum",
            alt(vec![
                seq(vec![opt(lit("negative")), r("NUMBER")]),
                r("STRING"),
                lit("true"),
                lit("false"),
                r("UPPER"),
            ]),
        ),
        // A preference (step 49): weighted, sourced, evaluated on instances.
        (
            "preference",
            seq(vec![
                lit("Preference"),
                r("STRING"),
                lit("for"),
                r("small_article"),
                r("UPPER"),
                lit(":"),
                r("condition"),
                lit("."),
                r("preference_items"),
                d(),
            ]),
        ),
        (
            "preference_items",
            seq(vec![
                seq(vec![lit("-"), lit("weight"), r("NUMBER")]),
                opt(seq(vec![
                    lit("-"),
                    lit("applies"),
                    lit("if"),
                    r("condition"),
                ])),
                opt(seq(vec![
                    lit("-"),
                    lit("conflicts"),
                    lit("with"),
                    r("STRING"),
                    star(seq(vec![alt(vec![lit(","), lit("and")]), r("STRING")])),
                ])),
                seq(vec![lit("-"), lit("source"), r("STRING")]),
                opt(seq(vec![
                    lit("-"),
                    lit("fix"),
                    lit(":"),
                    r("fix_effect"),
                    star(seq(vec![lit("and"), r("fix_effect")])),
                ])),
            ]),
        ),
        (
            "fix_effect",
            seq(vec![
                lit("set"),
                lit("the"),
                r("name"),
                lit("to"),
                r("value"),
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
                alt(vec![r("decimal_measure"), r("typename")]),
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
                // `- the house contains the spaces` (step 37d).
                star(r("reading")),
            ]),
        ),
        (
            "reading",
            seq(vec![
                lit("-"),
                lit("the"),
                r("name"),
                r("verb"),
                lit("the"),
                r("name"),
            ]),
        ),
        // The words of a declared verb: lowercase words that cannot follow
        // a value (`stands on`, `holds in its garden`).
        ("verb", plus(r("name"))),
        // `that the house stands on`, `that contains the space`.
        (
            "relative",
            seq(vec![
                lit("that"),
                alt(vec![
                    seq(vec![lit("the"), r("name"), r("verb")]),
                    seq(vec![r("verb"), lit("the"), r("name")]),
                ]),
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
                    opt(alt(vec![
                        seq(vec![phrase("of the"), r("name")]),
                        r("relative"),
                    ])),
                    phrase("such that"),
                    r("condition"),
                ]),
                seq(vec![
                    phrase("for each"),
                    r("name"),
                    opt(alt(vec![
                        seq(vec![phrase("of the"), r("name")]),
                        r("relative"),
                    ])),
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
                seq(vec![r("value"), phrase("starts with a digit")]),
                seq(vec![r("value"), phrase("has only letters and digits")]),
                // `the ids of the enums followed by the ids of the literals of
                // the enums are distinct` (step 28c).
                seq(vec![r("value"), phrase("are distinct")]),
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
                star(seq(vec![
                    alt(vec![lit("plus"), lit("minus"), phrase("followed by")]),
                    r("term"),
                ])),
            ]),
        ),
        (
            "term",
            seq(vec![r("power"), star(seq(vec![lit("times"), r("factor")]))]),
        ),
        // `2 to the power of the bits` (step 28c): the base 2 only.
        (
            "power",
            seq(vec![
                r("factor"),
                opt(seq(vec![phrase("to the power of"), r("factor")])),
                // A measure converted to another unit of its quantity.
                opt(seq(vec![lit("in"), r("unit")])),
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
                // The ends of a list (step 27).
                seq(vec![phrase("the first of the"), r("name")]),
                seq(vec![phrase("the last of the"), r("name")]),
                seq(vec![phrase("the length of"), r("factor")]),
                // Texts made from texts (step 35e).
                seq(vec![phrase("the lowercase of"), r("factor")]),
                seq(vec![
                    phrase("the character"),
                    r("position"),
                    lit("of"),
                    r("factor"),
                ]),
                seq(vec![
                    phrase("the characters"),
                    r("position"),
                    lit("to"),
                    r("position"),
                    lit("of"),
                    r("factor"),
                ]),
                // A library operation that never refuses (step 35d).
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
                ]),
                // `the source of the transition`: an attribute of an object.
                seq(vec![lit("the"), r("name"), lit("of"), r("factor")]),
                seq(vec![lit("the"), r("name"), opt(phrase("before the event"))]),
                seq(vec![lit("the"), r("name"), r("relative")]),
                // The element of the innermost quantifier, else the object.
                seq(vec![lit("its"), r("name")]),
                seq(vec![lit("("), r("value"), opt(r("cases")), lit(")")]),
                // A value computed in rounds (step 35c).
                seq(vec![
                    lit("("),
                    phrase("starting at"),
                    r("value"),
                    lit(","),
                    lit("the"),
                    r("name"),
                    lit("becomes"),
                    r("value"),
                    lit("until"),
                    r("condition"),
                    lit(","),
                    phrase("at most"),
                    r("NUMBER"),
                    lit("times"),
                    lit(")"),
                ]),
                // A text made character by character (step 35e).
                seq(vec![
                    lit("("),
                    phrase("the concatenation"),
                    lit(","),
                    phrase("for each character"),
                    r("name"),
                    phrase("at position"),
                    r("name"),
                    lit("of"),
                    r("factor"),
                    lit(","),
                    lit("of"),
                    r("value"),
                    lit(")"),
                ]),
                // A sum over a list (step 35c).
                seq(vec![
                    lit("("),
                    lit("the"),
                    lit("sum"),
                    lit(","),
                    phrase("for each"),
                    r("name"),
                    phrase("of the"),
                    r("name"),
                    lit(","),
                    lit("of"),
                    r("value"),
                    lit(")"),
                ]),
            ]),
        ),
        // A position in a text (step 35e): `of` follows it.
        (
            "position",
            alt(vec![
                r("NUMBER"),
                seq(vec![lit("("), r("value"), lit(")")]),
                seq(vec![lit("the"), r("name")]),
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
