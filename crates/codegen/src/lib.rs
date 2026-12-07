//! Cartridge registry. Cartridges are linked in explicitly, in a fixed order.

use qed_cartridge_api::Cartridge;

/// All cartridges known to this build of qed, in registry order.
pub fn registry() -> Vec<Box<dyn Cartridge>> {
    vec![Box::new(qed_cartridge_self::SelfCartridge)]
}

/// Find a cartridge by id.
pub fn find(id: &str) -> Option<Box<dyn Cartridge>> {
    registry().into_iter().find(|c| c.id() == id)
}
