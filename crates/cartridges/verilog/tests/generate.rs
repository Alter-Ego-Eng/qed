//! The `verilog` cartridge: deterministic output matching the committed
//! files, register widths from ranges, and refusals of what hardware cannot
//! hold. Lint, simulation and synthesis run in `scripts/check-hardware.sh`.

use std::path::Path;

use qed_cartridge_api::{Cartridge, CartridgeError, Emitter, Input};
use qed_cartridge_verilog::Verilog;

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
}

fn generate_text(text: &str) -> Result<Emitter, CartridgeError> {
    let model = qed_model::tuml::parse(text).unwrap();
    let mut out = Emitter::default();
    Verilog.generate(
        &Input {
            model: &model,
            profile: "hardware",
            platform: None,
            cartridges: &["verilog".to_string()],
        },
        &mut out,
    )?;
    Ok(out)
}

fn generate(path: &str) -> Emitter {
    generate_text(&std::fs::read_to_string(root().join(path)).unwrap()).unwrap()
}

#[test]
fn output_is_deterministic_and_committed() {
    let a = generate("model/domain/pump.tuml");
    let b = generate("model/domain/pump.tuml");
    assert_eq!(a.files(), b.files());
    assert_eq!(
        a.files().keys().collect::<Vec<_>>(),
        ["pump.sv", "pump_pkg.sv"]
    );
    for (name, text) in a.files() {
        let committed =
            std::fs::read_to_string(root().join("generated/hardware/pump/verilog").join(name))
                .unwrap();
        assert_eq!(
            &committed, text,
            "generated/hardware/pump/verilog/{name} is stale: run `qed gen hardware --model model/domain/pump.tuml`"
        );
    }
}

#[test]
fn register_widths_come_from_the_ranges() {
    let out = generate_text(
        "Model Probe, version 1.\n\nA Probe has:\n  - bit: integer from 0 to 1, initially 0\n  - small: integer from 0 to 255, initially 0\n  - medium: integer from 0 to 256, initially 0\n  - temperature: integer from negative 40 to 125, initially 20\n  - wide: integer from negative 1 to 0, initially 0\n  - ok: boolean, initially true\n",
    )
    .unwrap();
    let m = &out.files()["probe.sv"];
    for port in [
        "output logic [0:0] bit_,",
        "output logic [7:0] small,",
        "output logic [8:0] medium,",
        "output logic signed [7:0] temperature,",
        "output logic signed [1:0] wide,",
        "output logic ok,",
    ] {
        assert!(m.contains(port), "missing `{port}` in:\n{m}");
    }
    assert!(m.contains("temperature <= 8'sd20;"), "{m}");
    // A bound that the register width already guarantees is not checked.
    assert!(!m.contains("$signed(32'(small_d)) <="), "{m}");
    assert!(m.contains("(32'(temperature_d) >= -32'sd40)"), "{m}");
}

#[test]
fn unsafe_models_are_refused_with_the_element() {
    let refused = |text: &str| match generate_text(text) {
        Err(CartridgeError::Unsupported { element, reason }) => (element, reason),
        other => panic!("expected a refusal, got {other:?}"),
    };
    let head = "Model M, version 1.\n\nA Box has:\n";
    let (e, r) = refused(&format!("{head}  - count: integer, initially 0\n"));
    assert_eq!(e, "Box.count");
    assert!(r.contains("SystemVerilog types have a fixed width"), "{r}");
    let (e, r) = refused(&format!("{head}  - label: text, initially \"x\"\n"));
    assert_eq!(e, "Box.label");
    assert!(r.contains("SystemVerilog targets do not store"), "{r}");
}
