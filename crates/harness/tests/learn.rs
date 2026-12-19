//! `qed conform --learn` (step 18d): active automata learning of
//! hand-written Rust, with the lifted model as mapper and equivalence
//! oracle. The keypad's counter of wrong codes is learned as three locked
//! states, the learned machine equals the model's, and a mutant that blocks
//! one try late is caught with the shortest word that shows it. Needs rustc.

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
    let d = std::env::temp_dir().join(format!("qed-learn-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn the_keypad_is_learned_and_a_late_block_is_caught() {
    if Command::new("rustc").arg("--version").output().is_err() {
        eprintln!("rustc not found: skipped");
        return;
    }
    let fixture = Path::new(ROOT).join("model/fixtures/translate/keypad");
    let out = temp("keypad-out");
    let (ok, text) = qed(&[
        "translate",
        &fixture.join("keypad.rs").to_string_lossy(),
        "--out",
        &out.to_string_lossy(),
        "--lift-only",
    ]);
    assert!(ok, "{text}");
    let model = out.join("keypad.tuml").to_string_lossy().into_owned();
    let binding = out
        .join("keypad.binding.json")
        .to_string_lossy()
        .into_owned();
    let src = std::fs::read_to_string(fixture.join("keypad.rs")).unwrap();
    let run = |name: &str, source: &str, more: &[&str]| {
        let dir = temp(name);
        std::fs::write(dir.join("keypad.rs"), source).unwrap();
        let machine = dir.join("machine.md").to_string_lossy().into_owned();
        let mut args = vec![
            "conform",
            dir.to_str().unwrap(),
            "--model",
            &model,
            "--binding",
            &binding,
            "--learn",
            "--machine",
            &machine,
        ];
        args.extend_from_slice(more);
        let (ok, text) = qed(&args);
        let drawn = std::fs::read_to_string(&machine).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dir);
        (ok, text, drawn)
    };

    let (ok, text, drawn) = run("keypad", &src, &[]);
    assert!(ok, "{text}");
    assert!(
        text.contains("Keypad: learned 6 states over 12 inputs from the Rust"),
        "{text}"
    );
    assert!(
        text.contains("the learned machine is the model's: the Rust answers every sequence of these inputs as the model does, if it has at most 6 states"),
        "{text}"
    );
    // The counter of wrong codes, unrolled: three locked states.
    for part in [
        "s3: Locked 2",
        "s4: Locked 3",
        "s5: Blocked 1",
        "s5 --> s0: reset(1234) / ok",
    ] {
        assert!(drawn.contains(part), "{part}:\n{drawn}");
    }
    // One more state in the suite's reach.
    let (ok, text, _) = run("keypad-extra", &src, &["--extra", "1"]);
    assert!(ok, "{text}");
    assert!(text.contains("if it has at most 7 states"), "{text}");

    // Blocked one try late.
    let late = src.replace("self.failures + 1 >= TRIES", "self.failures + 1 > TRIES");
    assert_ne!(late, src);
    let (ok, text, _) = run("keypad-late", &late, &[]);
    assert!(!ok, "{text}");
    assert!(
        text.contains(
            "Keypad: the Rust answers differently from the model after:\n  enter(0)\n  enter(0)\n  enter(0)\n  model: ok 3\n  Rust:  ok 0"
        ),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&out);
}
