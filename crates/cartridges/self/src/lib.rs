//! The `self` cartridge: generates qed's own IR (Rust types, Lean structures,
//! JSON Schema) from `model/self/qed.tuml`. Its output must reproduce
//! `generated/self/` byte for byte (the bootstrap fixed point).

use qed_cartridge_api::{Cartridge, CartridgeError, Emitter, Input};

pub struct SelfCartridge;

impl Cartridge for SelfCartridge {
    fn id(&self) -> &'static str {
        "self"
    }
    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }
    fn profiles(&self) -> &'static [&'static str] {
        &["self"]
    }
    fn generate(&self, _input: &Input<'_>, _out: &mut Emitter) -> Result<(), CartridgeError> {
        Err(CartridgeError::NotImplemented(
            "self cartridge (build step 4)",
        ))
    }
}
