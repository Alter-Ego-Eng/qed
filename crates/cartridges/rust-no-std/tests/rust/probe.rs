//! Behaviour of the generated `no_std` temperature probe
//! (model/domain/probe.tuml): two operations are bridges, implemented here
//! by a test library, as an integrator binds them to real libraries; two are
//! library operations, generated from the model.
//! Hand-written: it checks the generated crate against the model, with the
//! same scenarios as the embedded C test.
//! Run by scripts/check-embedded.sh as an integration test of the crate.

use probe_model::{Library, Probe, ProbeReading as R, Refusal, Status};

/// A library meeting the contracts: a median of three or more values, and a
/// linear calibration from 0..=4095 to -40..=125.
struct Board;

impl Library for Board {
    fn median(&self, values: impl Iterator<Item = i32>) -> Option<i32> {
        let mut buf = [0i32; 5];
        let mut n = 0;
        for v in values {
            buf[n] = v;
            n += 1;
        }
        if n < 3 {
            return None;
        }
        let sorted = &mut buf[..n];
        sorted.sort_unstable();
        Some(sorted[n / 2])
    }

    fn celsius(&self, raw: i32) -> i32 {
        -40 + raw * 165 / 4095
    }
}

/// A library breaking its contract: a calibration outside -40..=125.
struct Broken;

impl Library for Broken {
    fn median(&self, _: impl Iterator<Item = i32>) -> Option<i32> {
        Some(5000)
    }

    fn celsius(&self, _: i32) -> i32 {
        500
    }
}

fn ready(values: [i32; 5]) -> Probe {
    let mut p = Probe::new().unwrap();
    for v in values {
        p.sample(v).unwrap();
    }
    p
}

#[test]
fn initial_values() {
    let p = Probe::new().unwrap();
    assert_eq!(p.reading(), R::Sampling);
    assert_eq!(p.samples(), []);
    assert_eq!((p.filtered(), p.temperature(), p.status()), (0, 0, Status::Measuring));
    assert_eq!(p.margin(), 0);
}

#[test]
fn samples_are_filtered_then_converted() {
    let mut p = ready([100, 4000, 2047, 300, 2100]);
    assert_eq!(p.reading(), R::Filtering);
    assert_eq!(p.samples(), &[100, 4000, 2047, 300, 2100]);
    p.filter(&Board).unwrap();
    assert_eq!(p.reading(), R::Converting);
    assert_eq!(p.filtered(), 2047);
    // The last sample minus the first.
    assert_eq!(p.drift(), 2000);
    assert_eq!(p.samples(), []);
    p.convert(&Board).unwrap();
    assert_eq!(p.reading(), R::Sampling);
    assert_eq!((p.temperature(), p.status()), (42, Status::Stable));
    assert_eq!(p.margin(), 1997);
}

#[test]
fn library_operations_detect_a_faulty_sensor() {
    let mut p = ready([3000, 3990, 3990, 3990, 4095]);
    p.filter(&Board).unwrap();
    p.convert(&Board).unwrap();
    assert_eq!((p.status(), p.margin()), (Status::Stable, 10));
    let mut p = ready([0, 4, 9, 2000, 7]);
    p.filter(&Board).unwrap();
    assert_eq!(p.filtered(), 7);
    assert_eq!(p.drift(), 7);
    p.convert(&Board).unwrap();
    assert_eq!((p.status(), p.margin(), p.temperature()), (Status::Faulty, 0, -40));
}

#[test]
fn a_refusing_operation_refuses_the_event() {
    struct Picky;
    impl Library for Picky {
        fn median(&self, _: impl Iterator<Item = i32>) -> Option<i32> {
            None
        }
        fn celsius(&self, raw: i32) -> i32 {
            Board.celsius(raw)
        }
    }
    let mut p = ready([1, 2, 3, 4, 5]);
    let before = p;
    assert_eq!(p.filter(&Picky), Err(Refusal::Refused));
    assert_eq!(p, before);
}

#[test]
fn a_result_outside_its_contract_breaks_a_rule() {
    let mut p = ready([1, 2, 3, 4, 5]);
    let before = p;
    assert_eq!(p.filter(&Broken), Err(Refusal::RuleBroken));
    assert_eq!(p, before);
    p.filter(&Board).unwrap();
    let before = p;
    assert_eq!(p.convert(&Broken), Err(Refusal::RuleBroken));
    assert_eq!(p, before);
}

#[test]
fn events_out_of_order_are_not_allowed() {
    let mut p = Probe::new().unwrap();
    assert_eq!(p.filter(&Board), Err(Refusal::NotAllowed));
    assert_eq!(p.convert(&Board), Err(Refusal::NotAllowed));
    assert_eq!(p.sample(4096), Err(Refusal::OutOfRange));
    let mut p = ready([1, 2, 3, 4, 5]);
    assert_eq!(p.sample(1), Err(Refusal::NotAllowed));
    p.fail().unwrap();
    assert_eq!((p.reading(), p.status()), (R::Sampling, Status::Faulty));
    assert_eq!(p.samples(), []);
}
