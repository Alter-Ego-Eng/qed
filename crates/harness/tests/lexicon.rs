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
c\tenclose-1\tenclose,shelter
w\tenclose\tv\t1-v
w\tshelter\tv\t1-v,2-v
";

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("qed-lexicon-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn check(lexicon: &std::path::Path) -> (bool, String) {
    check_text(MODEL, lexicon)
}

fn check_text(model: &str, lexicon: &std::path::Path) -> (bool, String) {
    let file = scratch(&format!("model-{}", model.len())).join("homes.tuml");
    std::fs::write(&file, model).unwrap();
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
fn a_verb_of_the_same_class_is_hinted() {
    // qed's own lexicon, compiled in: `hold` and `contain` are both in its
    // class Store, with no table installed.
    let without = scratch("without");
    let (ok, out) = check(&without);
    assert!(!ok && out.contains("matches no reading"), "{out}");
    assert!(
        out.contains("hint: \"hold\" may mean \"contain\" (both in qed's verb class Store)"),
        "{out}"
    );
    // The word table: verbs of one VerbNet class with a common WordNet
    // sense, in none of qed's classes.
    let with = scratch("with");
    std::fs::write(with.join("lexicon.tsv"), TABLE).unwrap();
    let model = MODEL
        .replace(
            "the house contains the spaces",
            "the house shelters the spaces",
        )
        .replace("is held by", "is enclosed by");
    let (ok, out) = check_text(&model, &with);
    assert!(!ok, "{out}");
    assert!(
        out.contains("hint: \"enclose\" may mean \"shelter\" (both in VerbNet class enclose-1; WordNet gives them a common sense)"),
        "{out}"
    );
    for d in [
        with,
        without,
        scratch(&format!("model-{}", MODEL.len())),
        scratch(&format!("model-{}", model.len())),
    ] {
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn a_refused_phrase_is_fitted_to_a_reading_without_the_table() {
    let none = scratch("none");
    let (ok, out) = check_text(
        &MODEL.replace(
            "space that is held by the house",
            "space contained in the house",
        ),
        &none,
    );
    assert!(!ok, "{out}");
    assert!(
        out.contains(
            "hint: this may mean \"for each space that the house contains, …\" (the reading \"the house contains the spaces\" of Contains)"
        ),
        "{out}"
    );
    std::fs::remove_dir_all(none).unwrap();
    let model = MODEL.replace(
        "space that is held by the house",
        "space contained in the house",
    );
    std::fs::remove_dir_all(scratch(&format!("model-{}", model.len()))).unwrap();
}
