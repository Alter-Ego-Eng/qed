//! Behaviour of the generated `no_std` sensor sampler
//! (model/domain/sampler.tuml): a window of at most 8 readings.
//! Hand-written: it checks the generated crate against the model, with the
//! same scenarios as the embedded C test.
//! Run by scripts/check-embedded.sh as an integration test of the crate.

use sampler_model::{Level, Refusal, Sampler, SamplerSampling as S};

fn full(values: [i32; 8]) -> Sampler {
    let mut s = Sampler::new().unwrap();
    for v in values {
        s.sample(v).unwrap();
    }
    s
}

#[test]
fn initial_values() {
    let s = Sampler::new().unwrap();
    assert_eq!(s.sampling(), S::Collecting);
    assert!(s.readings().is_empty());
    assert_eq!((s.limit(), s.total(), s.level()), (800, 0, Level::Normal));
    assert!(s.rules_hold());
}

#[test]
fn the_window_fills_up_and_keeps_its_sum() {
    let mut s = Sampler::new().unwrap();
    for (i, v) in [10, 20, 30, 40, 50, 60, 70].into_iter().enumerate() {
        s.sample(v).unwrap();
        assert_eq!(s.readings().len(), i + 1);
        assert_eq!(s.sampling(), S::Collecting);
    }
    s.sample(80).unwrap();
    assert_eq!(s.sampling(), S::Full);
    assert_eq!(s.readings(), &[10, 20, 30, 40, 50, 60, 70, 80]);
    assert_eq!(s.total(), 360);
    // A full window takes no more readings.
    let before = s;
    assert_eq!(s.sample(1), Err(Refusal::NotAllowed));
    assert_eq!(s, before);
}

#[test]
fn readings_out_of_range_are_refused() {
    let mut s = Sampler::new().unwrap();
    let before = s;
    assert_eq!(s.sample(-1), Err(Refusal::OutOfRange));
    assert_eq!(s.sample(1001), Err(Refusal::OutOfRange));
    assert_eq!(s.sample(i32::MAX), Err(Refusal::OutOfRange));
    assert_eq!(s, before);
}

#[test]
fn a_reading_above_the_limit_raises_the_alarm() {
    let mut s = full([100, 200, 900, 300, 0, 0, 0, 1000]);
    s.check().unwrap();
    assert_eq!((s.sampling(), s.level()), (S::Alarmed, Level::Alarm));
    assert!(s.rules_hold());
    s.reset().unwrap();
    assert_eq!((s.sampling(), s.level()), (S::Collecting, Level::Normal));
    assert!(s.readings().is_empty());
    assert_eq!(s.total(), 0);
}

#[test]
fn a_quiet_window_stays_normal() {
    let mut s = full([800; 8]);
    assert_eq!(s.total(), 6400);
    s.check().unwrap();
    assert_eq!((s.sampling(), s.level()), (S::Full, Level::Normal));
    s.reset().unwrap();
    assert_eq!(s.sampling(), S::Collecting);
    assert_eq!(s.check(), Err(Refusal::NotAllowed));
}

#[test]
fn equal_windows_are_equal_whatever_was_cleared() {
    let mut a = full([1000; 8]);
    a.check().unwrap();
    a.reset().unwrap();
    a.sample(5).unwrap();
    let mut b = Sampler::new().unwrap();
    b.sample(5).unwrap();
    assert_eq!(a, b);
}

#[test]
fn the_high_readings_are_those_above_the_floor_oldest_first() {
    let s = full([10, 900, 30, 850, 50, 60, 70, 1000]);
    let high: Vec<i32> = s.high_readings(800).unwrap().collect();
    assert_eq!(high, [900, 850, 1000]);
    assert_eq!(s.high_readings(1000).unwrap().count(), 0);
    assert_eq!(s.high_readings(0).unwrap().count(), 8);
    // The floor is a precondition: outside its range, the query is refused.
    assert!(matches!(s.high_readings(1001), Err(Refusal::OutOfRange)));
    assert!(matches!(s.high_readings(-1), Err(Refusal::OutOfRange)));
}
