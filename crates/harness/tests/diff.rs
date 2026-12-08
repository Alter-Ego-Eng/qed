//! `qed diff`: hazards first, the exact impact on generated code, and the
//! requester's rationale, labelled.

use std::path::Path;
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn diff(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_qed"))
        .current_dir(root())
        .args([
            "diff",
            "model/domain/shop.tuml",
            "model/fixtures/shop-refunds.tuml",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn the_refunds_review_names_hazards_impact_and_rationale() {
    let t = diff(&[
        "--format",
        "term",
        "--color",
        "never",
        "--impact",
        "--because",
        "Refunds.",
    ]);
    assert!(t.starts_with("Why (as requested): Refunds.\n"), "{t}");
    assert!(t.contains("🗄 data 2 · ⚙ behaviour 1"), "{t}");
    assert!(
        t.contains("the event cancel is no longer accepted in Placed"),
        "{t}"
    );
    assert!(t.contains("| local | sql-postgres | 0 | 1 | 0 |"), "{t}");
    assert!(
        !t.contains("| embedded |"),
        "the shop is not an embedded model: {t}"
    );
}

#[test]
fn json_has_changes_hazards_and_impact() {
    let j: serde_json::Value =
        serde_json::from_str(&diff(&["--format", "json", "--profile", "local"])).unwrap();
    assert_eq!(j["changes"].as_array().unwrap().len(), 5);
    assert_eq!(j["hazards"][0]["category"], "data");
    assert_eq!(j["impact"][0]["profile"], "local");
}
