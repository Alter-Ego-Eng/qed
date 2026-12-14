//! Every model qed ships lowers and generates for both deployment profiles,
//! and the generated Rust is rustfmt-clean (checked when rustfmt is
//! installed, as in CI). That the shop service compiles, passes clippy and
//! behaves as its model says is checked by CI (`scripts/e2e-local.sh`).

use std::io::Write;
use std::process::{Command, Stdio};

use qed_cartridge_api::{Cartridge, Emitter, Input};
use qed_cartridge_rust_axum::RustAxum;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
const MODELS: &[&str] = &[
    "model/domain/shop.tuml",
    "model/fixtures/described.tuml",
    "model/fixtures/shop-refunds.tuml",
    "model/fixtures/parts.tuml",
    "model/domain/pump.tuml",
    "model/fixtures/bom.tuml",
];

fn generate(model_path: &str, profile: &str) -> Emitter {
    let text = std::fs::read_to_string(format!("{ROOT}/{model_path}")).unwrap();
    let model = qed_model::tuml::parse(&text).unwrap();
    let toml = std::fs::read_to_string(format!("{ROOT}/profiles/{profile}.toml")).unwrap();
    let profile_spec = qed_mda::Profile::parse(&toml).unwrap();
    let platform = qed_mda::lower(&model, &profile_spec).unwrap();
    let mut out = Emitter::default();
    RustAxum
        .generate(
            &Input {
                used: &[],
                model: &model,
                profile,
                platform: Some(&platform),
                cartridges: &["rust-axum".to_string()],
            },
            &mut out,
        )
        .unwrap_or_else(|e| panic!("{model_path} ({profile}): {e}"));
    out
}

fn rustfmt_available() -> bool {
    Command::new("rustfmt")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn rustfmt_clean(code: &str) -> Result<(), String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--check"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(code.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

#[test]
fn every_model_generates_rustfmt_clean_rust() {
    let check = rustfmt_available();
    for model in MODELS {
        for profile in ["local", "cloud"] {
            let out = generate(model, profile);
            assert!(out.files().contains_key("src/model.rs"));
            if !check {
                continue;
            }
            for (path, code) in out.files() {
                if path.ends_with(".rs") {
                    if let Err(diff) = rustfmt_clean(code) {
                        panic!("{model} ({profile}) {path} is not rustfmt-clean:\n{diff}");
                    }
                }
            }
        }
    }
}

#[test]
fn generation_is_deterministic() {
    let a = generate("model/domain/shop.tuml", "local");
    let b = generate("model/domain/shop.tuml", "local");
    assert_eq!(a.files(), b.files());
}

#[test]
fn the_domain_module_follows_the_model() {
    let out = generate("model/domain/shop.tuml", "local");
    let model = &out.files()["src/model.rs"];
    // The rule, the guard and the effect of `pay`, in Rust.
    assert!(model.contains("let holds = self.total >= Decimal::from(0);"));
    assert!(model.contains("OrderLifecycle::Placed if amount == self.total => {"));
    assert!(model.contains("self.paid_amount = amount;"));
    // Orders have a life cycle: no delete route.
    let api = &out.files()["src/api.rs"];
    assert!(api.contains("customer_delete"));
    assert!(!api.contains("order_delete"));
    // Health is the only route outside the authentication layer.
    let open = api.split(".merge(api)").next().unwrap();
    assert!(
        open.trim_end()
            .ends_with(".route(\"/health\", get(health))")
    );
}

#[test]
fn ordered_queries_sort_in_sql_and_texts_by_their_bytes() {
    let out = generate("model/fixtures/bom.tuml", "local");
    let store = &out.files()["src/store.rs"];
    assert!(
        store.contains(r#"WHERE ("stock" >= $1) ORDER BY "stock" DESC, "id""#),
        "{store}"
    );
    assert!(
        store.contains(r#"SELECT DISTINCT "name" COLLATE "C" FROM "part" ORDER BY 1"#),
        "{store}"
    );
    assert!(
        store.contains(r#"IN (SELECT "id" FROM "reached") ORDER BY "stock", "id""#),
        "{store}"
    );
}
