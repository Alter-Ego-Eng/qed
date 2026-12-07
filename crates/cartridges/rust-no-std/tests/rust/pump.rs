//! Behaviour of the generated `no_std` infusion pump (model/domain/pump.tuml).
//! Hand-written: it checks the generated crate against the model, with the
//! same scenarios as the embedded C test and the SystemVerilog testbench.
//! Run by scripts/check-embedded.sh as an integration test of the crate.

use pump_model::{Alarm, Pump, PumpTherapy as T, Refusal};

fn running(rate: i32, volume: i32) -> Pump {
    let mut p = Pump::new().unwrap();
    p.program(rate, volume).unwrap();
    p.start().unwrap();
    p
}

#[test]
fn initial_values() {
    let p = Pump::new().unwrap();
    assert_eq!(p.therapy(), T::Idle);
    assert_eq!((p.rate(), p.remaining(), p.delivered()), (0, 0, 0));
    assert_eq!((p.alarm(), p.alarm_count()), (Alarm::None, 0));
    assert!(p.rules_hold());
}

#[test]
fn refusals_leave_the_pump_unchanged() {
    let mut p = Pump::new().unwrap();
    let before = p;
    assert_eq!(p.start(), Err(Refusal::NotAllowed));
    assert_eq!(p.program(0, 100), Err(Refusal::OutOfRange));
    assert_eq!(p.program(1201, 100), Err(Refusal::OutOfRange));
    assert_eq!(p.program(600, 5001), Err(Refusal::OutOfRange));
    assert_eq!(p.program(-5, 100), Err(Refusal::OutOfRange));
    assert_eq!(p.program(i32::MIN, i32::MAX), Err(Refusal::OutOfRange));
    assert_eq!(p, before);
}

#[test]
fn a_whole_infusion() {
    let mut p = Pump::new().unwrap();
    p.program(600, 250).unwrap();
    assert_eq!(p.therapy(), T::Programmed);
    assert_eq!((p.rate(), p.remaining(), p.delivered()), (600, 250, 0));
    p.start().unwrap();
    assert_eq!(p.tick(101), Err(Refusal::OutOfRange));
    p.tick(100).unwrap();
    assert_eq!((p.remaining(), p.delivered()), (150, 100));
    p.adjust(1200).unwrap();
    assert_eq!((p.rate(), p.therapy()), (1200, T::Running));
    p.tick(100).unwrap();
    p.tick(100).unwrap();
    assert_eq!(p.therapy(), T::Done);
    assert_eq!((p.remaining(), p.delivered()), (0, 250));
    assert_eq!(p.tick(10), Err(Refusal::NotAllowed));
    p.finish().unwrap();
    assert_eq!((p.therapy(), p.rate()), (T::Idle, 0));
}

#[test]
fn pause_and_stop() {
    let mut p = running(300, 1000);
    p.pause().unwrap();
    assert_eq!(p.tick(10), Err(Refusal::NotAllowed));
    p.stop().unwrap();
    assert_eq!((p.therapy(), p.rate(), p.remaining()), (T::Idle, 0, 0));
}

#[test]
fn the_tenth_alarm_puts_the_pump_out_of_service() {
    let mut p = running(1200, 5000);
    for _ in 0..9 {
        p.occlusion().unwrap();
        assert_eq!((p.therapy(), p.alarm()), (T::Alarmed, Alarm::Occlusion));
        assert_eq!(p.resume(), Err(Refusal::NotAllowed));
        p.acknowledge().unwrap();
        assert_eq!(p.alarm(), Alarm::None);
        p.resume().unwrap();
        assert_eq!(p.therapy(), T::Running);
    }
    assert_eq!(p.alarm_count(), 9);
    p.air_detected().unwrap();
    assert_eq!(p.therapy(), T::OutOfService);
    assert_eq!((p.alarm(), p.alarm_count()), (Alarm::AirInLine, 9));
    assert_eq!(p.program(1, 1), Err(Refusal::NotAllowed));
}

#[test]
fn every_event_keeps_the_rules() {
    // A long pseudo-random walk: whatever the events and parameters, the
    // ranges and rules hold after each one, refused or not.
    let mut p = Pump::new().unwrap();
    let mut x: u32 = 12_345;
    for _ in 0..100_000 {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let arg = (x >> 8) as i32 % 6000 - 500;
        let before = p;
        let r = match (x >> 24) % 11 {
            0 => p.program(arg, arg.wrapping_mul(3)),
            1 => p.start(),
            2 => p.tick(arg % 150),
            3 => p.adjust(arg),
            4 => p.pause(),
            5 => p.resume(),
            6 => p.occlusion(),
            7 => p.air_detected(),
            8 => p.acknowledge(),
            9 => p.stop(),
            _ => p.finish(),
        };
        assert!(p.rules_hold());
        if r.is_err() {
            assert_eq!(p, before);
        }
        if p.therapy() == T::OutOfService {
            p = Pump::new().unwrap();
        }
    }
}
