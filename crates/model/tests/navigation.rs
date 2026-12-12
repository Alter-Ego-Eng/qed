//! Navigation down through containment (step 28a): `the source of the
//! transition`, `the milliseconds of the delay of the transition`. Kept as
//! `Member` expressions, printed back as written; mistakes explained.

use qed_model::ir::Expr;
use qed_model::tuml;

const MACHINES: &str = include_str!("../../../model/fixtures/gate/navigation.tuml");

fn members(e: &Expr, out: &mut Vec<String>) {
    if let Expr::Member { attr, .. } = e {
        out.push(attr.clone());
    }
    for c in qed_model::expr::children(e) {
        members(c, out);
    }
}

#[test]
fn the_canonical_form_round_trips() {
    let m = tuml::parse(MACHINES).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), MACHINES);
    let machine = m.classes.iter().find(|c| c.name == "Machine").unwrap();
    let mut found = Vec::new();
    for r in &machine.invariants {
        members(&r.expr, &mut found);
    }
    assert!(
        found.contains(&"Transition.source".to_string()),
        "{found:?}"
    );
    assert!(found.contains(&"State.final".to_string()), "{found:?}");
    // Chained: the milliseconds of (the delay of the transition).
    assert!(
        found.contains(&"Delay.milliseconds".to_string()),
        "{found:?}"
    );
    assert!(found.contains(&"Transition.delay".to_string()), "{found:?}");
}

const HEAD: &str = "Model M, version 1.\n\nA State has:\n  - id: identifier\n\nA Machine has:\n  - initial: identifier\n  - level: integer from 0 to 5, initially 0\n  - states: list of State\n\n";

fn error(rule: &str) -> String {
    tuml::parse(&format!("{HEAD}Rule \"r\" for a Machine:\n  {rule}\n"))
        .unwrap_err()
        .to_string()
}

#[test]
fn an_unknown_attribute_is_named_with_its_class() {
    let e = error("for each state of the states, the colour of the state is equal to the initial.");
    assert!(e.contains("State has no attribute \"colour\""), "{e}");
}

#[test]
fn only_objects_have_attributes() {
    let e = error("the id of the level is equal to the initial.");
    assert!(e.contains("is not one"), "{e}");
}

#[test]
fn a_list_of_another_object_is_refused_for_now() {
    let text = "Model M, version 1.\n\nA State has:\n  - ids: list of identifier\n\nA Machine has:\n  - initial: identifier\n  - states: list of State\n\nRule \"r\" for a Machine:\n  for each state of the states, the ids of the state is equal to the initial.\n";
    let e = tuml::parse(text).unwrap_err().to_string();
    assert!(e.contains("is a list"), "{e}");
}

#[test]
fn a_reference_reads_as_an_identifier_and_is_not_followed() {
    let text = "Model M, version 1.\n\nA State has:\n  - id: identifier\n  - final: boolean\n\nA Machine has:\n  - initial: reference to State\n  - states: list of State\n\nRule \"r\" for a Machine:\n  RULE\n";
    let ok = text.replace(
        "RULE",
        "there is a state of the states such that the id of the state is equal to the initial.",
    );
    tuml::parse(&ok).unwrap();
    let followed = text.replace("RULE", "the final of the initial is equal to false.");
    let e = tuml::parse(&followed).unwrap_err().to_string();
    assert!(e.contains("follows the initial, a reference"), "{e}");
}

#[test]
fn a_list_of_another_object_is_quantified() {
    let m = tuml::parse(MACHINES).unwrap();
    let chart = m.classes.iter().find(|c| c.name == "Chart").unwrap();
    let alls: Vec<bool> = chart
        .invariants
        .iter()
        .filter_map(|r| match &r.expr {
            Expr::ForAll { body, .. } => match &**body {
                Expr::ElementsOf { all, list, .. } => {
                    assert!(list == "Machine.states" || list == "Machine.transitions");
                    Some(*all)
                }
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(alls, vec![false, true]);
}

#[test]
fn a_list_of_another_object_must_be_one_of_its_lists() {
    let text = MACHINES.replace(
        "of the states of the machine",
        "of the colours of the machine",
    );
    let e = tuml::parse(&text).unwrap_err().to_string();
    assert!(e.contains("Machine has no list \"colours\""), "{e}");
}
