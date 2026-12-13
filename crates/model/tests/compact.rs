//! Step 29e: compact comparisons read as the comparisons they stand for.

use qed_model::tuml;

fn rule(condition: &str) -> String {
    format!(
        "Model T, version 1.\n\nA Mode is one of: Idle, Running, Off.\n\nA Pump has:\n  - level: integer from 0 to 9, initially 0\n  - mode: Mode, initially Idle\n\nRule \"r\" for a Pump:\n  {condition}.\n"
    )
}

fn same(short: &str, long: &str) {
    let a = tuml::parse(&rule(short)).unwrap_or_else(|e| panic!("{short}: {e}"));
    let b = tuml::parse(&rule(long)).unwrap_or_else(|e| panic!("{long}: {e}"));
    assert_eq!(a, b, "{short}");
}

#[test]
fn between_and_one_of_mean_their_comparisons() {
    same(
        "the level is between 1 and 5",
        "the level is at least 1 and the level is at most 5",
    );
    same(
        "the level is not between 1 and 5",
        "the level is less than 1 or the level is greater than 5",
    );
    same(
        "the mode is one of Idle, Off",
        "the mode is equal to Idle or the mode is equal to Off",
    );
    same(
        "the mode is not one of Idle, Off",
        "the mode is not equal to Idle and the mode is not equal to Off",
    );
    // Inside another connective, the printer adds the parentheses.
    same(
        "the level is between 1 and 5 or the mode is equal to Off",
        "(the level is at least 1 and the level is at most 5) or the mode is equal to Off",
    );
}

#[test]
fn a_list_ends_before_a_word_that_is_no_value() {
    let text = rule("the level is at most 9")
        + "\nState machine Life for a Pump:\n  - states: Idle (initial), Running (final)\n  - on start, Idle becomes Running if the mode is one of Idle, Off, then set the level to 1\n";
    let m = tuml::parse(&text).unwrap();
    let printed = tuml::print(&m).unwrap();
    assert!(
        printed.contains(
            "if the mode is equal to Idle or the mode is equal to Off, then set the level to 1"
        ),
        "{printed}"
    );
}

#[test]
fn fmt_keeps_shortcuts_as_written() {
    let text = rule("the level is between 1 and 5 and the mode is one of Idle, Off")
        .replace("is between", "is  between");
    let formatted = tuml::format(&text).unwrap();
    assert_eq!(formatted, text.replace("is  between", "is between"));
    assert_eq!(
        tuml::parse(&formatted).unwrap(),
        tuml::parse(&text).unwrap()
    );
}

const ROADS: &str = "Model Roads, version 1.

A Place has:
  - name: identifier

A Road has:
  - start: identifier
  - end: identifier
  - length: integer from 1 to 500

A Map has:
  - home: identifier
  - places: one or more Place
  - roads: list of Road
";

fn roads(rule: &str) -> Result<qed_model::ir::Model, String> {
    tuml::parse(&format!("{ROADS}\nRule \"r\" for a Map:\n  {rule}.\n")).map_err(|e| e.to_string())
}

fn same_roads(short: &str, long: &str) {
    let a = roads(short).unwrap_or_else(|e| panic!("{short}: {e}"));
    let b = roads(long).unwrap_or_else(|e| panic!("{long}: {e}"));
    assert_eq!(a, b, "{short}");
}

#[test]
fn quantifiers_find_their_list_and_its_names_the_element() {
    same_roads(
        "for each place, its name is reachable from the home through the roads from the start to the end",
        "for each place of the places, the name of the place is reachable from the home through the roads from the start to the end",
    );
    same_roads(
        "there is a place such that its name is equal to the home",
        "there is a place of the places such that the name of the place is equal to the home",
    );
    same_roads(
        "there is no road such that its length is greater than 400",
        "not (there is a road of the roads such that the length of the road is greater than 400)",
    );
    // Without a quantifier, `its` is the object's own attribute.
    same_roads(
        "its home is equal to its home",
        "the home is equal to the home",
    );
}

#[test]
fn a_singular_that_names_no_list_or_several_is_an_error() {
    let e = roads("for each city, its name is equal to the home").unwrap_err();
    assert!(
        e.contains("no list here has elements of the class City"),
        "{e}"
    );
    let text = ROADS.replace(
        "  - roads: list of Road\n",
        "  - roads: list of Road\n  - detours: list of Road\n",
    );
    let e = tuml::parse(&format!("{text}\nRule \"r\" for a Map:\n  there is no road such that its length is greater than 400.\n"))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("several lists have elements of the class Road (the roads, the detours)"),
        "{e}"
    );
}

#[test]
fn the_canonical_print_of_a_length_attribute_reads_back() {
    // `the length of the road` is the road's attribute, not a number of
    // characters: the canonical print means what was written.
    let m = roads("there is no road such that its length is greater than 400").unwrap();
    let printed = tuml::print(&m).unwrap();
    assert!(
        printed.contains("the length of the road is greater than 400"),
        "{printed}"
    );
    assert_eq!(tuml::parse(&printed).unwrap(), m);
}

#[test]
fn positive_and_empty_mean_their_comparisons() {
    same("the level is positive", "the level is greater than 0");
    same("the level is not positive", "the level is at most 0");
    let doses = |c: &str| {
        tuml::parse(&format!(
            "Model D, version 1.\n\nA Pump has:\n  - doses: list of at most 4 integer from 0 to 9\n  - note: text of at most 20 characters, initially \"\"\n\nRule \"r\" for a Pump:\n  {c}.\n"
        ))
        .unwrap_or_else(|e| panic!("{c}: {e}"))
    };
    assert_eq!(
        doses("the doses is empty"),
        doses("the number of the doses is equal to 0")
    );
    assert_eq!(
        doses("the doses is not empty"),
        doses("the number of the doses is greater than 0")
    );
    assert_eq!(
        doses("the note is empty"),
        doses("the length of the note is equal to 0")
    );
}
