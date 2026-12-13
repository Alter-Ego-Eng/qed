//! Stage S1 of self-hosting: generating qed's IR from model/self/qed.tuml must
//! reproduce the committed generated/self/ byte for byte.

use qed_cartridge_api::{Cartridge, Emitter, Input};
use qed_cartridge_self::SelfCartridge;

#[test]
fn generated_self_is_a_fixed_point() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
    let text = std::fs::read_to_string(format!("{root}/model/self/qed.tuml")).unwrap();
    let model = qed_model::tuml::parse(&text).unwrap();
    let mut out = Emitter::default();
    SelfCartridge
        .generate(
            &Input {
                used: &[],
                model: &model,
                profile: "self",
                platform: None,
                cartridges: &[],
            },
            &mut out,
        )
        .unwrap();
    assert_eq!(out.files().len(), 2);
    for (path, contents) in out.files() {
        let committed = std::fs::read_to_string(format!("{root}/generated/self/{path}")).unwrap();
        assert!(
            committed == *contents,
            "generated/self/{path} is not a fixed point: run `qed gen self`"
        );
    }
}
