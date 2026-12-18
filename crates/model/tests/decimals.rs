//! Measures with decimals (step 49): written in their unit with a fixed
//! number of decimals, kept as written in the IR (with the range in counts
//! of the resolution), and lowered to whole numbers for the gate and the
//! generators.

use qed_model::ir::{Datum, Expr};
use qed_model::{lowering, tuml};

const FLAT: &str = "Model Flat, version 1.

A Room has:
  - width: measure in metres with 2 decimals from 0.6 to 30, initially 2.4
  - door: measure in millimetres from 600 to 1200, initially 900

Rule \"wide rooms\" for a Room:
  the width is at least 0.9.

The Room Nook has:
  - width: 2.5
";

#[test]
fn decimals_round_trip_and_keep_values_as_written() {
    let m = tuml::parse(FLAT).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), FLAT);
    let width = &m.classes[0].attrs[0];
    assert_eq!(width.decimals, Some(2));
    let range = width.range.as_ref().unwrap();
    assert_eq!((range.min, range.max), (60, 3000));
    assert!(matches!(&width.initial, Some(Expr::DecimalLit { value }) if value == "2.4"));
    assert!(
        matches!(&m.instances[0].slots[0].value, Datum::DecimalDatum { value } if value == "2.5")
    );
}

#[test]
fn lowering_makes_counts_of_the_resolution() {
    let m = lowering::for_gate(&tuml::parse(FLAT).unwrap());
    let width = &m.classes[0].attrs[0];
    assert_eq!(width.initial, Some(Expr::IntLit { value: 240 }));
    let unit = width.unit.as_ref().unwrap();
    assert_eq!((unit.numerator, unit.denominator), (1, 100));
    assert_eq!(unit.name, "metres with 2 decimals");
    let json = serde_json::to_string(&m.classes[0].invariants[0].expr).unwrap();
    assert!(json.contains("{\"IntLit\":{\"value\":90}}"), "{json}");
    assert_eq!(
        m.instances[0].slots[0].value,
        Datum::IntDatum { value: 250 }
    );
    // The millimetres are untouched.
    assert_eq!(
        m.classes[0].attrs[1].initial,
        Some(Expr::IntLit { value: 900 })
    );
}

#[test]
fn values_finer_than_the_resolution_are_refused_where_written() {
    for (from, to) in [
        ("initially 2.4", "initially 2.405"),
        ("- width: 2.5", "- width: 2.505"),
        ("from 0.6 to", "from 0.605 to"),
    ] {
        let e = tuml::parse(&FLAT.replace(from, to))
            .unwrap_err()
            .to_string();
        assert!(e.contains("2 decimals"), "{to}: {e}");
    }
    let e = tuml::parse(&FLAT.replace("with 2 decimals", "with 12 decimals"))
        .unwrap_err()
        .to_string();
    assert!(e.contains("from 1 to 9"), "{e}");
}
