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
