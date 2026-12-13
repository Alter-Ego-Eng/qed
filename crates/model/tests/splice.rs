//! Step 29a: a patched model keeps what people wrote.

use qed_model::tuml;

const MODEL: &str = "Model T, version 1.

A Pump has:
  - level:  integer from 0 to 9,  initially 0

A Valve has:
  - open: boolean, initially false
";

const PATCH: &str = "Patch for T, version 1.

Add:
  A Tank has:
    - volume:   integer from 0 to 5, initially 1

Replace:
  A Valve has:
    - open:  boolean, initially true
";

#[test]
fn untouched_declarations_and_patch_text_are_kept() {
    let patched = tuml::apply(MODEL, PATCH).unwrap();
    let text = tuml::splice(MODEL, Some(PATCH), &patched).unwrap();
    assert_eq!(
        text,
        "Model T, version 1.

A Pump has:
  - level:  integer from 0 to 9,  initially 0

A Valve has:
  - open:  boolean, initially true

A Tank has:
  - volume:   integer from 0 to 5, initially 1
"
    );
    assert_eq!(tuml::parse(&text).unwrap(), patched);
}

#[test]
fn without_the_patch_text_changed_declarations_are_canonical() {
    let patched = tuml::apply(MODEL, PATCH).unwrap();
    let text = tuml::splice(MODEL, None, &patched).unwrap();
    assert!(text.contains("  - level:  integer from 0 to 9,  initially 0\n"));
    assert!(text.contains("  - volume: integer from 0 to 5, initially 1\n"));
    assert!(text.contains("  - open: boolean, initially true\n"));
}

#[test]
fn canonical_models_are_unchanged() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    for rel in ["model/domain/shop.tuml", "model/self/qed.tuml"] {
        let file = std::path::PathBuf::from(format!("{root}/{rel}"));
        let text = std::fs::read_to_string(&file).unwrap();
        let used = tuml::workspace::used_models(&file).unwrap();
        let m = tuml::parse_with(&text, &used).unwrap();
        assert_eq!(tuml::splice_with(&text, None, &m, &used).unwrap(), text);
    }
}

#[test]
fn a_text_qed_cannot_align_is_printed_canonically() {
    // A blank line inside a declaration: the blocks no longer align.
    let odd = MODEL.replace("A Valve has:\n", "A Valve has:\n\n");
    let Ok(m) = tuml::parse(&odd) else { return };
    let text = tuml::splice(&odd, None, &m).unwrap();
    assert_eq!(tuml::parse(&text).unwrap(), m);
}

#[test]
fn rewordings_are_found_by_meaning() {
    let canonical = MODEL.replace(
        "level:  integer from 0 to 9,  initially 0",
        "level: integer from 0 to 9, initially 0",
    );
    assert_eq!(tuml::reworded(&canonical, MODEL), ["A Pump has:"]);
    // A change of meaning is no rewording.
    let changed = canonical.replace("initially false", "initially true");
    assert!(tuml::reworded(&canonical, &changed).is_empty());
    assert!(tuml::reworded(MODEL, MODEL).is_empty());
}

#[test]
fn fmt_keeps_accepted_phrases_and_canonical_fmt_does_not() {
    let written = "Model T, version 1.\n\nA Pump has:\n  - level:   integer from 0 to 9, initially 0\n\nRule \"r\" for a Pump:\n  the level  does not exceed 5 and the level is at most 8 and\n  the level is different from 4.\n";
    let formatted = tuml::format(written).unwrap();
    assert_eq!(
        formatted,
        "Model T, version 1.\n\nA Pump has:\n  - level: integer from 0 to 9, initially 0\n\nRule \"r\" for a Pump:\n  the level does not exceed 5 and the level is at most 8 and the level is different from 4.\n"
    );
    assert_eq!(tuml::format(&formatted).unwrap(), formatted);
    let m = tuml::parse(written).unwrap();
    assert_eq!(tuml::parse(&formatted).unwrap(), m);
    assert_eq!(
        tuml::with_canonical_phrases(&formatted, false),
        tuml::print(&m).unwrap()
    );
}

/// Declarations are paired by what they declare, never by where a canonical
/// print would put them: an enumeration written between classes, a missing
/// blank line and a wide gap all stay as written.
const UNUSUAL: &str = "Model Shop, version 1.\n\nA Customer has:\n  - name: text\nA Size is one of: Small, Large.\n\nAn Item has:\n  - size: Size\n\n\n\nA Box has:\n  - width: integer from 1 to 9\n";

#[test]
fn a_patch_keeps_what_is_written_where_it_is_written() {
    let patch = "Patch for Shop, version 1.\n\nAdd:\n  A Note has:\n    - text: text\n\nReplace:\n  An Item has:\n    - size: Size\n    - count: integer from 1 to 9\n";
    let m = tuml::apply(UNUSUAL, patch).unwrap();
    assert_eq!(
        tuml::splice(UNUSUAL, Some(patch), &m).unwrap(),
        "Model Shop, version 1.\n\nA Customer has:\n  - name: text\nA Size is one of: Small, Large.\n\nAn Item has:\n  - size: Size\n  - count: integer from 1 to 9\n\n\n\nA Box has:\n  - width: integer from 1 to 9\n\nA Note has:\n  - text: text\n"
    );
    let removed = "Patch for Shop, version 1.\n\nRemove Box.\n";
    let m = tuml::apply(UNUSUAL, removed).unwrap();
    assert_eq!(
        tuml::splice(UNUSUAL, Some(removed), &m).unwrap(),
        "Model Shop, version 1.\n\nA Customer has:\n  - name: text\nA Size is one of: Small, Large.\n\nAn Item has:\n  - size: Size\n"
    );
}

#[test]
fn formatting_keeps_the_written_order() {
    let text = tuml::format(UNUSUAL).unwrap();
    assert!(
        text.find("A Customer has").unwrap() < text.find("A Size is one of").unwrap(),
        "{text}"
    );
}
