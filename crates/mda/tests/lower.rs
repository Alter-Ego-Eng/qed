//! MDA lowering: golden platform models, the rules of each pass, and the
//! errors for what the platform cannot store.

use std::path::Path;

use qed_mda::{Profile, lower};
use qed_model::canonical;
use qed_model::ir::Model;
use qed_model::psm::{OperationKind, Platform};
use qed_model::tuml;

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap()
}

fn profile(name: &str) -> Profile {
    Profile::parse(&read(&format!("profiles/{name}.toml"))).unwrap()
}

fn model(text: &str) -> Model {
    tuml::parse(text).unwrap_or_else(|e| panic!("{e}"))
}

fn lowered(text: &str) -> Platform {
    lower(&model(text), &profile("local")).unwrap_or_else(|e| panic!("{e}"))
}

fn error(text: &str) -> String {
    lower(&model(text), &profile("local"))
        .unwrap_err()
        .to_string()
}

#[test]
fn the_shop_lowers_to_the_committed_platform_models() {
    let shop = model(&read("model/domain/shop.tuml"));
    for name in ["local", "cloud"] {
        let p = lower(&shop, &profile(name)).unwrap();
        assert_eq!(
            canonical::to_string(&p).unwrap(),
            read(&format!("model/fixtures/shop.{name}.psm.json")),
            "model/fixtures/shop.{name}.psm.json is stale: run `qed lower model/domain/shop.tuml --profile {name}`"
        );
    }
}

#[test]
fn the_committed_platform_models_decode_and_reencode_identically() {
    for name in ["local", "cloud"] {
        let path = format!("model/fixtures/shop.{name}.psm.json");
        let text = read(&path);
        let p: Platform = canonical::from_str(&text).unwrap();
        assert_eq!(canonical::to_string(&p).unwrap(), text, "{path}");
    }
}

#[test]
fn every_operation_but_the_health_check_is_authenticated() {
    for name in ["local", "cloud"] {
        let p = lower(&model(&read("model/domain/shop.tuml")), &profile(name)).unwrap();
        for op in &p.api.operations {
            assert_eq!(
                op.authenticated,
                op.kind != OperationKind::Health,
                "{}",
                op.id
            );
            assert!(op.span.ends_with(&op.path), "{}", op.id);
        }
    }
}

#[test]
fn objects_with_a_life_cycle_are_not_deleted_but_get_event_operations() {
    let p = lowered(&read("model/domain/shop.tuml"));
    let ids: Vec<&str> = p.api.operations.iter().map(|o| o.id.as_str()).collect();
    assert!(ids.contains(&"customer.delete"));
    assert!(!ids.contains(&"order.delete"));
    assert!(ids.contains(&"order.event.pay"));
    let order = p
        .database
        .tables
        .iter()
        .find(|t| t.name == "order")
        .unwrap();
    let state = order
        .columns
        .iter()
        .find(|c| c.name == "lifecycle")
        .unwrap();
    assert_eq!(state.initial_value.as_deref(), Some("Draft"));
    assert_eq!(state.allowed.len(), 5);
}

#[test]
fn descriptions_become_comments() {
    let p = lowered(&read("model/fixtures/described.tuml"));
    let order = p
        .database
        .tables
        .iter()
        .find(|t| t.name == "order")
        .unwrap();
    assert_eq!(
        order.comment.as_deref(),
        Some("What a customer buys in one checkout.")
    );
    let total = order.columns.iter().find(|c| c.name == "total").unwrap();
    assert_eq!(
        total.comment.as_deref(),
        Some("Sum of the item prices, *taxes included*.")
    );
    assert_eq!(
        p.comment.as_deref().map(|c| c.lines().next().unwrap()),
        Some("Orders and payments of the **web shop**.")
    );
}

const PARTS: &str = "Model M, version 1.

A Tag has:
  - label: text

An Order has:
  - lines: list of Line
  - tags: list of references to Tag

A Line has:
  - quantity: integer

A Customer has:
  - name: text

