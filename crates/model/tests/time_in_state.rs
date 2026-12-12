//! Time in state machines (`after 30 seconds, Raised becomes Quiet`): kept
//! as written in the IR (the transition's `after`, its identifier) and
//! printed back in the largest exact unit; lowered before the gate and the
//! generators read the model into a `time in state` counter and a
//! `time passes with elapsed` event; changed by patches; mistakes explained.

use qed_model::ir::{Expr, Model};
use qed_model::{lowering, time, tuml};

const ALARM: &str = include_str!("../../../model/fixtures/gate/timed-transitions.tuml");

fn transitions(m: &Model) -> Vec<(String, Option<i64>)> {
    m.classes[0]
        .statemachine
        .as_ref()
        .unwrap()
        .transitions
        .iter()
        .map(|t| (t.id.clone(), t.after))
        .collect()
}

#[test]
fn the_canonical_form_round_trips() {
    let m = tuml::parse(ALARM).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), ALARM);
    let timed: Vec<_> = transitions(&m)
        .into_iter()
        .filter(|(_, after)| after.is_some())
        .collect();
    assert_eq!(
        timed,
        [
            (
                "Alarm.Lifecycle[Raised->Quiet after 30 seconds]".to_string(),
                Some(30_000)
            ),
            (
                "Alarm.Lifecycle[Raised->Silenced after 2 minutes]".to_string(),
                Some(120_000)
            ),
            (
                "Alarm.Lifecycle[Silenced->Quiet after 500 milliseconds]".to_string(),
                Some(500)
            ),
        ]
    );
}

const HEAD: &str = "Model Lamp, version 1.\n\nA Lamp has:\n  - level: integer from 0 to 10, initially 0\n\nState machine Light for a Lamp:\n  - states: Off (initial), On\n  - on press, Off becomes On\n";

fn with(line: &str) -> String {
    format!("{HEAD}  - {line}\n")
}

fn printed(line: &str) -> String {
    let m = tuml::parse(&with(line)).unwrap();
    let text = tuml::print(&m).unwrap();
    text.lines().last().unwrap().trim().to_string()
}

#[test]
fn durations_print_in_the_largest_exact_unit() {
    assert_eq!(
        printed("after 90 seconds, On becomes Off"),
        "- after 90 seconds, On becomes Off"
    );
    assert_eq!(
        printed("after 120 seconds, On becomes Off"),
        "- after 2 minutes, On becomes Off"
    );
    assert_eq!(
        printed("after 60 minutes, On becomes Off"),
        "- after 1 hour, On becomes Off"
    );
    assert_eq!(
        printed("after 1500 milliseconds, On becomes Off"),
        "- after 1500 milliseconds, On becomes Off"
    );
}

fn error(text: &str) -> String {
    tuml::parse(text).unwrap_err().to_string()
}

#[test]
fn units_agree_with_their_number() {
    assert!(
        error(&with("after 1 seconds, On becomes Off")).contains("second"),
        "singular for 1"
    );
    assert!(error(&with("after 30 second, On becomes Off")).contains("seconds"));
    assert!(error(&with("after 0 seconds, On becomes Off")).contains("at least 1"));
    let long = error(&with("after 101 hours, On becomes Off"));
    assert!(long.contains("at most 100 hours"), "{long}");
}

#[test]
fn the_event_and_counter_names_are_reserved() {
    let tick = error(&with("on time passes, On becomes Off"));
    assert!(tick.contains("event of timed transitions"), "{tick}");
    let counter = error(&format!(
        "{}  - after 5 seconds, On becomes Off\n",
        HEAD.replace(
            "  - level: integer from 0 to 10, initially 0\n",
            "  - level: integer from 0 to 10, initially 0\n  - time in state: integer from 0 to 10, initially 0\n"
        )
    ));
    assert!(counter.contains("time in state"), "{counter}");
}

#[test]
fn lowering_counts_time_and_takes_the_first_timed_transition() {
    let m = tuml::parse(ALARM).unwrap();
    let x = lowering::lower(&m);
    let c = &x.classes[0];
    let counter = c
        .attrs
        .iter()
        .find(|a| a.name == time::COUNTER)
        .expect("the counter");
    let r = counter.range.as_ref().unwrap();
    assert_eq!((r.min, r.max), (0, 240_000));
    assert_eq!(counter.initial, Some(Expr::IntLit { value: 0 }));
    let sm = c.statemachine.as_ref().unwrap();
    // Every change of state restarts the time in state.
    for t in sm.transitions.iter().filter(|t| t.source != t.target) {
        assert!(
            t.effect
                .iter()
                .any(|a| a.target == counter.id && a.value == Expr::IntLit { value: 0 }),
            "{}",
            t.id
        );
    }
    // Timed transitions keep their identifiers and become `time passes`.
    let timed: Vec<_> = sm
        .transitions
        .iter()
        .filter(|t| t.id.contains(" after "))
        .collect();
    assert_eq!(timed.len(), 3);
    for t in &timed {
        assert_eq!(t.event.name, "timePasses", "{}", t.id);
        assert_eq!(t.after, None, "lowered: {}", t.id);
        assert_eq!(t.after, None, "{}", t.id);
    }
    // The longer delay of Raised excludes the shorter one when it applies.
    let silenced = timed
        .iter()
        .find(|t| t.id.ends_with("after 2 minutes]"))
        .unwrap();
    let guard = serde_json::to_string(&silenced.guard).unwrap();
    assert!(guard.contains("\"Not\""), "{guard}");
    // Each non-final state accepts time passing, also without a delay.
    let stays: Vec<_> = sm
        .transitions
        .iter()
        .filter(|t| t.source == t.target && t.event.name == "timePasses")
        .map(|t| t.source.as_str())
        .collect();
    assert_eq!(
        stays,
        [
            "Alarm.Lifecycle.Quiet",
            "Alarm.Lifecycle.Raised",
            "Alarm.Lifecycle.Silenced"
        ]
    );
}

#[test]
fn a_model_without_timed_transitions_is_unchanged() {
    let m = tuml::parse(include_str!("../../../model/domain/pump.tuml")).unwrap();
    assert_eq!(time::lower(&m), m);
}

#[test]
fn patches_add_and_remove_timed_transitions() {
    let base = with("after 5 seconds, On becomes Off");
    let added = tuml::apply(
        &base,
        "Patch for Lamp, version 1.\n\nAdd:\n  State machine Light for a Lamp:\n    - after 1 minute, Off becomes On\n",
    );
    let added = added.unwrap();
    assert!(transitions(&added)
        .iter()
        .any(|(id, after)| id == "Lamp.Light[Off->On after 1 minute]" && *after == Some(60_000)));
    let removed = tuml::apply(
        &base,
        "Patch for Lamp, version 1.\n\nRemove from state machine Light for a Lamp:\n  - after 5 seconds, On becomes Off\n",
    )
    .unwrap();
    assert_eq!(transitions(&removed).len(), 1);
    let missing = tuml::apply(
        &base,
        "Patch for Lamp, version 1.\n\nRemove from state machine Light for a Lamp:\n  - after 6 seconds, On becomes Off\n",
    )
    .unwrap_err()
    .to_string();
    assert!(missing.contains("after 5 seconds"), "{missing}");
}
