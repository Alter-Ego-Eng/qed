//! Behaviour of the generated `no_std` counter (model/fixtures/rounds.tuml):
//! its position is computed in rounds, the count less 7 as many times as
//! possible. Hand-written: it checks the generated crate against the model,
//! with the same scenario as the embedded C test.
//! Run by scripts/check-embedded.sh as an integration test of the crate.

use rounds_model::{Counter, Refusal};

#[test]
fn the_position_follows_the_count() {
    let mut c = Counter::new().unwrap();
    assert_eq!((c.count(), c.position()), (0, 0));
    for i in 1..=1000u16 {
        c.tick().unwrap();
        assert_eq!(c.count(), i);
        assert_eq!(u16::from(c.position()), i % 7);
        assert!(c.rules_hold());
    }
    assert_eq!(c.tick(), Err(Refusal::Refused));
    assert_eq!((c.count(), c.position()), (1000, 6));
}
