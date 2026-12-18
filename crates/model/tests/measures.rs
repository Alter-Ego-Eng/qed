//! Measures with units (step 48, part 3, brought forward by step 49):
//! `measure in square metres`, resolved against the unit catalogue
//! `model/units/units.tuml`, printed back as written; integers in the IR
//! with their unit. The gate's unit checks are in the gate fixture
//! `model/fixtures/gate/broken-units`.

use qed_model::ir::{PrimType, TypeRef};
use qed_model::tuml;
use qed_model::units;

const HOUSE: &str = include_str!("../../../model/domain/house.tuml");

#[test]
fn measures_round_trip_with_their_units() {
    let m = tuml::parse(HOUSE).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), HOUSE);
    let area = m
        .classes
        .iter()
        .flat_map(|c| &c.attrs)
        .find(|a| a.id == "Room.area")
        .unwrap();
    assert_eq!(
        area.r#type,
        TypeRef::PrimTypeRef {
            prim: PrimType::Int
        }
    );
    let unit = area.unit.as_ref().unwrap();
    assert_eq!(unit.name, "square metres");
    assert_eq!((unit.length, unit.numerator, unit.denominator), (2, 1, 1));
}

#[test]
fn composed_units_and_event_parameters() {
    let text = "Model Pump, version 1.

A Pump has:
  - rate: measure in millilitres per hour from 0 to 1200, initially 0

State machine Life for a Pump:
  - states: Idle (initial), Running
  - on start with new rate (measure in millilitres per hour from 1 to 1200), Idle becomes Running, then set the rate to the new rate
";
    let m = tuml::parse(text).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), text);
    let rate = m.classes[0].attrs[0].unit.as_ref().unwrap();
    let param = m.classes[0].statemachine.as_ref().unwrap().transitions[0]
        .event
        .params[0]
        .unit
        .as_ref()
        .unwrap();
    assert!(units::same(rate, param));
    assert_eq!((rate.length, rate.time), (3, -1));
}

#[test]
fn unknown_units_are_refused_with_a_correction() {
    let text = HOUSE.replace(
        "measure in millimetres from 300",
        "measure in milimetres from 300",
    );
    let problems = tuml::parse_all(&text).unwrap_err();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].message.contains("unknown unit \"milimetres\""));
    assert!(problems[0].candidates.contains(&"millimetres".to_string()));
    let squared = HOUSE.replace("square metres from 1", "square hours from 1");
    let e = tuml::parse(&squared).unwrap_err().to_string();
    assert!(e.contains("only lengths are squared or cubed"), "{e}");
}

#[test]
fn a_patch_adds_a_measure() {
    let patch = "Patch for House, version 1.

Add:
  A Room has:
    - ceiling: measure in millimetres from 2100 to 6000, initially 2700
      > The height under the ceiling.
";
    let m = tuml::apply(HOUSE, patch).unwrap();
    let ceiling = m
        .classes
        .iter()
        .flat_map(|c| &c.attrs)
        .find(|a| a.id == "Room.ceiling")
        .unwrap();
    assert_eq!(ceiling.unit.as_ref().unwrap().denominator, 1000);
}
