//! Preferences (step 49): weighted, sourced conditions on a class, written
//! in the controlled language, printed back as written, and changed by
//! patches. The gate's checks are in the gate fixture
//! `model/fixtures/gate/broken-preferences`; their evaluation on instances
//! in `crates/harness/tests/preferences.rs`.

use qed_model::tuml;

const FLATS: &str = "Model Flats, version 1.

A Flat has:
  - rooms: integer from 1 to 9, initially 2
  - floor: measure in square metres from 20 to 300, initially 60

Preference \"roomy flats\" for a Flat:
  the floor is at least 50.
  - weight 2
  - applies if the rooms is at least 2
  - conflicts with \"small flats\"
  - source \"Practice, \\\"a room per person\\\"\"
  - fix: set the floor to 50
> A flat of several rooms has space between them.

Preference \"small flats\" for a Flat:
  the floor is at most 40.
  - weight 1
  - source \"A client\"
";

#[test]
fn preferences_round_trip() {
    let m = tuml::parse(FLATS).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), FLATS);
    let p = &m.preferences[0];
    assert_eq!(p.id, "Flat.roomyFlats");
    assert_eq!(p.weight, 2);
    assert_eq!(p.conflicts, ["small flats"]);
    assert_eq!(p.source, "Practice, \"a room per person\"");
    assert_eq!(p.fix[0].target, "Flat.floor");
    assert!(p.applies.is_some());
}

#[test]
fn a_weight_and_a_source_are_required() {
    let no_weight = FLATS.replace("  - weight 1\n", "");
    let e = tuml::parse(&no_weight).unwrap_err().to_string();
    assert!(e.contains("a preference has a weight"), "{e}");
    let no_source = FLATS.replace("  - source \"A client\"\n", "");
    let e = tuml::parse(&no_source).unwrap_err().to_string();
    assert!(e.contains("a preference has a source"), "{e}");
}

#[test]
fn a_fix_sets_written_values_of_attributes_of_the_class() {
    let unknown = FLATS.replace("set the floor to 50", "set the flor to 50");
    let problems = tuml::parse_all(&unknown).unwrap_err();
    assert!(problems[0].candidates.contains(&"floor".to_string()));
    let computed = FLATS.replace("set the floor to 50", "set the floor to the rooms");
    let e = tuml::parse(&computed).unwrap_err().to_string();
    assert!(e.contains("a fix sets a value written as it is"), "{e}");
}

#[test]
fn patches_add_replace_and_remove_preferences() {
    let add = "Patch for Flats, version 1.

Add:
  Preference \"bright flats\" for a Flat:
    the rooms is at most 4.
    - weight 1
    - source \"Daylight practice\"
";
    let m = tuml::apply(FLATS, add).unwrap();
    assert_eq!(m.preferences.len(), 3);
    let again = tuml::apply(FLATS, &add.replace("bright flats", "small flats"))
        .unwrap_err()
        .to_string();
    assert!(again.contains("already exists"), "{again}");
    let replace = "Patch for Flats, version 1.

Replace:
  Preference \"small flats\" for a Flat:
    the floor is at most 35.
    - weight 4
    - source \"A client\"
";
    let m = tuml::apply(FLATS, replace).unwrap();
    assert_eq!(m.preferences[1].weight, 4);
    let remove = "Patch for Flats, version 1.

Remove from a Flat:
  - Preference \"small flats\"
";
    let m = tuml::apply(FLATS, remove).unwrap();
    assert_eq!(m.preferences.len(), 1);
    let missing = tuml::apply(FLATS, &remove.replace("small flats", "tiny flats"))
        .unwrap_err()
        .to_string();
    assert!(missing.contains("its preferences are"), "{missing}");
}

#[test]
fn a_word_of_the_language_in_a_name_is_explained() {
    let text = "Model T, version 1.\n\nA Room has:\n  - has court: boolean, initially false\n";
    let e = tuml::parse(text).unwrap_err().to_string();
    assert!(
        e.contains("\"has\" is a word of the language")
            && e.contains("\"court\" rather than \"has court\""),
        "{e}"
    );
}
