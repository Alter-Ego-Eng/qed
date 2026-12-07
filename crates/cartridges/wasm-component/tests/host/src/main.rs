//! Runs the generated pump component (model/domain/pump.tuml) in wasmtime,
//! with no WASI and no imports at all, and checks its behaviour through the
//! generated WIT interface. Usage: qed-wasm-host PUMP_COMPONENT.wasm

use wasmtime::component::{Component, Linker, ResourceAny};
use wasmtime::{Engine, Result, Store};

wasmtime::component::bindgen!({
    path: "../../../../../generated/wasm/pump/wasm-component/wit",
    world: "pump-component",
});

use exports::qed::pump::model::{Alarm, GuestPump, PumpTherapy as T, Refusal};

struct Pump<'a> {
    api: GuestPump<'a>,
    store: Store<()>,
    p: ResourceAny,
}

impl Pump<'_> {
    fn ev(&mut self, name: &str) -> Result<std::result::Result<(), Refusal>> {
        let (a, s, p) = (&self.api, &mut self.store, self.p);
        match name {
            "start" => a.call_start(s, p),
            "pause" => a.call_pause(s, p),
            "resume" => a.call_resume(s, p),
            "stop" => a.call_stop(s, p),
            "finish" => a.call_finish(s, p),
            "occlusion" => a.call_occlusion(s, p),
            "air-detected" => a.call_air_detected(s, p),
            "acknowledge" => a.call_acknowledge(s, p),
            _ => unreachable!("{name}"),
        }
    }
    fn values(&mut self) -> Result<(T, u16, u16, u16, Alarm, u8)> {
        let (a, p) = (&self.api, self.p);
        Ok((
            a.call_therapy(&mut self.store, p)?,
            a.call_rate(&mut self.store, p)?,
            a.call_remaining(&mut self.store, p)?,
            a.call_delivered(&mut self.store, p)?,
            a.call_alarm(&mut self.store, p)?,
            a.call_alarm_count(&mut self.store, p)?,
        ))
    }
}

fn main() -> Result<()> {
    let path = std::env::args().nth(1).expect("usage: qed-wasm-host PUMP_COMPONENT.wasm");
    let engine = Engine::default();
    let component = Component::from_file(&engine, &path)?;
    // An empty linker: the component must import nothing.
    let linker = Linker::new(&engine);
    let mut store = Store::new(&engine, ());
    let world = PumpComponent::instantiate(&mut store, &component, &linker)?;
    let api = world.qed_pump_model().pump();
    let p = api.call_create(&mut store)?.expect("create");
    let mut pump = Pump { api, store, p };
    let ok = Ok(());

    assert_eq!(pump.values()?, (T::Idle, 0, 0, 0, Alarm::None, 0));
    assert_eq!(pump.ev("start")?, Err(Refusal::NotAllowed));
    for (rate, volume) in [(0, 100), (1201, 100), (600, 5001), (-5, 100), (i32::MIN, i32::MAX)] {
        let r = pump.api.call_program(&mut pump.store, p, rate, volume)?;
        assert_eq!(r, Err(Refusal::OutOfRange), "program({rate}, {volume})");
    }
    assert_eq!(pump.values()?, (T::Idle, 0, 0, 0, Alarm::None, 0));

    // A whole infusion.
    assert_eq!(pump.api.call_program(&mut pump.store, p, 600, 250)?, ok);
    assert_eq!(pump.ev("start")?, ok);
    assert_eq!(pump.api.call_tick(&mut pump.store, p, 101)?, Err(Refusal::OutOfRange));
    assert_eq!(pump.api.call_tick(&mut pump.store, p, 100)?, ok);
    assert_eq!(pump.api.call_adjust(&mut pump.store, p, 1200)?, ok);
    assert_eq!(pump.api.call_tick(&mut pump.store, p, 100)?, ok);
    assert_eq!(pump.api.call_tick(&mut pump.store, p, 100)?, ok);
    assert_eq!(pump.values()?, (T::Done, 1200, 0, 250, Alarm::None, 0));
    assert_eq!(pump.api.call_tick(&mut pump.store, p, 10)?, Err(Refusal::NotAllowed));
    assert_eq!(pump.ev("finish")?, ok);
    assert_eq!(pump.values()?.0, T::Idle);

    // Nine alarms are acknowledged; the tenth puts the pump out of service.
    assert_eq!(pump.api.call_program(&mut pump.store, p, 1200, 5000)?, ok);
    assert_eq!(pump.ev("start")?, ok);
    for _ in 0..9 {
        assert_eq!(pump.ev("occlusion")?, ok);
        assert_eq!(pump.ev("resume")?, Err(Refusal::NotAllowed));
        assert_eq!(pump.ev("acknowledge")?, ok);
        assert_eq!(pump.ev("resume")?, ok);
    }
    assert_eq!(pump.ev("air-detected")?, ok);
    assert_eq!(pump.values()?, (T::OutOfService, 1200, 5000, 0, Alarm::AirInLine, 9));
    assert_eq!(pump.api.call_program(&mut pump.store, p, 1, 1)?, Err(Refusal::NotAllowed));
    for e in ["start", "pause", "stop"] {
        assert_eq!(pump.ev(e)?, Err(Refusal::NotAllowed), "{e}");
    }
    pump.p.resource_drop(&mut pump.store)?;
    println!("pump component: all checks pass");
    Ok(())
}
