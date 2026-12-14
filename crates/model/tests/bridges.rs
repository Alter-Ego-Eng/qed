//! Bridges (step 11b): operations known by their contracts, and calls in
//! effects; syntax, resolution, canonical printing and patches.

use qed_model::tuml;

const PROBE: &str = include_str!("../../../model/domain/probe.tuml");

#[test]
fn operations_and_calls_resolve() {
    let m = tuml::parse(PROBE).unwrap();
    let median = &m.operations[0];
    assert_eq!((median.id.as_str(), median.refuses), ("median", true));
    assert_eq!(median.params[0].name, "values");
    assert_eq!(median.params[0].capacity, Some(5));
    assert_eq!(median.result.name, "result");
    let r = median.result.range.as_ref().unwrap();
    assert_eq!((r.min, r.max), (0, 4095));
    let celsius = &m.operations[1];
    assert!(!celsius.refuses);
    assert_eq!(celsius.params[0].capacity, None);
    let sm = m.classes[0].statemachine.as_ref().unwrap();
    let filter = &sm.transitions[2];
    let call = &filter.calls[0];
    assert_eq!(call.target, "Probe.filtered");
    assert_eq!(call.operation, "median");
    assert!(call.refuse);
    assert_eq!(call.args.len(), 1);
    // The drift (step 27) is the filter's one effect besides the call.
    assert_eq!(filter.effect.len(), 1);
    assert_eq!(filter.effect[0].target, "Probe.drift");
    let convert = &sm.transitions[4];
    assert!(!convert.calls[0].refuse);
    assert!(convert.effect.is_empty());
    assert_eq!(convert.calls.len(), 3);
}

#[test]
fn the_canonical_form_round_trips() {
    let m = tuml::parse(PROBE).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), PROBE);
}

#[test]
fn mistakes_are_explained() {
    let err = |text: &str| tuml::parse(text).unwrap_err().to_string();
    let head = "Model M, version 1.\n\nOperation twice with x (integer from 0 to 9) gives integer from 0 to 9.\n\nA T has:\n  - level: integer from 0 to 9, initially 0\n\nState machine S for a T:\n  - states: On (initial)\n";
    assert_eq!(
        err(&format!(
            "{head}  - on go, On becomes On, then set the level to the result of thrice with (1)\n"
        )),
        "line 10, column 63: there is no operation \"thrice\""
    );
    assert_eq!(
        err(&format!(
            "{head}  - on go, On becomes On, then set the b to the result of twice with (1)\n"
        )),
        "line 10, column 40: T has no attribute \"b\""
    );
    assert_eq!(
        err("Model M, version 1.\n\nOperation f gives integer or refuse.\n"),
        "line 3, column 30: expected \"refuses\", found \"refuse\""
    );
    assert_eq!(
        err("Model M, version 1.\n\nOperation f gives integer.\n\nOperation f gives boolean.\n"),
        "line 5, column 11: operation \"f\" is already declared"
    );
}

#[test]
fn patches_add_replace_and_remove_operations() {
    let added = tuml::apply(
        PROBE,
        "Patch for Probe, version 1.\n\nAdd:\n  Operation offset with raw (integer from 0 to 4095) gives integer from 0 to 10.\n",
    )
    .unwrap();
    assert_eq!(added.operations.len(), 5);
    let replaced = tuml::apply(
        PROBE,
        "Patch for Probe, version 1.\n\nReplace:\n  Operation celsius with raw (integer from 0 to 4095) gives integer from negative 40 to 125 or refuses.\n",
    )
    .unwrap();
    assert!(replaced.operations[1].refuses);
    let removed = tuml::apply(
        &PROBE.replace(
            " and set the temperature to the result of celsius with (the filtered)",
            "",
        ),
        "Patch for Probe, version 1.\n\nRemove operation celsius.\n",
    )
    .unwrap();
    assert_eq!(removed.operations.len(), 3);
    let unknown = tuml::apply(
        PROBE,
        "Patch for Probe, version 1.\n\nRemove operation mean.\n",
    )
    .unwrap_err()
    .to_string();
    assert_eq!(
        unknown,
        "patch line 3, column 18: there is no operation \"mean\" (operations: median, celsius, classify, fault margin)"
    );
    let twice = tuml::apply(
        PROBE,
        "Patch for Probe, version 1.\n\nAdd:\n  Operation median gives integer from 0 to 1.\n",
    )
    .unwrap_err()
    .to_string();
    assert!(
        twice.contains("operation \"median\" already exists"),
        "{twice}"
    );
}
