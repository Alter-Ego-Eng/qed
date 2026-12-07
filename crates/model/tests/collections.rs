//! Bounded lists and texts (step 11): syntax, resolution and canonical printing.

use qed_model::ir::{Expr, ListOp};
use qed_model::tuml;

const LOGGER: &str = include_str!("../../../model/fixtures/logger.tuml");

#[test]
fn bounds_and_aggregates_resolve() {
    let m = tuml::parse(LOGGER).unwrap();
    let c = &m.classes[0];
    let readings = &c.attrs[0];
    assert_eq!(
        (readings.multiplicity.lower, readings.multiplicity.upper),
        (0, Some(8))
    );
    assert_eq!(c.attrs[1].length, Some(20));
    let sm = c.statemachine.as_ref().unwrap();
    let record = &sm.transitions[0];
    assert_eq!(record.updates.len(), 1);
    assert_eq!(record.updates[0].op, ListOp::Append);
    assert!(matches!(&record.effect[0].value, Expr::Sum { list } if list == "Logger.readings"));
    let reset = &sm.transitions[1];
    assert_eq!(reset.updates[0].op, ListOp::Clear);
    assert!(reset.updates[0].value.is_none());
    let rename = &sm.transitions[2];
    assert_eq!(rename.event.params[0].length, Some(20));
    assert!(matches!(&c.invariants[1].expr, Expr::ForAll { var, .. } if var == "value"));
}

#[test]
fn the_canonical_form_round_trips() {
    let m = tuml::parse(LOGGER).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), LOGGER);
}

#[test]
fn mistakes_are_explained() {
    let err = |text: &str| tuml::parse(text).unwrap_err().to_string();
    let head = "Model M, version 1.\n\nA T has:\n";
    assert!(err(&format!("{head}  - xs: list of at most 1 integer\n")).contains("optional"));
    assert!(err(&format!("{head}  - s: text of at most 0 characters\n")).contains("at least 1"));
    let clash = format!(
        "{head}  - xs: list of at most 3 integer from 0 to 5\n  - n: integer\n\n\
         Rule \"r\" for a T:\n  for each n of the xs, the n is at least 0.\n"
    );
    assert!(err(&clash).contains("already names"));
}
