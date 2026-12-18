//! Parameters with decimals and conversions between units (step 49): an
//! event's or operation's parameter written `measure in metres with 2
//! decimals` is lowered like an attribute, and `the width in millimetres`
//! converts a measure exactly, by a whole factor the resolver computes and
//! the unit gate checks (`model/fixtures/gate/broken-convert`).

use qed_model::ir::Expr;
use qed_model::{lowering, tuml};

const ROOMS: &str = "Model Rooms, version 1.

Operation half with length (measure in metres with 2 decimals from 0 to 30) gives measure in metres with 2 decimals from 0 to 30:
  - 0 if the length is less than 0.02
  - the length minus 0.01 otherwise

A Room has:
  - width: measure in metres with 2 decimals from 0.6 to 30, initially 2.4
  - gap: measure in millimetres from 0 to 50000, initially 900
  - share: measure in metres with 2 decimals from 0 to 30, initially 0

Rule \"wide enough\" for a Room:
  the width in millimetres is at least the gap.

State machine Life for a Room:
  - states: Open (initial), Done (final)
  - on resize with new width (measure in metres with 2 decimals from 0.6 to 30), Open becomes Open if the new width is at least 0.75, then set the width to the new width
  - on widen with extra (measure in metres with 1 decimals from 0 to 5), Open becomes Open if the width plus the extra in centimetres is at most 30, then set the width to the width plus the extra in centimetres
  - on split, Open becomes Open, then set the share to the result of half with (1.5)
  - on close, Open becomes Done if the gap is less than the width in millimetres
";

fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap()
}

#[test]
fn parameters_with_decimals_and_conversions_round_trip() {
    let m = tuml::parse(ROOMS).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), ROOMS);
    let sm = m.classes[0].statemachine.as_ref().unwrap();
    let p = &sm.transitions[0].event.params[0];
    assert_eq!(p.decimals, Some(2));
    let r = p.range.as_ref().unwrap();
    assert_eq!((r.min, r.max), (60, 3000));
    let Expr::Binary { lhs, .. } = &m.classes[0].invariants[0].expr else {
        panic!("a comparison")
    };
    let Expr::Convert { unit, factor, .. } = lhs.as_ref() else {
        panic!("a conversion: {lhs:?}")
    };
    // A hundredth of a metre is 10 millimetres.
    assert_eq!((unit.name.as_str(), *factor), ("millimetres", 10));
}

#[test]
fn lowering_scales_parameters_arguments_and_results() {
    let m = lowering::for_gate(&tuml::parse(ROOMS).unwrap());
    let sm = m.classes[0].statemachine.as_ref().unwrap();
    let p = &sm.transitions[0].event.params[0];
    let u = p.unit.as_ref().unwrap();
    assert_eq!((u.numerator, u.denominator), (1, 100));
    // `the new width is at least 0.75`: 75 hundredths.
    assert!(json(&sm.transitions[0].guard).contains("{\"IntLit\":{\"value\":75}}"));
    // `half with (1.5)`: the argument in hundredths.
    assert!(json(&sm.transitions[2].calls).contains("{\"IntLit\":{\"value\":150}}"));
    // The operation's results and conditions, in hundredths.
    let half = json(&m.operations[0]);
    assert!(half.contains("{\"IntLit\":{\"value\":2}}"), "{half}");
    assert!(half.contains("{\"IntLit\":{\"value\":1}}"), "{half}");
    // The generators read a conversion as a multiplication by its factor.
    let lowered = json(&lowering::lower(&tuml::parse(ROOMS).unwrap()));
    assert!(!lowered.contains("Convert"));
}

#[test]
fn inexact_or_meaningless_conversions_are_refused() {
    for (to, why) in [
        (
            "the gap in metres is at least 1",
            "not a whole number of metres",
        ),
        (
            "the width in seconds is at least 1",
            "measure different quantities",
        ),
        ("5 in millimetres is at least the gap", "only a measure"),
        // Not a unit: read as a name.
        (
            "the width in parsecs is at least 1",
            "no attribute \"width in parsecs\"",
        ),
    ] {
        let text = ROOMS.replace(
            "the width in millimetres is at least the gap.",
            &format!("{to}."),
        );
        let e = tuml::parse(&text).unwrap_err().to_string();
        assert!(e.contains(why), "{to}: {e}");
    }
}

#[test]
fn parameter_values_finer_than_their_resolution_are_refused() {
    let text = ROOMS.replace(
        "(measure in metres with 2 decimals from 0.6 to 30), Open",
        "(measure in metres with 2 decimals from 0.605 to 30), Open",
    );
    let e = tuml::parse(&text).unwrap_err().to_string();
    assert!(e.contains("2 decimals"), "{e}");
}
