//! Hints from the word table (step 37f): a verb that matches no reading is
//! refused with or without the table; with one, `qed check` adds the
//! declared verb it may mean. The table here is a few hand-written entries
//! in the table's form, never the data.

use std::process::Command;

const MODEL: &str = "Model Homes, version 1.

A House has:
  - storeys: integer from 1 to 3, initially 1

Rule \"spaces are usable\" for a House:
  for each space that is held by the house, the area of the space is at least 4.

A Space has:
  - area: integer from 0 to 200, initially 12

Association Contains:
  - house: House
  - spaces: list of Space
  - the house contains the spaces
";

const TABLE: &str = "# qed lexicon 1
c\tcontain-1\tcontain,hold
f\thold\theld
w\tcontain\tv\t1-v
w\thold\tv\t1-v,2-v
";

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("qed-lexicon-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn check(lexicon: &std::path::Path) -> (bool, String) {
    let file = scratch("model").join("homes.tuml");
    std::fs::write(&file, MODEL).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_qed"))
        .args(["check", file.to_str().unwrap()])
        .env("QED_LEXICON", lexicon)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn a_verb_of_the_same_class_and_sense_is_hinted() {
    let with = scratch("with");
    std::fs::write(with.join("lexicon.tsv"), TABLE).unwrap();
    let (ok, out) = check(&with);
    assert!(!ok, "{out}");
    assert!(out.contains("matches no reading"), "{out}");
    assert!(
        out.contains("hint: \"hold\" may mean \"contain\" (both in VerbNet class contain-1"),
        "{out}"
    );
    // Without a table: the same refusal, no hint.
    let without = scratch("without");
    let (ok, out) = check(&without);
    assert!(!ok && out.contains("matches no reading"), "{out}");
    assert!(!out.contains("hint:"), "{out}");
    for d in [with, without, scratch("model")] {
        std::fs::remove_dir_all(d).unwrap();
    }
}
