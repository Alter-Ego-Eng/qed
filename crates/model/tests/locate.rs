//! Every element has a source position, in the model or in the patch that
//! wrote it.

use qed_model::tuml;

fn read(path: &str) -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../").to_string() + path)
        .unwrap()
}

#[test]
fn every_element_of_the_example_models_has_a_position() {
    for path in [
        "model/domain/shop.tuml",
        // Models that use none (qed.tuml uses its package of expressions).
        "model/self/expressions.tuml",
        "model/self/psm.tuml",
        "model/fixtures/described.tuml",
        "model/fixtures/shop-refunds.tuml",
    ] {
        let (model, map) = tuml::parse_located(&read(path)).unwrap();
        for e in tuml::elements(&model).unwrap() {
            assert!(map.contains_key(&e.id), "{path}: no position for {}", e.id);
        }
    }
}

#[test]
fn positions_point_at_the_line_that_introduces_the_element() {
    let (_, map) = tuml::parse_located(&read("model/domain/shop.tuml")).unwrap();
    let at = |id: &str| (map[id].line, map[id].column);
    assert_eq!(at("Order"), (11, 4));
    assert_eq!(at("Order.itemCount"), (13, 5));
    assert_eq!(at("Order.nonNegativeTotal"), (17, 6));
    assert_eq!(at("Order.Lifecycle.Paid"), (21, 38));
    assert_eq!(at("Order.Lifecycle[Placed->Paid on pay]"), (23, 3));
    assert_eq!(at("Places.orders"), (30, 5));
}

#[test]
fn elements_written_by_a_patch_point_into_the_patch() {
    let (_, map) = tuml::apply_located(
        &read("model/domain/shop.tuml"),
        &read("model/patches/shop-refunds.tpatch"),
    )
    .unwrap();
    let refunded = map["Order.refundedAmount"];
    assert!(refunded.patch);
    assert_eq!((refunded.line, refunded.column), (5, 7));
    assert!(!map["Order.total"].patch);
}
