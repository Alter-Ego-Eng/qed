//! Optional values in conditions: `the nickname is absent`, `the age is
//! present`; only an optional value can be either.

use qed_model::ir::Expr;
use qed_model::tuml;

const CONTACTS: &str = include_str!("../../../model/fixtures/gate/optional-values.tuml");

#[test]
fn presence_round_trips() {
    let m = tuml::parse(CONTACTS).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), CONTACTS);
    let rules = &m.classes[0].invariants;
    let found = rules
        .iter()
        .filter(|r| qed_model::expr::any(&r.expr, &|e| matches!(e, Expr::Presence { .. })))
        .count();
    assert_eq!(found, 2);
}

#[test]
fn only_an_optional_value_can_be_absent() {
    let text = CONTACTS.replace("the nickname is absent", "the name is absent");
    let e = tuml::parse(&text).unwrap_err().to_string();
    assert!(e.contains("only an optional value can be absent"), "{e}");
}
