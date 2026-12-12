//! `the largest of the readings`, `the smallest of the readings`: kept as
//! written, with the value of an empty list filled in from the elements'
//! range (its lowest value for the largest, its highest for the smallest).

use qed_model::ir::{Expr, Extremum};
use qed_model::tuml;

const PROBE: &str = include_str!("../../../model/fixtures/gate/list-extremes.tuml");

fn extremes(e: &Expr, out: &mut Vec<(Extremum, i64)>) {
    if let Expr::Extreme {
        extremum, empty, ..
    } = e
    {
        out.push((extremum.clone(), *empty));
    }
    for c in qed_model::expr::children(e) {
        extremes(c, out);
    }
}

#[test]
fn the_canonical_form_round_trips_with_the_empty_values() {
    let m = tuml::parse(PROBE).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), PROBE);
    let rule = &m.classes[0].invariants[0].expr;
    let mut found = Vec::new();
    extremes(rule, &mut found);
    assert_eq!(found, [(Extremum::Largest, 10)]);
    let sm = m.classes[0].statemachine.as_ref().unwrap();
    let mut found = Vec::new();
    for t in &sm.transitions {
        for a in &t.effect {
            extremes(&a.value, &mut found);
        }
    }
    assert!(found.contains(&(Extremum::Smallest, 4000)), "{found:?}");
}

const HEAD: &str = "Model Logger, version 1.\n\nA Logger has:\n";

fn error(attrs: &str, rule: &str) -> String {
    tuml::parse(&format!(
        "{HEAD}{attrs}\nRule \"r\" for a Logger:\n  {rule}\n"
    ))
    .unwrap_err()
    .to_string()
}

#[test]
fn a_list_without_a_range_is_refused_with_the_reason() {
    let e = error(
        "  - readings: list of at most 8 integer\n",
        "the largest of the readings is at least 0.",
    );
    assert!(e.contains("needs integers with a range"), "{e}");
    let e = error(
        "  - names: list of at most 4 text\n",
        "the smallest of the names is at least 0.",
    );
    assert!(e.contains("needs integers with a range"), "{e}");
}

#[test]
fn a_single_value_is_not_a_list() {
    let e = error(
        "  - level: integer from 0 to 10, initially 0\n",
        "the largest of the level is at least 0.",
    );
    assert!(e.contains("not a list"), "{e}");
}
