//! The structure level: models that use other models and libraries, and
//! elements defined in code, made precise later by a patch.

use qed_model::ir::CodeKind;
use qed_model::tuml;

const ORDERS: &str =
    "Model Orders, version 1, uses Catalog, Pricing and the libraries Stripe and Numpy.
> Taking and paying orders.

A Basket is defined in code.
> What a customer is about to buy.

Operation place order is defined in code.

Operation \"get_or_create\" is defined in code.

An \"_Item\" is defined in code.
";

#[test]
fn uses_libraries_and_code_elements_round_trip() {
    let m = tuml::parse(ORDERS).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.uses, ["Catalog", "Pricing"]);
    assert_eq!(m.libraries, ["Stripe", "Numpy"]);
    let d: Vec<(&str, &str, &CodeKind)> = m
        .declared
        .iter()
        .map(|d| (d.id.as_str(), d.code.as_str(), &d.kind))
        .collect();
    assert_eq!(
        d,
        [
            ("Basket", "Basket", &CodeKind::Type),
            ("placeOrder", "place_order", &CodeKind::Operation),
            ("get_or_create", "get_or_create", &CodeKind::Operation),
            ("_Item", "_Item", &CodeKind::Type),
        ]
    );
    assert_eq!(tuml::print(&m).unwrap(), ORDERS);
}

#[test]
fn a_symbol_that_is_a_valid_name_is_printed_without_quotes() {
    let m = tuml::parse("Model M, version 1.\n\nOperation \"bulk_create\" is defined in code.\n")
        .unwrap();
    assert_eq!(m.declared[0].id, "bulkCreate");
    assert_eq!(
        tuml::print(&m).unwrap(),
        "Model M, version 1.\n\nOperation bulk create is defined in code.\n"
    );
}

#[test]
fn header_forms() {
    for (text, uses, libs) in [
        ("Model M, version 1, uses A.\n", vec!["A"], vec![]),
        (
            "Model M, version 1, uses A and B.\n",
            vec!["A", "B"],
            vec![],
        ),
        (
            "Model M, version 1, uses the library X.\n",
            vec![],
            vec!["X"],
        ),
        (
            "Model M, version 1, uses A and the library X.\n",
            vec!["A"],
            vec!["X"],
        ),
    ] {
        let m = tuml::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(
            (m.uses.clone(), m.libraries.clone()),
            (
                uses.iter().map(|s| s.to_string()).collect(),
                libs.iter().map(|s| s.to_string()).collect()
            )
        );
        assert_eq!(tuml::print(&m).unwrap(), text);
    }
}

#[test]
fn problems_are_reported_with_the_element() {
    let e = tuml::parse("Model M, version 1, uses M.\n").unwrap_err();
    assert!(e.to_string().contains("does not use itself"), "{e}");
    let e = tuml::parse("Model M, version 1, uses A and A.\n").unwrap_err();
    assert!(e.to_string().contains("named twice"), "{e}");
    let e = tuml::parse("Model M, version 1.\n\nA Basket is defined in code.\n\nA Basket has:\n  - total: integer\n").unwrap_err();
    assert!(e.to_string().contains("Basket"), "{e}");
}

#[test]
fn a_patch_makes_an_element_defined_in_code_precise() {
    let model = "Model Shop, version 1.\n\nA Basket is defined in code.\n\nOperation total is defined in code.\n";
    let patch =
        "Patch for Shop, version 1.\n\nAdd:\n  A Basket has:\n    - items: integer from 0 to 50\n";
    let m = tuml::apply(model, patch).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.declared.len(), 1);
    assert_eq!(m.classes[0].name, "Basket");
    let more = "Patch for Shop, version 1.\n\nAdd:\n  A Voucher is defined in code.\n";
    let m = tuml::apply(model, more).unwrap();
    assert_eq!(
        m.declared.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
        ["Basket", "total", "Voucher"]
    );
    let twice = "Patch for Shop, version 1.\n\nAdd:\n  A Basket is defined in code.\n";
    assert!(tuml::apply(model, twice).is_err());
}

#[test]
fn an_operation_defined_in_code_becomes_a_contract() {
    let model = "Model Shop, version 1.\n\nOperation total is defined in code.\n";
    let patch = "Patch for Shop, version 1.\n\nAdd:\n  Operation total with items (integer from 0 to 50) gives integer from 0 to 5000.\n";
    let m = tuml::apply(model, patch).unwrap_or_else(|e| panic!("{e}"));
    assert!(m.declared.is_empty());
    assert_eq!(m.operations.len(), 1);
    assert_eq!(m.operations[0].id, "total");
}
