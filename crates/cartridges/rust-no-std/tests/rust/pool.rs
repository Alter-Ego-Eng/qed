//! Behaviour of the generated `no_std` pool (model/fixtures/pool.tuml):
//! operations of a class, whose bodies read the object's attributes, called
//! by its transitions. Hand-written: it checks the generated crate against
//! the model, with the same scenario as the embedded C test.
//! Run by scripts/check-embedded.sh as an integration test of the crate.

use pool_model::{Pool, Refusal};

#[test]
fn reservations_take_the_share() {
    let mut p = Pool::new().unwrap();
    p.grow(15).unwrap();
    assert_eq!(p.reserve(), Err(Refusal::Refused));
    p.grow(3).unwrap();
    p.reserve().unwrap();
    assert_eq!(p.reserved(), 18);
    assert_eq!(p.reserve(), Err(Refusal::Refused));
    p.grow(100).unwrap();
    p.reserve().unwrap();
    assert_eq!(p.reserved(), 28);
    assert!(p.rules_hold());
}
