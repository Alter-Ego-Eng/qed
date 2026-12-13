//! The controlled natural language: parse, print, round trip, and error messages.

use qed_model::{canonical, ir::Model, tuml};

fn read(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn parse(text: &str) -> Model {
    tuml::parse(text).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn shop_parses_to_the_ir_fixture() {
    let model = parse(&read("model/domain/shop.tuml"));
    let fixture: Model = canonical::from_str(&read("model/fixtures/shop.ir.json")).unwrap();
    assert_eq!(model, fixture);
}

#[test]
fn model_files_are_canonical_and_round_trip() {
    for rel in [
        "model/domain/shop.tuml",
        "model/self/qed.tuml",
        "model/self/expressions.tuml",
    ] {
        let text = read(rel);
        let file =
            std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../")).join(rel);
        let parse =
            |t: &str| tuml::parse_with(t, &tuml::workspace::used_models(&file).unwrap()).unwrap();
        let model = parse(&text);
        let printed = tuml::print(&model).unwrap();
        assert_eq!(printed, text, "{rel} is not in canonical form");
        assert_eq!(parse(&printed), model, "{rel} does not round trip");
    }
}

const HEAD: &str = "Model T, version 1.\n\nA Color is one of: Red, Blue.\n\nA Box has:\n  - width: integer\n  - height: integer\n  - color: Color\n";

fn rule(condition: &str) -> String {
    format!("{HEAD}\nRule \"r\" for a Box:\n  {condition}.\n")
}

fn error(text: &str) -> String {
    tuml::parse(text).unwrap_err().to_string()
}

#[test]
fn precedence_and_grouping_round_trip() {
    for cond in [
        "(the width plus the height) times 2 is at most 100",
        "the width minus (the height minus 1) is greater than 0",
        "the width is at least 1 and (the color is equal to Red or the height is less than negative 3)",
        "not (the width is equal to 0) or the color is not equal to Blue",
        "(the width is equal to 1 or the width is equal to 2) and the height is equal to 2.5",
    ] {
        let text = rule(cond);
        let model = parse(&text);
        assert_eq!(tuml::print(&model).unwrap(), text, "not canonical: {cond}");
    }
}

#[test]
fn mixing_and_with_or_needs_parentheses() {
    let e = error(&rule(
        "the width is equal to 1 and the height is equal to 1 or the color is equal to Red",
    ));
    assert!(e.contains("cannot be mixed without parentheses"), "{e}");
}

#[test]
fn unknown_names_are_reported_with_their_position() {
    let e = error(&rule("the depth is at least 1"));
    assert_eq!(e, "line 11, column 7: Box has no attribute \"depth\"");
    let e = error(&rule("the color is equal to Green"));
    assert!(e.contains("Green is not a value of any enumeration"), "{e}");
}

#[test]
fn references_agree_in_number() {
    let text = "Model T, version 1.\nA Node has:\n  - next: list of reference to Node\n";
    assert!(error(text).contains("write \"references to\" here"));
}

#[test]
fn exactly_one_initial_state() {
    let text = format!("{HEAD}\nState machine Life for a Box:\n  - states: Open, Closed\n");
    assert!(error(&text).contains("mark one state as (initial)"));
}
