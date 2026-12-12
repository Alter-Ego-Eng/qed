//! Conditional values: `(5 if …, 2 if …, otherwise 0)` parse to nested
//! `Choice` expressions, print back canonically, and their mistakes are
//! explained.

use qed_model::ir::Expr;
use qed_model::tuml;

const TANK: &str = include_str!("../../../model/fixtures/gate/conditional-values.tuml");

fn effects(m: &qed_model::ir::Model) -> Vec<&Expr> {
    m.classes[0]
        .statemachine
        .as_ref()
        .unwrap()
        .transitions
        .iter()
        .flat_map(|t| t.effect.iter().map(|a| &a.value))
        .collect()
}

#[test]
fn cases_nest_in_order() {
    let m = tuml::parse(TANK).unwrap();
    let fee = effects(&m)[2];
    // 5 if …, else (2 if …, else 0): the first case whose condition holds.
    let Expr::Choice { chosen, other, .. } = fee else {
        panic!("{fee:?}")
    };
    assert_eq!(**chosen, Expr::IntLit { value: 5 });
    let Expr::Choice { chosen, other, .. } = &**other else {
        panic!("{other:?}")
    };
    assert_eq!(**chosen, Expr::IntLit { value: 2 });
    assert_eq!(**other, Expr::IntLit { value: 0 });
}

#[test]
fn the_canonical_form_round_trips() {
    let m = tuml::parse(TANK).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), TANK);
}

#[test]
fn mistakes_are_explained() {
    let err = |from: &str, to: &str| {
        let text = TANK.replace(from, to);
        assert_ne!(text, TANK, "{from}");
        tuml::parse(&text).unwrap_err().to_string()
    };
    // Without the last case.
    let e = err(", otherwise 0)", ")");
    assert!(e.contains("otherwise …"), "{e}");
    // A value that is not in the model.
    let e = err(
        "the level minus the amount if",
        "the levl minus the amount if",
    );
    assert!(e.contains("no attribute \"levl\""), "{e}");
    // A misspelling in the condition is found too.
    let e = err("if the level is at least 20", "if the levle is at least 20");
    assert!(e.contains("no attribute \"levle\""), "{e}");
}