Association Follows:
  - followers: list of Customer
  - followed: list of Order
";

#[test]
fn parts_point_at_their_whole_and_many_to_many_gets_join_tables() {
    let p = lowered(PARTS);
    let names: Vec<&str> = p.database.tables.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names,
        ["tag", "order", "line", "customer", "order_tags", "follows"]
    );
    let line = &p.database.tables[2];
    let fk = &line.foreign_keys[0];
    assert_eq!(
        (fk.column.as_str(), fk.target.as_str(), fk.cascade),
        ("order_id", "order", true)
    );
    let follows = &p.database.tables[5];
    let keys: Vec<(&str, bool)> = follows
        .columns
        .iter()
        .map(|c| (c.name.as_str(), c.primary_key))
        .collect();
    assert_eq!(keys, [("followers_id", true), ("followed_id", true)]);
}

#[test]
fn a_reference_to_an_abstract_class_cannot_be_stored() {
    let e = error(
        "Model M, version 1.\n\nA Shape is abstract.\n\nA Circle is a kind of Shape and has:\n  - radius: decimal\n\nA Drawing has:\n  - main: reference to Shape\n",
    );
    assert_eq!(
        e,
        "Drawing.main: Shape is abstract, so it has no table to refer to; refer to one of its concrete kinds"
    );
}

#[test]
fn a_list_of_values_needs_a_maximum() {
    let e = error("Model M, version 1.\n\nAn Order has:\n  - notes: list of text\n");
    assert!(
        e.starts_with("Order.notes: a list of values needs a maximum"),
        "{e}"
    );
}

#[test]
fn bounded_lists_and_texts_become_arrays_and_lengths() {
    let p = lowered(
        "Model M, version 1.\n\nA Level is one of: Low, High.\n\nAn Order has:\n  - notes: list of at most 3 text of at most 40 characters\n  - levels: list of at most 4 Level\n  - code: text of at most 8 characters\n",
    );
    let t = &p.database.tables[0];
    let col = |n: &str| t.columns.iter().find(|c| c.name == n).unwrap();
    assert_eq!(
        (col("notes").max_elements, col("notes").max_length),
        (Some(3), Some(40))
    );
    assert_eq!(col("notes").initial_value.as_deref(), Some("{}"));
    assert_eq!(col("levels").max_elements, Some(4));
    assert_eq!(col("levels").allowed, ["Low", "High"]);
    assert_eq!(
        (col("code").max_elements, col("code").max_length),
        (None, Some(8))
    );
}

#[test]
fn a_column_cannot_store_two_things() {
    let e = error("Model M, version 1.\n\nAn Order has:\n  - id: identifier\n");
    assert_eq!(
        e,
        "Order.id: column id of table order would store both the primary key and Order.id; rename one of them"
    );
}

#[test]
fn profiles_reject_unknown_keys_and_bad_scaling() {
    let local = read("profiles/local.toml");
    let typo = local.replace("tls = false", "tsl = false");
    assert!(
        Profile::parse(&typo)
            .unwrap_err()
            .contains("unknown field `tsl`")
    );
    let bad = Profile::parse(&local.replace("min_replicas = 1", "min_replicas = 3")).unwrap();
    let e = lower(&model(&read("model/domain/shop.tuml")), &bad).unwrap_err();
    assert_eq!(
        e.to_string(),
        "profile local: replicas must satisfy 1 <= min_replicas <= max_replicas (got 3 and 1)"
    );
}

#[test]
fn the_self_profile_cannot_lower_a_domain_model() {
    // Every missing section is reported, not only the first.
    let e = lower(&model(&read("model/domain/shop.tuml")), &profile("self")).unwrap_err();
    let sections: Vec<String> = [
        "deployment",
        "database",
        "security",
        "observability",
        "scaling",
    ]
    .iter()
    .map(|s| {
        format!("profile self: the profile has no [{s}] section, so it cannot lower a domain model")
    })
    .collect();
    assert_eq!(e.to_string(), sections.join("\n"));
}
