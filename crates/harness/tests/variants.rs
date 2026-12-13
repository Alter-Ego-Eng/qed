//! Step 29c: accepted phrases read as their canonical phrase, are kept as
//! written, and give a hint where the canonical phrase is shorter.

use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn qed(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_qed"))
        .args(args)
        .current_dir(ROOT)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr),
    )
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("qed-variants-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The Lean gate, when it is built and knows the rule `L.Accepted` (CI runs
/// these tests again after building it).
fn gate() -> Option<PathBuf> {
    let p = Path::new(ROOT).join("lean/.lake/build/bin/qed-check");
    let knows = std::fs::read(&p).is_ok_and(|b| b.windows(9).any(|w| w == b"LAccepted"));
    if knows {
        Some(p)
    } else {
        eprintln!("the Lean gate is not built, or built before L.Accepted: skipped");
        None
    }
}

const MODEL: &str = "Model T, version 1.

A Pump has:
  - level: integer from 0 to 9, initially 0

Rule \"r\" for a Pump:
  the level does not exceed 5 and the level is below 9.
";

#[test]
fn accepted_phrases_are_kept_and_hinted() {
    if gate().is_none() {
        return;
    }
    let dir = temp("check");
    let file = dir.join("t.tuml");
    std::fs::write(&file, MODEL).unwrap();
    let (ok, text) = qed(&["check", &file.to_string_lossy()]);
    assert!(ok, "{text}");
    // `is at most` is shorter than `does not exceed`; `is less than` is not
    // shorter than `is below`, so that one gives no hint.
    assert!(
        text.contains(":7:13: hint: \"does not exceed\" can be written \"is at most\""),
        "{text}"
    );
    assert_eq!(text.matches("hint:").count(), 1, "{text}");
    let patch = dir.join("p.tpatch");
    std::fs::write(
        &patch,
        "Patch for T, version 1.\n\nAdd:\n  Rule \"s\" for a Pump:\n    the level is different from 7.\n",
    )
    .unwrap();
    let (ok, text) = qed(&["apply", &file.to_string_lossy(), &patch.to_string_lossy()]);
    assert!(ok, "{text}");
    let after = std::fs::read_to_string(&file).unwrap();
    assert!(after.starts_with(MODEL), "{after}");
    assert!(
        after.ends_with("  the level is different from 7.\n"),
        "{after}"
    );
}

#[test]
fn an_accepted_phrase_must_reach_the_language_in_one_step() {
    let Some(check) = gate() else { return };
    let (ok, json) = qed(&["language"]);
    assert!(ok, "{json}");
    let mut l: serde_json::Value = serde_json::from_str(&json).unwrap();
    let t = l["tolerances"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|t| t["written"] == "equals")
        .unwrap();
    // `must be` is itself tolerated: reading `equals` as it would chain.
    t["canonical"] = "must be".into();
    let dir = temp("language");
    let file = dir.join("language.json");
    std::fs::write(&file, serde_json::to_string(&l).unwrap()).unwrap();
    let out = Command::new(check)
        .args(["--language", &file.to_string_lossy()])
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{text}");
    assert!(
        text.contains("LAccepted") || text.contains("L.Accepted"),
        "{text}"
    );
}
