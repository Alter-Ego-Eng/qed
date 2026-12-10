//! `qed conform DIR --model MODEL` on the committed pump firmware, as
//! generated (it conforms) and with a condition loosened (the shortest
//! test that tells it apart is printed). Needs gcc; skipped without it.

use std::path::Path;
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn conform(dir: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_qed"))
        .arg("conform")
        .arg(dir)
        .args(["--model", &format!("{ROOT}/model/domain/pump.tuml")])
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn generated_c_conforms_and_an_edit_is_caught() {
    if Command::new("gcc").arg("--version").output().is_err() {
        eprintln!("gcc not found: skipped");
        return;
    }
    let generated = Path::new(ROOT).join("generated/embedded/pump");
    let (ok, out) = conform(&generated);
    assert!(ok, "{out}");
    assert!(out.contains("14/14 transitions fired"), "{out}");
    assert!(out.contains("behaves as the model on every step"), "{out}");

    let dir = std::env::temp_dir().join(format!("qed-conform-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["pump.c", "pump.h"] {
        std::fs::copy(generated.join("c-embedded").join(f), dir.join(f)).unwrap();
    }
    let c = std::fs::read_to_string(dir.join("pump.c")).unwrap();
    let edited = c.replacen("alarm_count < 9)", "alarm_count <= 9)", 1);
    assert_ne!(c, edited);
    std::fs::write(dir.join("pump.c"), edited).unwrap();
    let (ok, out) = conform(&dir);
    assert!(!ok, "{out}");
    assert!(out.contains("differs from the model after"), "{out}");
    assert!(
        out.contains("  model: ok 6") && out.contains("  C:     rule_broken"),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
