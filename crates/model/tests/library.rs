//! Library operations (step 11c): operations with a body of cases, proved
//! against their contracts; syntax, resolution, printing and context.

use qed_model::ir::{BinaryOp, Expr};
use qed_model::tuml::{self, Detail};

const PROBE: &str = include_str!("../../../model/domain/probe.tuml");

#[test]
fn cases_resolve_in_order() {
    let m = tuml::parse(PROBE).unwrap();
    let margin = m.operations.iter().find(|o| o.id == "faultMargin").unwrap();
    assert_eq!(margin.cases.len(), 3);
    assert!(matches!(
        &margin.cases[0].condition,
        Some(Expr::Binary {
            op: BinaryOp::Or,
            ..
        })
    ));
    assert!(matches!(
        &margin.cases[1].result,
        Some(Expr::Binary {
            op: BinaryOp::Sub,
            ..
        })
    ));
    assert!(margin.cases[2].condition.is_none());
    let median = m.operations.iter().find(|o| o.id == "median").unwrap();
    assert!(median.cases.is_empty());
}

#[test]
fn context_shows_contracts_below_the_full_level() {
    let m = tuml::parse(PROBE).unwrap();
    let summary = tuml::print_with(&m, Detail::Summary).unwrap();
    assert!(summary.contains(
        "Operation fault margin with raw (integer from 0 to 4095) gives integer from 0 to 2000.\n"
    ));
    assert!(!summary.contains("4000 minus the raw otherwise"));
    // The contract alone is still a valid model.
    assert!(tuml::parse(&summary).is_ok());
    let full = tuml::print_with(&m, Detail::Full).unwrap();
    assert_eq!(full, PROBE);
}

#[test]
fn mistakes_are_explained() {
    let err = |text: &str| tuml::parse(text).unwrap_err().to_string();
    let head = "Model M, version 1.\n\nOperation f with x (integer from 0 to 9) gives integer from 0 to 9:\n";
    assert_eq!(
        err(&format!("{head}  - 3 when the x is less than 3\n")),
        "line 4, column 7: expected \"if\" or \"otherwise\", found \"when\""
    );
    assert_eq!(
        err(&format!("{head}  - the y otherwise\n")),
        "line 4, column 9: the operation has no parameter \"y\": its body sees only its parameters"
    );
    assert_eq!(
        err("Model M, version 1.\n\nOperation f gives integer from 0 to 9:\n"),
        "line 4, column 1: expected \"-\", found the end of the file"
    );
}

#[test]
fn patches_replace_a_body() {
    let patched = tuml::apply(
        PROBE,
        "Patch for Probe, version 1.\n\nReplace:\n  Operation classify with raw (integer from 0 to 4095) gives Status:\n    - Faulty if the raw is greater than 4000\n    - Stable otherwise\n",
    )
    .unwrap();
    let classify = patched
        .operations
        .iter()
        .find(|o| o.id == "classify")
        .unwrap();
    assert_eq!(classify.cases.len(), 2);
    assert!(classify.description.is_none());
}
