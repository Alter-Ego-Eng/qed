//! `qed lift DIR --model MODEL --profile P` on edited copies of the
//! committed pump firmware: an edit the gate accepts becomes a patch, one
//! it refuses is reported with the gate's diagnostic, and one with no
//! counterpart in the model is refused with its model element.

use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn gate() -> Option<String> {
    let g = format!("{ROOT}/lean/.lake/build/bin/qed-check");
    Path::new(&g).exists().then_some(g)
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &to.join(e.file_name()));
        } else {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

/// A copy of the generated pump firmware with one line of `pump.c`
/// changed by `edit`.
fn edited(name: &str, edit: impl Fn(&str) -> String) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("qed-lift-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy(&Path::new(ROOT).join("generated/embedded/pump"), &dir);
    let c = dir.join("c-embedded/pump.c");
    let text = std::fs::read_to_string(&c).unwrap();
    std::fs::write(&c, edit(&text)).unwrap();
    dir
}

fn lift(dir: &Path, gate: &str) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_qed"))
        .args(["lift", dir.to_str().unwrap()])
        .args(["--model", "model/domain/pump.tuml", "--profile", "embedded"])
        .current_dir(ROOT)
        .env("QED_CHECK", gate)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(dir);
    (
        out.status.success(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

const GUARD: &str = "((int32_t)self->remaining > 100) && ((int32_t)self->delivered <= 4900)";

#[test]
fn edits_lift_to_patches_or_are_refused() {
    let Some(gate) = gate() else {
        eprintln!("skipped: the Lean gate is not built");
        return;
    };
    assert!(
        std::fs::read_to_string(format!("{ROOT}/generated/embedded/pump/c-embedded/pump.c"))
            .unwrap()
            .contains(GUARD)
    );

    let (ok, _, err) = lift(&edited("same", str::to_string), &gate);
    assert!(ok && err.contains("nothing to lift"), "{err}");

    let tighter = |t: &str| t.replacen(GUARD, &GUARD.replace("4900", "4800"), 1);
    let (ok, patch, err) = lift(&edited("guard", tighter), &gate);
    assert!(ok, "{err}");
    assert!(
        patch.starts_with("Patch for Pump, version 1.\n\nReplace:\n"),
        "{patch}"
    );
    assert!(patch.contains("greater than 100 and the delivered is at most 4800"));
    assert!(
        err.contains("rust-no-std/src/lib.rs"),
        "the Rust code follows: {err}"
    );

    let looser = |t: &str| t.replacen(GUARD, &GUARD.replace("4900", "4990"), 1);
    let (ok, out, err) = lift(&edited("unsafe", looser), &gate);
    assert!(!ok);
    assert!(err.contains("the gate rejects"), "{err}");
    assert!(
        out.contains("R.EffectRange") && out.contains("at most 4900"),
        "{out}"
    );

    let call = |t: &str| {
        t.replacen(
            "/* Pump.Therapy[Running->Running on tick] */",
            "/* Pump.Therapy[Running->Running on tick] */\n            log_event(self);",
            1,
        )
    };
    let (ok, _, err) = lift(&edited("call", call), &gate);
    assert!(!ok);
    assert!(err.contains("no counterpart in the model"), "{err}");
    assert!(
        err.contains("in model element Pump.Therapy[Running->Running on tick]"),
        "{err}"
    );
}
