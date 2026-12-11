//! `qed translate` on hand-written C (step 20a) and Python (step 20d): the lift gives the
//! committed model and binding byte for byte, and the translation is
//! accepted (the source, the model and the generated C agree). A wrong lift
//! and an edit of the C after the lift are each caught by `qed conform
//! --binding`. Needs gcc and the Lean gate; skipped without them.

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
    let d = std::env::temp_dir().join(format!("qed-translate-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn hand_written_c_is_translated_and_wrong_lifts_are_caught() {
    if Command::new("gcc").arg("--version").output().is_err() {
        eprintln!("gcc not found: skipped");
        return;
    }
    // The translation runs the gate; CI reruns this test after the Lean build.
    if !Path::new(ROOT)
        .join("lean/.lake/build/bin/qed-check")
        .exists()
    {
        eprintln!("the Lean gate is not built: skipped");
        return;
    }
    let fixture = Path::new(ROOT).join("model/fixtures/translate/charger");
    let out = temp("out");
    let (ok, text) = qed(&[
        "translate",
        "model/fixtures/translate/charger/charger.c",
        "--out",
        &out.to_string_lossy(),
    ]);
    assert!(ok, "{text}");
    assert!(text.contains("the translation is accepted"), "{text}");
    assert!(text.contains("11/11 transitions fired"), "{text}");
    for f in ["charger.tuml", "charger.binding.json"] {
        assert_eq!(
            std::fs::read_to_string(out.join(f)).unwrap(),
            std::fs::read_to_string(fixture.join("expected").join(f)).unwrap(),
            "{f} differs from the committed lift"
        );
    }
    let model = fixture.join("expected/charger.tuml");
    let binding = fixture.join("expected/charger.binding.json");

    // A wrong lift: a bound moved in the model. The source tells it apart.
    let wrong = out.join("wrong.tuml");
    let m = std::fs::read_to_string(&model).unwrap();
    assert!(m.contains("the faults is less than 2"));
    std::fs::write(
        &wrong,
        m.replace("the faults is less than 2", "the faults is less than 1")
            .replace("the faults is at least 2", "the faults is at least 1"),
    )
    .unwrap();
    let (ok, text) = qed(&[
        "conform",
        &fixture.to_string_lossy(),
        "--model",
        &wrong.to_string_lossy(),
        "--binding",
        &binding.to_string_lossy(),
    ]);
    assert!(!ok, "{text}");
    assert!(text.contains("differs from the model after"), "{text}");

    // An edit of the C after the lift: a comparison loosened.
    let edited = temp("edited");
    for f in ["charger.c", "charger.h"] {
        std::fs::copy(fixture.join(f), edited.join(f)).unwrap();
    }
    let c = std::fs::read_to_string(edited.join("charger.c")).unwrap();
    assert!(c.contains("c->level < 100"));
    std::fs::write(
        edited.join("charger.c"),
        c.replace("c->level < 100", "c->level <= 100"),
    )
    .unwrap();
    let (ok, text) = qed(&[
        "conform",
        &edited.to_string_lossy(),
        "--model",
        &model.to_string_lossy(),
        "--binding",
        &binding.to_string_lossy(),
    ]);
    assert!(!ok, "{text}");
    assert!(text.contains("differs from the model after"), "{text}");
    // As lifted, it conforms.
    let (ok, text) = qed(&[
        "conform",
        &fixture.to_string_lossy(),
        "--model",
        &model.to_string_lossy(),
        "--binding",
        &binding.to_string_lossy(),
    ]);
    assert!(ok, "{text}");
    let _ = std::fs::remove_dir_all(&out);
    let _ = std::fs::remove_dir_all(&edited);
}

/// Step 20c: the door's C reuses the field `timer` (a countdown while
/// opening, an error code after a jam). The lift splits it into one
/// attribute per meaning; conformance compares each only in the states its
/// field holds it, and a lift that reads the wrong meaning is caught.
#[test]
fn a_reused_field_is_split_and_a_wrong_split_is_caught() {
    if Command::new("gcc").arg("--version").output().is_err()
        || !Path::new(ROOT)
            .join("lean/.lake/build/bin/qed-check")
            .exists()
    {
        eprintln!("gcc or the Lean gate is missing: skipped");
        return;
    }
    let fixture = Path::new(ROOT).join("model/fixtures/translate/door");
    let out = temp("door");
    let (ok, text) = qed(&[
        "translate",
        "model/fixtures/translate/door/door.c",
        "--out",
        &out.to_string_lossy(),
    ]);
    assert!(ok, "{text}");
    assert!(text.contains("6/6 transitions fired"), "{text}");
    for f in ["door.tuml", "door.binding.json"] {
        assert_eq!(
            std::fs::read_to_string(out.join(f)).unwrap(),
            std::fs::read_to_string(fixture.join("expected").join(f)).unwrap(),
            "{f} differs from the committed lift"
        );
    }
    let report = std::fs::read_to_string(out.join("report.md")).unwrap();
    assert!(
        report.contains("it is split into `openingTimer` (held in Opening, Open) and `faultTimer` (held in Fault)"),
        "{report}"
    );
    // A wrong split: the reset reads the countdown instead of the code.
    let model = std::fs::read_to_string(fixture.join("expected/door.tuml")).unwrap();
    assert!(model.contains("if the fault timer is not equal to 7"));
    let wrong = out.join("wrong.tuml");
    std::fs::write(
        &wrong,
        model.replace(
            "if the fault timer is not equal to 7",
            "if the opening timer is not equal to 7",
        ),
    )
    .unwrap();
    let (ok, text) = qed(&[
        "conform",
        &fixture.to_string_lossy(),
        "--model",
        &wrong.to_string_lossy(),
        "--binding",
        &fixture.join("expected/door.binding.json").to_string_lossy(),
    ]);
    assert!(!ok, "{text}");
    assert!(text.contains("differs from the model after"), "{text}");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn hand_written_python_is_translated_to_rust_and_defects_are_caught() {
    for tool in ["gcc", "python3", "rustc"] {
        if Command::new(tool).arg("--version").output().is_err() {
            eprintln!("{tool} not found: skipped");
            return;
        }
    }
    if !Path::new(ROOT)
        .join("lean/.lake/build/bin/qed-check")
        .exists()
    {
        eprintln!("the Lean gate is not built: skipped");
        return;
    }
    let fixture = Path::new(ROOT).join("model/fixtures/translate/coffee");
    let out = temp("coffee");
    let (ok, text) = qed(&[
        "translate",
        "model/fixtures/translate/coffee/coffee.py",
        "--out",
        &out.to_string_lossy(),
    ]);
    assert!(ok, "{text}");
    assert!(text.contains("the translation is accepted"), "{text}");
    for side in ["source Python", "generated C", "generated Rust"] {
        assert!(
            text.contains(&format!("{side}: 385 tests"))
                && text.contains("13/13 transitions fired: agrees"),
            "{side}: {text}"
        );
    }
    for f in ["coffee_machine.tuml", "coffee_machine.binding.json"] {
        assert_eq!(
            std::fs::read_to_string(out.join(f)).unwrap(),
            std::fs::read_to_string(fixture.join("expected").join(f)).unwrap(),
            "{f} differs from the committed lift"
        );
    }
    let report = std::fs::read_to_string(out.join("report.md")).unwrap();
    for part in [
        "`CoffeeMachine.heat.degrees`: from 1 to 10; evidence: annotated int",
        "is named `new strong` in the model",
        "- the class InvalidCommand: not translated.",
        "- the method _log: not translated.",
        "- The generated `no_std` Rust: 385 tests",
    ] {
        assert!(report.contains(part), "{part}:\n{report}");
    }
    // An edit of the Python after the lift: the tray now takes a ninth cup.
    let edited = temp("coffee-edited");
    let src = std::fs::read_to_string(fixture.join("coffee.py")).unwrap();
    let wrong = src.replace(
        "self.cups < MAX_CUPS_IN_TRAY:",
        "self.cups <= MAX_CUPS_IN_TRAY:",
    );
    assert_ne!(src, wrong);
    std::fs::write(edited.join("coffee.py"), wrong).unwrap();
    let model = out.join("coffee_machine.tuml");
    let binding = out.join("coffee_machine.binding.json");
    let (ok, text) = qed(&[
        "conform",
        &edited.to_string_lossy(),
        "--model",
        &model.to_string_lossy(),
        "--binding",
        &binding.to_string_lossy(),
    ]);
    assert!(!ok, "{text}");
    assert!(
        text.contains("the Python differs from the model after:"),
        "{text}"
    );
    // A counter nothing bounds: Python integers have none, so the gate
    // refuses the range proposed from the values given.
    let counter = temp("counter");
    std::fs::write(
        counter.join("counter.py"),
        "from enum import Enum\n\nclass S(Enum):\n    IDLE = 1\n\nclass Counter:\n    def __init__(self):\n        self.state = S.IDLE\n        self.count = 0\n\n    def tick(self):\n        self.count += 1\n",
    )
    .unwrap();
    let (ok, text) = qed(&[
        "translate",
        &counter.join("counter.py").to_string_lossy(),
        "--out",
        &counter.join("out").to_string_lossy(),
    ]);
    assert!(!ok, "{text}");
    assert!(text.contains("R.EffectRange"), "{text}");
    let report = std::fs::read_to_string(counter.join("out/report.md")).unwrap();
    assert!(report.contains("Python integers have no bound"), "{report}");
    // A parameter bounded on one side only is refused at its method.
    std::fs::write(
        counter.join("counter.py"),
        "from enum import Enum\n\nclass S(Enum):\n    IDLE = 1\n\nclass Counter:\n    def __init__(self):\n        self.state = S.IDLE\n        self.count = 0\n\n    def top_up(self, n: int):\n        if n > 0 and self.count + n <= 100:\n            self.count += n\n",
    )
    .unwrap();
    let (ok, text) = qed(&[
        "translate",
        &counter.join("counter.py").to_string_lossy(),
        "--out",
        &counter.join("out").to_string_lossy(),
    ]);
    assert!(!ok, "{text}");
    assert!(
        text.contains("counter.py:11: the parameter n of top_up is compared only with 0"),
        "{text}"
    );
}
