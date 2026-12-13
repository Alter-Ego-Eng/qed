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
    for text in [
        include_str!("../../../model/domain/shop.tuml"),
        include_str!("../../../model/self/qed.tuml"),
    ] {
        let m = tuml::parse(text).unwrap();
        assert_eq!(tuml::splice(text, None, &m).unwrap(), text);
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
