//! Preferences on instances (step 49): `qed check` evaluates the
//! preferences of the catalogue the home uses on its rooms, lists them in
//! the JSON contract, and writes the fix of one that does not hold as a
//! patch of the home, which then applies. Needs the Lean gate; skipped
//! without it.

use serde_json::Value;
use std::path::Path;
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn gate() -> Option<String> {
    let g = format!("{ROOT}/lean/.lake/build/bin/qed-check");
    Path::new(&g).exists().then_some(g)
}

fn qed(dir: &Path, gate: &str, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_qed"))
        .args(args)
        .current_dir(dir)
        .env("QED_CHECK", gate)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

fn evaluation<'v>(v: &'v Value, instance: &str, preference: &str) -> &'v Value {
    v["evaluations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["instance"] == instance && e["preference"] == preference)
        .unwrap()
}

#[test]
fn preferences_are_evaluated_and_their_fixes_apply() {
    let Some(gate) = gate() else {
        eprintln!("skipped: the Lean gate is not built");
        return;
    };
    let dir = std::env::temp_dir().join(format!("qed-preferences-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for m in ["house", "home", "patterns"] {
        std::fs::copy(
            format!("{ROOT}/model/domain/{m}.tuml"),
            dir.join(format!("{m}.tuml")),
        )
        .unwrap();
    }
    let (ok, out) = qed(&dir, &gate, &["check", "home.tuml"]);
    assert!(ok, "{out}");
    assert!(out.contains("preferences: "), "{out}");
    assert!(
        out.contains("Room Den does not meet \"generous bedrooms\" (weight 2)"),
        "{out}"
    );

    let (ok, out) = qed(&dir, &gate, &["check", "home.tuml", "--format", "json"]);
    assert!(ok, "{out}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        evaluation(&v, "Galley", "kitchens on the ground floor")["result"],
        "holds"
    );
    assert_eq!(
        evaluation(&v, "Lounge", "generous bedrooms")["result"],
        "not applicable"
    );
    let den = evaluation(&v, "Den", "generous bedrooms");
    assert_eq!(den["result"], "fails");
    assert_eq!(den["element"], "Room.generousBedrooms");
    let fix = den["fix"].as_str().unwrap();
    assert!(fix.starts_with("Patch for Home, version 1."), "{fix}");

    std::fs::write(dir.join("fix.tpatch"), fix).unwrap();
    let before = std::fs::read_to_string(dir.join("home.tuml")).unwrap();
    let (ok, out) = qed(&dir, &gate, &["apply", "home.tuml", "fix.tpatch"]);
    assert!(ok, "{out}");
    let after = std::fs::read_to_string(dir.join("home.tuml")).unwrap();
    // One value changed, the rest as written.
    let changed: Vec<_> = before
        .lines()
        .zip(after.lines())
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(changed.len(), 1, "{changed:?}");
    let (_, out) = qed(&dir, &gate, &["check", "home.tuml", "--format", "json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        evaluation(&v, "Den", "generous bedrooms")["result"],
        "holds"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
