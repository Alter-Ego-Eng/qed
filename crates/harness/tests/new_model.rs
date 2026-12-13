//! A patch for a model file that does not exist creates the model: the
//! empty model the patch names, described by the `>` lines after the
//! header. A file not named after the model is refused.

use std::process::Command;

const PATCH: &str = "Patch for ProbeKit, version 1.
> Probes and what they measure.

Add:
  A Probe has:
  > One probe.
    - reading: integer from 0 to 99, initially 0
";

const DESCRIBE: &str = "Patch for ProbeKit, version 1.
> Probes, what they measure and where.

Add:
  A Site has:
  > Where a probe is.
    - name: text
";

fn gate() -> Option<String> {
    let g = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../lean/.lake/build/bin/qed-check"
    );
    std::path::Path::new(g).exists().then(|| g.to_string())
}

#[test]
fn a_patch_creates_the_model_it_names() {
    let Some(gate) = gate() else {
        eprintln!("skipped: the Lean gate is not built");
        return;
    };
    let dir = std::env::temp_dir().join(format!("qed-new-model-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.tpatch"), PATCH).unwrap();
    std::fs::write(dir.join("d.tpatch"), DESCRIBE).unwrap();
    let qed = |model: &str, patch: &str| {
        Command::new(env!("CARGO_BIN_EXE_qed"))
            .args(["apply", model, patch])
            .current_dir(&dir)
            .env("QED_CHECK", &gate)
            .output()
            .unwrap()
    };

    let wrong = qed("probes.tuml", "p.tpatch");
    assert!(!wrong.status.success());
    assert!(
        String::from_utf8_lossy(&wrong.stderr).contains("creates probe-kit.tuml"),
        "{}",
        String::from_utf8_lossy(&wrong.stderr)
    );
    assert!(!dir.join("probes.tuml").exists());

    let made = qed("probe-kit.tuml", "p.tpatch");
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let text = std::fs::read_to_string(dir.join("probe-kit.tuml")).unwrap();
    assert!(
        text.starts_with("Model ProbeKit, version 1.\n> Probes and what they measure.\n"),
        "{text}"
    );
    assert!(text.contains("A Probe has:"), "{text}");

    // On an existing model, the description replaces the model's.
    let again = qed("probe-kit.tuml", "d.tpatch");
    assert!(
        again.status.success(),
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
    let text = std::fs::read_to_string(dir.join("probe-kit.tuml")).unwrap();
    assert!(
        text.contains("> Probes, what they measure and where.\n"),
        "{text}"
    );
    assert!(!text.contains("Probes and what they measure.\n"), "{text}");
    assert!(text.contains("A Site has:"), "{text}");
    std::fs::remove_dir_all(&dir).ok();
}
