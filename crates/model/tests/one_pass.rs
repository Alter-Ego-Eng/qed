//! One pass (step 13): every problem of a model or patch at once, follow-on
//! problems folded under their root cause, and deterministic fixes.

use qed_model::tuml::{self, fix};

const PUMP: &str = include_str!("../../../model/domain/pump.tuml");

/// The pump model with misspellings: a type, an attribute in a rule, a
/// state, a parameter and an enumeration value.
fn misspelled() -> String {
    PUMP.replace(
        "  - alarm: Alarm, initially None",
        "  - alarm: Alarmz, initially None",
    )
    .replace(
        "Idle becomes Programmed, then set the rate to the new rate",
        "Idle becomes Programed, then set the rate to the new rat",
    )
    .replace(
        "the delivered plus the remaining is at most 5000",
        "the delivred plus the remaining is at most 5000",
    )
    .replace(
        "then set the alarm to Occlusion and set",
        "then set the alarm to Oclusion and set",
    )
}

#[test]
fn every_misspelling_is_reported_at_once_in_source_order() {
    let problems = tuml::parse_all(&misspelled()).unwrap_err();
    let unknown: Vec<&str> = problems
        .iter()
        .map(|e| e.unknown.as_deref().unwrap())
        .collect();
    assert_eq!(
        unknown,
        ["Alarmz", "delivred", "Programed", "new rat", "Oclusion"]
    );
    assert!(problems.windows(2).all(|w| w[0].pos < w[1].pos));
    // The first problem is also what `parse` reports.
    assert_eq!(tuml::parse(&misspelled()).unwrap_err(), problems[0]);
}

#[test]
fn uses_of_a_skipped_attribute_are_not_reported_again() {
    // "alarm" is skipped (its type is misspelled): the effects that set it
    // are follow-on problems, not reported.
    let problems = tuml::parse_all(&misspelled()).unwrap_err();
    assert!(!problems.iter().any(|e| e.message.contains("\"alarm\"")));
}

#[test]
fn names_carry_the_candidates_of_the_right_kind() {
    let problems = tuml::parse_all(&misspelled()).unwrap_err();
    let state = problems
        .iter()
        .find(|e| e.unknown.as_deref() == Some("Programed"))
        .unwrap();
    assert!(state.candidates.contains(&"Programmed".to_string()));
    assert!(!state.candidates.contains(&"rate".to_string()));
    let value = problems
        .iter()
        .find(|e| e.unknown.as_deref() == Some("Oclusion"))
        .unwrap();
    assert!(value.candidates.contains(&"Occlusion".to_string()));
}

#[test]
fn qed_fix_restores_the_model() {
    let (fixed, applied) = fix::auto_model(&misspelled());
    assert_eq!(applied.len(), 5);
    assert_eq!(fixed, PUMP);
}

#[test]
fn a_patch_reports_every_operation_that_does_not_apply() {
    let patch = "Patch for Pump, version 1.\n\nRemove from type Pump: the volume.\n\nRemove from type Pump: the speed.\n";
    let problems = tuml::apply_all(PUMP, patch).unwrap_err();
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems.iter().all(|e| e.pos.patch));
}

#[test]
fn a_patch_reports_every_syntax_error() {
    let patch = "Patch for Pump, version 1.\n\nAdd:\n  A Pump has:\n    - volume integer\n\nRemove Pump\n\nRemove operation nothing.\n";
    let problems = tuml::patch_problems(patch);
    assert_eq!(problems.len(), 2, "{problems:?}");
}

#[test]
fn misspelled_names_in_a_patch_are_corrected() {
    let patch = "Patch for Pump, version 1.\n\nAdd:\n  State machine Therapy for a Pump:\n    - on halt, Runing becomes Paused, then set the rat to 0\n";
    let (fixed, applied) = fix::auto_patch(PUMP, patch);
    assert_eq!(applied.len(), 2, "{applied:?}");
    assert!(fixed.contains("Running becomes Paused, then set the rate to 0"));
    assert!(tuml::apply_all(PUMP, &fixed).is_ok());
}

#[test]
fn ambiguous_names_are_only_suggested() {
    let text = PUMP.replace(
        "on stop, Paused becomes Idle",
        "on stop, Paused becomes Idel",
    );
    // "Idel" is one edit from "Idle"? No: two (a swap); nothing else is as
    // close, so it is still the only plausible fix.
    let (fixed, applied) = fix::auto_model(&text);
    assert_eq!(applied.len(), 1);
    assert_eq!(fixed, PUMP);
    let e = tuml::parse_all(&PUMP.replace("the rate to 0 and", "the rat to 0 and"))
        .unwrap_err()
        .remove(0);
    // "rat" is one edit from "rate" only.
    assert_eq!(
        fix::fixes(&e)[0].applicability,
        fix::Applicability::MachineApplicable
    );
}

#[test]
fn dropped_keywords_and_lowercased_names_are_repaired_where_they_belong() {
    // A comma after a transition's condition can only begin `, then`; after
    // an attribute's type, only `, initially`.
    for (from, to) in [
        (
            ", then set the rate to the new rate",
            ", set the rate to the new rate",
        ),
        ("from 0 to 1200, initially 0", "from 0 to 1200, 0"),
        // Two letters swapped, so it starts in lowercase: a syntax error.
        ("Idle becomes Programmed", "dIle becomes Programmed"),
    ] {
        let text = PUMP.replacen(from, to, 1);
        assert_ne!(text, PUMP, "{from}");
        let (fixed, applied) = fix::auto_model(&text);
        assert_eq!(applied.len(), 1, "{to}");
        assert_eq!(fixed, PUMP, "{to}");
    }
}

#[test]
fn a_misspelled_parameter_is_corrected_where_it_is_declared() {
    // The use is spelled as everywhere else: the declaration is the typo.
    let faulty = PUMP.replace("on adjust with new rate (", "on adjust with new rats (");
    let (fixed, _) = fix::auto_model(&faulty);
    assert_eq!(fixed, PUMP);
}

#[test]
fn a_misspelled_state_in_a_requirement_is_corrected() {
    let faulty = PUMP.replace(
        "  - on acknowledge, Alarmed becomes Paused\n  - state Alarmed",
        "  - on acknowledge, Alarmed becomes Pausd\n  - state Alarmed",
    );
    assert_ne!(faulty, PUMP);
    let (fixed, _) = fix::auto_model(&faulty);
    assert_eq!(fixed, PUMP);
}

#[test]
fn a_skipped_attribute_is_still_a_candidate_and_read_through_objects_quietly() {
    // "use" is skipped (its type is misspelled). A misspelling of it is
    // corrected to it, not to another attribute, and reading it through
    // another object (`the use of the room`) is a follow-on problem.
    let house = include_str!("../../../model/domain/house.tuml")
        .replace("  - use: Use\n", "  - use: Usl\n")
        .replace(
            "the use is not equal to Court",
            "the nse is not equal to Court",
        );
    let problems = tuml::parse_all(&house).unwrap_err();
    let unknown: Vec<&str> = problems
        .iter()
        .filter_map(|e| e.unknown.as_deref())
        .collect();
    assert_eq!(unknown, ["Usl", "nse"]);
    let nse = problems
        .iter()
        .find(|e| e.unknown.as_deref() == Some("nse"))
        .unwrap();
    assert_eq!(fix::fixes(nse)[0].text, "use");
}
