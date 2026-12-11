//! Postconditions on transitions: `, afterwards CONDITION`, reading `the X
//! before the event` for the values before it.

use qed_model::ir::Expr;
use qed_model::tuml;

const PUMP: &str = "Model Pump, version 1.

A Pump has:
  - remaining: integer from 0 to 5000, initially 0
  - delivered: integer from 0 to 5000, initially 0

State machine Therapy for a Pump:
  - states: Running (initial), Done (final)
  - on tick with dose (integer from 1 to 100), Running becomes Running if the remaining is greater than 100, then set the remaining to the remaining minus the dose and set the delivered to the delivered plus the dose, afterwards the delivered plus the remaining is equal to the delivered before the event plus the remaining before the event
  - on stop, Running becomes Done, afterwards the delivered is at least the delivered before the event
";

#[test]
fn postconditions_parse_and_print_canonically() {
    let m = tuml::parse(PUMP).unwrap();
    let ts = &m.classes[0].statemachine.as_ref().unwrap().transitions;
    let post = ts[0].afterwards.as_ref().expect("a postcondition");
    assert!(qed_model::expr::any(post, &|e| matches!(
        e,
        Expr::Before { attr } if attr == "Pump.delivered"
    )));
    assert!(qed_model::expr::any(post, &|e| matches!(
        e,
        Expr::AttrRef { attr } if attr == "Pump.delivered"
    )));
    // Without effects, `afterwards` follows the target.
    assert!(ts[1].afterwards.is_some() && ts[1].effect.is_empty());
    assert_eq!(tuml::print(&m).unwrap(), PUMP);
}

#[test]
fn values_before_the_event_are_read_only_in_postconditions() {
    let err = |text: &str| tuml::parse(text).unwrap_err().to_string();
    let in_guard = PUMP.replace(
        "if the remaining is greater than 100, then",
        "if the remaining before the event is greater than 100, then",
    );
    assert!(
        err(&in_guard).contains("only after \"afterwards\""),
        "{}",
        err(&in_guard)
    );
    let in_effect = PUMP.replace(
        "set the remaining to the remaining minus the dose",
        "set the remaining to the remaining before the event minus the dose",
    );
    assert!(err(&in_effect).contains("only after \"afterwards\""));
    let rule = format!(
        "{PUMP}\nRule \"r\" for a Pump:\n  the delivered before the event is at most 5000.\n"
    );
    assert!(err(&rule).contains("only after \"afterwards\""));
}
