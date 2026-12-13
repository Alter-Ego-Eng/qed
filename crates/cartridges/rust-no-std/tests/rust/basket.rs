//! Behaviour of the generated `no_std` basket (model/fixtures/basket.tuml):
//! sums over its list of items, in a rule and in effects. Hand-written: it
//! checks the generated crate against the model, with the same scenario as
//! the embedded C test.
//! Run by scripts/check-embedded.sh as an integration test of the crate.

use basket_model::{Basket, Refusal};

#[test]
fn sums_follow_the_items() {
    let mut b = Basket::new().unwrap();
    b.weigh().unwrap();
    assert_eq!((b.heavy(), b.load()), (0, 0));
    for w in [30, 40, 10] {
        b.put(w).unwrap();
    }
    assert_eq!(b.put(51), Err(Refusal::OutOfRange));
    b.weigh().unwrap();
    assert_eq!((b.heavy(), b.load()), (1, 190));
    b.empty().unwrap();
    for _ in 0..8 {
        b.put(50).unwrap();
    }
    assert_eq!(b.put(50), Err(Refusal::Refused));
    b.weigh().unwrap();
    assert_eq!((b.heavy(), b.load()), (8, 880));
    assert!(b.rules_hold());
}
