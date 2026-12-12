//! Derived values (`The room of a Tank is the capacity minus the level.`):
//! read like attributes, kept as `DerivedRef` in the IR so the model prints
//! back as written, expanded where used before the gate and the generators
//! read the model; changed and removed by patches; their mistakes explained.

use qed_model::derived;
use qed_model::ir::Expr;
use qed_model::tuml;

const TANK: &str = include_str!("../../../model/fixtures/gate/derived-values.tuml");

#[test]
fn the_canonical_form_round_trips() {
    let m = tuml::parse(TANK).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), TANK);
    let names: Vec<&str> = m.classes[0]
        .derived
        .iter()
        .map(|d| d.name.as_str())
        .collect();
    assert_eq!(names, ["room", "doubleRoom"]);
}

#[test]
fn uses_stay_references_until_expanded() {
    let m = tuml::parse(TANK).unwrap();
    let double = &m.classes[0].derived[1].value;
    let Expr::Binary { lhs, .. } = double else {
        panic!("{double:?}")
    };
    assert_eq!(
        **lhs,
        Expr::DerivedRef {
            derived: "Tank.room".into()
        }
    );
    // Expanded: no reference is left anywhere, and the rule reads the value.
    let x = derived::expand(&m);
    let json = serde_json::to_string(&x).unwrap();
    assert!(!json.contains("DerivedRef"), "{json}");
    let rule = &x.classes[0].invariants[0].expr;
    let Expr::Binary { lhs, .. } = rule else {
        panic!("{rule:?}")
    };
    assert!(matches!(**lhs, Expr::Binary { .. }), "{lhs:?}");
}

#[test]
fn a_model_without_derived_values_is_unchanged() {
    let text = include_str!("../../../model/domain/pump.tuml");
    let m = tuml::parse(text).unwrap();
    assert_eq!(derived::expand(&m), m);
}

fn error(text: &str) -> String {
    tuml::parse(text).unwrap_err().to_string()
}

const HEAD: &str =
    "Model Tank, version 1.\n\nA Tank has:\n  - level: integer from 0 to 100, initially 0\n\n";

#[test]
fn a_value_used_before_it_is_written_is_refused() {
    let e = error(&format!(
        "{HEAD}The double of a Tank is the single times 2.\n\nThe single of a Tank is the level.\n"
    ));
    assert!(
        e.contains("the single is a derived value written later"),
        "{e}"
    );
}

#[test]
fn a_value_using_itself_is_refused() {
    let e = error(&format!("{HEAD}The loop of a Tank is the loop plus 1.\n"));
    assert!(
        e.contains("the loop is a derived value written later"),
        "{e}"
    );
}

#[test]
fn a_name_taken_by_an_attribute_is_refused() {
    let e = error(&format!("{HEAD}The level of a Tank is 3.\n"));
    assert!(e.contains("already has \"level\""), "{e}");
}

#[test]
fn a_derived_value_is_never_set() {
    let e = error(&format!(
        "{HEAD}The room of a Tank is 100 minus the level.\n\nState machine Use for a Tank:\n  - states: Open (initial)\n  - on reset, Open becomes Open, then set the room to 0\n"
    ));
    assert!(
        e.contains("the room is a derived value: it is computed from the others, never set"),
        "{e}"
    );
}

#[test]
fn patches_add_replace_and_remove_derived_values() {
    let base = format!("{HEAD}The room of a Tank is 100 minus the level.\n");
    let added = tuml::apply(
        &base,
        "Patch for Tank, version 1.\n\nAdd:\n  The double room of a Tank is the room times 2.\n",
    )
    .unwrap();
    assert_eq!(added.classes[0].derived.len(), 2);
    let twice = tuml::apply(
        &base,
        "Patch for Tank, version 1.\n\nAdd:\n  The room of a Tank is 3.\n",
    )
    .unwrap_err()
    .to_string();
    assert!(twice.contains("use \"Replace:\""), "{twice}");
    let replaced = tuml::apply(
        &base,
        "Patch for Tank, version 1.\n\nReplace:\n  The room of a Tank is 90 minus the level.\n",
    )
    .unwrap();
    let printed = tuml::print(&replaced).unwrap();
    assert!(
        printed.contains("The room of a Tank is 90 minus the level."),
        "{printed}"
    );
    let removed = tuml::apply(
        &base,
        "Patch for Tank, version 1.\n\nRemove from a Tank:\n  - the room\n",
    )
    .unwrap();
    assert!(removed.classes[0].derived.is_empty());
    let missing = tuml::apply(
        &base,
        "Patch for Tank, version 1.\n\nRemove from a Tank:\n  - the space\n",
    )
    .unwrap_err()
    .to_string();
    assert!(
        missing.contains("its derived values are: the room"),
        "{missing}"
    );
}
