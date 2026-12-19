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

/// The translation runs the gate; CI reruns these tests after the Lean build.
fn gate_missing() -> bool {
    let missing = !Path::new(ROOT)
        .join("lean/.lake/build/bin/qed-check")
        .exists();
    if missing {
        eprintln!("the Lean gate is not built: skipped");
    }
    missing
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

/// Real code holds more than the state machine: what the lift cannot read
/// stays outside the model and is listed, and the rest is still checked
/// against the source.
#[test]
fn what_python_keeps_outside_the_model_is_listed() {
    if gate_missing() {
        return;
    }
    let dir = temp("outside");
    std::fs::write(
        dir.join("light.py"),
        "import dataclasses
import logging
from enum import Enum


class Colour(Enum):
    RED = 1
    GREEN = 2
    AMBER = 3


class Light:
    log = logging.getLogger(__name__)

    def __init__(self, name, period=5, *args):
        self.name = name.upper() if name else 'light'
        self.period = period
        self.colour = Colour.RED

    def next(self):
        if self.colour == Colour.RED:
            self.colour = Colour.GREEN
        elif self.colour == Colour.GREEN:
            self.colour = Colour.AMBER
        else:
            self.colour = Colour.RED

    def reset(self):
        try:
            self.colour = Colour.RED
        except ValueError:
            pass


# A dataclass with a string annotation looks its module up when the
# source is imported: conformance must import it as a registered module.
@dataclasses.dataclass
class Settings:
    period: \"int\" = 5
",
    )
    .unwrap();
    let (ok, text) = qed(&[
        "translate",
        &dir.join("light.py").to_string_lossy(),
        "--out",
        &dir.join("out").to_string_lossy(),
    ]);
    assert!(ok, "{text}");
    assert!(text.contains("the translation is accepted"), "{text}");
    let model = std::fs::read_to_string(dir.join("out/light.tuml")).unwrap();
    assert!(model.contains("A Light has no attributes."), "{model}");
    let report = std::fs::read_to_string(dir.join("out/report.md")).unwrap();
    for what in [
        "the field name (line 16: a call to name.upper: not lifted yet)",
        "the field period (line 17: set from the parameter period of __init__)",
        "the field log (line 13: a class attribute that is not a constant)",
        "the event function reset, not read (light.py:29: `try` in a method",
    ] {
        assert!(report.contains(what), "{what}\n{report}");
    }
}

/// Calls whose value is not used, on something other than self, are
/// assumed not to change the object (conformance checks it, with what the
/// source prints kept apart); words reserved in models are left out of
/// names; states no event read reaches stay outside the model.
#[test]
fn python_calls_reserved_words_and_unreached_states() {
    if gate_missing() {
        return;
    }
    let dir = temp("calls");
    std::fs::write(
        dir.join("pump.py"),
        "import logging
from enum import Enum

log = logging.getLogger(__name__)


class Mode(Enum):
    IDLE = 1
    RUNNING = 2
    SERVICE = 3


class Pump:
    def __init__(self):
        self.mode = Mode.IDLE
        self.start_count = 0

    def start(self):
        log.debug(\"starting from %s\", self.mode.name)
        if self.mode == Mode.IDLE and self.start_count < 9:
            self.mode = Mode.RUNNING
            self.start_count += 1
            print(\"started\", self.start_count)

    def is_stopped(self):
        if self.mode == Mode.RUNNING:
            self.mode = Mode.IDLE

    def service(self):
        self.helper()
        self.mode = Mode.SERVICE

    def helper(self):
        pass
",
    )
    .unwrap();
    let (ok, text) = qed(&[
        "translate",
        &dir.join("pump.py").to_string_lossy(),
        "--out",
        &dir.join("out").to_string_lossy(),
    ]);
    assert!(ok, "{text}");
    assert!(text.contains("the translation is accepted"), "{text}");
    let model = std::fs::read_to_string(dir.join("out/pump.tuml")).unwrap();
    assert!(
        model.contains("- states: Idle (initial), Running\n"),
        "{model}"
    );
    assert!(
        model.contains("on stopped, Running becomes Idle"),
        "{model}"
    );
    let report = std::fs::read_to_string(dir.join("out/report.md")).unwrap();
    for what in [
        "calling log.debug does not change the Pump",
        "calling print does not change the Pump",
        "the event function `is_stopped` is named `stopped` in the model: \"is\" is reserved in models",
        "the state Service (SERVICE): no transition read reaches it (an event set aside may)",
        "the event function service, not read (pump.py:30: a call to self.helper",
    ] {
        assert!(report.contains(what), "{what}\n{report}");
    }
}

/// A C object without a starting function starts zeroed, a source without
/// a header is included by the driver, and an event with a loop is set
/// aside: the rest is translated and checked.
#[test]
fn c_without_a_starting_function_or_a_header_is_translated() {
    if gate_missing() {
        return;
    }
    let dir = temp("zeroed");
    std::fs::write(dir.join("toggle.c"), TOGGLE).unwrap();
    let (ok, text) = qed(&[
        "translate",
        &dir.join("toggle.c").to_string_lossy(),
        "--out",
        &dir.join("out").to_string_lossy(),
    ]);
    assert!(ok, "{text}");
    assert!(text.contains("source C: 303 tests"), "{text}");
    assert!(text.contains("the translation is accepted"), "{text}");
    let report = std::fs::read_to_string(dir.join("out/report.md")).unwrap();
    for what in [
        "`Toggle`: starts in Off; evidence: no function of the C starts the object",
        "the event function toggle_describe, not read (toggle.c:31: `for`",
    ] {
        assert!(report.contains(what), "{what}\n{report}");
    }
}

const TOGGLE: &str = r#"#include <stdbool.h>
#include <stdint.h>

typedef enum { OFF, ON } toggle_state_t;

typedef struct {
    toggle_state_t state;
    uint8_t presses;
    const char *label;
} toggle_t;

static const char *names[] = { "off", "on" };

bool toggle_press(toggle_t *t) {
    switch (t->state) {
    case OFF:
        if (t->presses < 200) {
            t->presses = t->presses + 1;
            t->state = ON;
            return true;
        }
        return false;
    case ON:
        t->state = OFF;
        return true;
    }
    return false;
}

bool toggle_describe(toggle_t *t) {
    for (int i = 0; i < 2; i++) { (void)names[i]; }
    return true;
}
"#;

#[test]
fn hand_written_rust_is_lifted_and_defects_are_caught() {
    for tool in ["gcc", "rustc"] {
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
    let fixture = Path::new(ROOT).join("model/fixtures/translate/kettle");
    let out = temp("kettle");
    let (ok, text) = qed(&[
        "translate",
        "model/fixtures/translate/kettle/kettle.rs",
        "--out",
        &out.to_string_lossy(),
    ]);
    assert!(ok, "{text}");
    assert!(text.contains("the translation is accepted"), "{text}");
    for side in ["source Rust", "generated C", "generated Rust"] {
        assert!(
            text.contains(&format!("{side}: 457 tests"))
                && text.contains("9/9 transitions fired: agrees"),
            "{side}: {text}"
        );
    }
    for f in ["kettle.tuml", "kettle.binding.json"] {
        assert_eq!(
            std::fs::read_to_string(out.join(f)).unwrap(),
            std::fs::read_to_string(fixture.join("expected").join(f)).unwrap(),
            "{f} differs from the committed lift"
        );
    }
    let report = std::fs::read_to_string(out.join("report.md")).unwrap();
    for part in [
        "the range of u8 (unsigned 8 bits in the Rust language model)",
        "- the method is_hot (it takes `&self`: a query; events that call it read its value): not translated.",
        "- the method default of the trait Default: not translated.",
        "- the enumeration Refusal: not translated.",
    ] {
        assert!(report.contains(part), "{part}:\n{report}");
    }
    // An edit of the Rust after the lift, inside a query the events read:
    // a full kettle refuses its last decilitre.
    let edited = temp("kettle-edited");
    let src = std::fs::read_to_string(fixture.join("kettle.rs")).unwrap();
    let wrong = src.replace("total <= CAPACITY", "total < CAPACITY");
    assert_ne!(src, wrong);
    std::fs::write(edited.join("kettle.rs"), wrong).unwrap();
    let (ok, text) = qed(&[
        "conform",
        &edited.to_string_lossy(),
        "--model",
        &out.join("kettle.tuml").to_string_lossy(),
        "--binding",
        &out.join("kettle.binding.json").to_string_lossy(),
    ]);
    assert!(!ok, "{text}");
    assert!(
        text.contains("the Rust differs from the model after:"),
        "{text}"
    );
    // What the reader does not lift is set aside with its line.
    let refused = temp("kettle-refused");
    for (from, to, says) in [
        (
            "self.water += decilitres;",
            "let mut more = decilitres;\n                self.water += more;",
            "a variable that changes (`let mut`)",
        ),
        (
            "self.temperature = hotter;",
            "self.temperature += 1;\n                    self.temperature = hotter;",
            "hotter is read after the field temperature",
        ),
        (
            "if !self.can_pour() {",
            "if !self.can_pour() || self.water.min(3) == 0 {",
            "the method min of the field water: not lifted yet",
        ),
    ] {
        assert!(src.contains(from), "{from}");
        std::fs::write(refused.join("kettle.rs"), src.replace(from, to)).unwrap();
        let _ = qed(&[
            "translate",
            &refused.join("kettle.rs").to_string_lossy(),
            "--out",
            &refused.join("out").to_string_lossy(),
            "--lift-only",
        ]);
        // The method is set aside, with why, and the rest is lifted.
        let report = std::fs::read_to_string(refused.join("out/report.md")).unwrap();
        assert!(report.contains(says), "{says}: {report}");
    }
    for d in [out, edited, refused] {
        let _ = std::fs::remove_dir_all(d);
    }
}
