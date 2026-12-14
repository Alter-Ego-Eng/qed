//! Text tests: `the code starts with a capital letter`, `… starts with a
//! lowercase letter`, `… has only letters and digits`.

use qed_model::expr::text_shape;
use qed_model::ir::{Expr, TextShape};
use qed_model::tuml;

const CATALOGUE: &str = include_str!("../../../model/fixtures/gate/text-tests.tuml");

#[test]
fn text_tests_round_trip() {
    let m = tuml::parse(CATALOGUE).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), CATALOGUE);
    let shapes: Vec<TextShape> = m.classes[0]
        .invariants
        .iter()
        .flat_map(|r| {
            let mut out = Vec::new();
            let mut stack = vec![&r.expr];
            while let Some(e) = stack.pop() {
                if let Expr::TextTest { shape, .. } = e {
                    out.push(shape.clone());
                }
                stack.extend(qed_model::expr::children(e));
            }
            out
        })
        .collect();
    assert_eq!(shapes.len(), 3, "{shapes:?}");
}

#[test]
fn shapes_are_ascii_letters_and_digits() {
    assert!(text_shape(&TextShape::CapitalFirst, "Order"));
    assert!(!text_shape(&TextShape::CapitalFirst, "order"));
    assert!(!text_shape(&TextShape::CapitalFirst, ""));
    assert!(!text_shape(&TextShape::CapitalFirst, "Élan"));
    assert!(text_shape(&TextShape::LowercaseFirst, "itemCount"));
    assert!(text_shape(&TextShape::LettersAndDigits, "A100"));
    assert!(text_shape(&TextShape::LettersAndDigits, ""));
    assert!(!text_shape(&TextShape::LettersAndDigits, "a-100"));
}

#[test]
fn a_shape_is_named_after_starts_with() {
    let text = CATALOGUE.replace("starts with a capital letter", "starts with a small letter");
    let e = tuml::parse(&text).unwrap_err().to_string();
    assert!(e.contains("\"capital\", \"lowercase\" or \"digit\""), "{e}");
}
