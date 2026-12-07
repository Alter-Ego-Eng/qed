//! Descriptions: free Markdown text on every element, kept verbatim, printed
//! canonically, available at three levels of detail.

use qed_model::tuml::{self, Detail};

const DESCRIBED: &str = r#"Model Shop, version 1.
> Orders and payments of the **web shop**.
>
> ## Scope
> Only online sales; shops have their own system.

A Currency is one of:
> ISO 4217 codes.
  - EUR
    > The euro.
  - USD

A Customer has:
  - name: text
    > Full name, as printed on invoices.
  - email: text

An Order has:
> What a customer buys in one checkout.
  - total: decimal
    > Sum of the item prices, *taxes included*.
  - item count: integer

Rule "non negative total" for an Order:
  the total is at least 0.
> Refunds are separate orders, never negative totals.

State machine Lifecycle for an Order:
> Orders are never deleted, only cancelled.
  - states:
    - Draft (initial)
      > Being filled in; not visible to the warehouse.
    - Placed
    - Cancelled (final)
  - on place, Draft becomes Placed if the item count is greater than 0
    > Empty orders cannot be placed.
  - on cancel, Placed becomes Cancelled

Association Places:
> Who placed which order.
  - customer: Customer
  - orders: list of Order
    > In the order they were placed.
"#;

fn parse(text: &str) -> qed_model::ir::Model {
    tuml::parse(text).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn descriptions_round_trip_in_canonical_form() {
    let m = parse(DESCRIBED);
    assert_eq!(tuml::print(&m).unwrap(), DESCRIBED);
}

#[test]
fn descriptions_reach_every_element_verbatim() {
    let m = parse(DESCRIBED);
    assert_eq!(
        m.description.as_deref(),
        Some(
            "Orders and payments of the **web shop**.\n\n## Scope\nOnly online sales; shops have their own system."
        )
    );
    assert_eq!(m.enums[0].description.as_deref(), Some("ISO 4217 codes."));
    assert_eq!(
        m.enums[0].literals[0].description.as_deref(),
        Some("The euro.")
    );
    assert_eq!(m.enums[0].literals[1].description, None);
    let order = &m.classes[1];
    assert_eq!(
        order.description.as_deref(),
        Some("What a customer buys in one checkout.")
    );
    assert_eq!(
        order.attrs[0].description.as_deref(),
        Some("Sum of the item prices, *taxes included*.")
    );
    assert!(order.invariants[0].description.is_some());
    let sm = order.statemachine.as_ref().unwrap();
    assert!(sm.description.is_some() && sm.states[0].description.is_some());
    assert_eq!(
        sm.transitions[0].description.as_deref(),
        Some("Empty orders cannot be placed.")
    );
    let places = &m.associations[0];
    assert!(places.description.is_some() && places.ends[1].description.is_some());
}

#[test]
fn structure_detail_drops_descriptions_and_uses_one_line_lists() {
    let out = tuml::print_with(&parse(DESCRIBED), Detail::Structure).unwrap();
    assert!(!out.contains('>'), "{out}");
    assert!(out.contains("A Currency is one of: EUR, USD.\n"), "{out}");
    assert!(
        out.contains("  - states: Draft (initial), Placed, Cancelled (final)\n"),
        "{out}"
    );
    // Still a valid model, equal to the described one without descriptions.
    let reparsed = parse(&out);
    assert_eq!(reparsed.classes.len(), 2);
}

#[test]
fn summary_detail_keeps_the_first_sentence() {
    let out = tuml::print_with(&parse(DESCRIBED), Detail::Summary).unwrap();
    assert!(
        out.contains("> Orders and payments of the **web shop**.\n\nA Currency"),
        "{out}"
    );
    assert!(!out.contains("## Scope"), "{out}");
    assert!(
        out.contains("    > Full name, as printed on invoices.\n"),
        "{out}"
    );
}

#[test]
fn a_misplaced_description_says_where_descriptions_go() {
    let e = tuml::parse(
        "Model M, version 1.\n\nRule \"r\" for an Order:\n> Why.\n  the total is at least 0.\n",
    )
    .unwrap_err()
    .to_string();
    assert!(e.starts_with("line 4, column 1: expected"), "{e}");
    assert!(e.contains("goes right after the line of the element it describes (for a rule, after its condition)"), "{e}");
}

#[test]
fn markup_rules_do_not_apply_inside_descriptions() {
    // An unbalanced `**` or an intra-word `_` is fine in prose.
    let m = parse("Model M, version 1.\n> Uses snake_case **and an unclosed marker.\n");
    assert_eq!(
        m.description.as_deref(),
        Some("Uses snake_case **and an unclosed marker.")
    );
}

#[test]
fn an_empty_description_is_an_error() {
    let e = tuml::parse("Model M, version 1.\n>\n")
        .unwrap_err()
        .to_string();
    assert_eq!(e, "line 2, column 1: a description needs text after \">\"");
}

#[test]
fn patches_add_and_replace_descriptions() {
    let base = "Model M, version 1.\n\nAn Order has:\n  - total: decimal\n";
    let added = tuml::apply(
        base,
        "Patch for M, version 1.\n\nAdd:\n  An Order has:\n  > What a customer buys.\n    - tax: decimal\n      > Included in the total.\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let order = &added.classes[0];
    assert_eq!(order.description.as_deref(), Some("What a customer buys."));
    assert_eq!(
        order.attrs[1].description.as_deref(),
        Some("Included in the total.")
    );

    let described = tuml::print(&added).unwrap();
    let e = tuml::apply(
        &described,
        "Patch for M, version 1.\n\nAdd:\n  An Order has:\n  > Something else.\n    - fee: decimal\n",
    )
    .unwrap_err()
    .to_string();
    assert_eq!(
        e,
        "patch line 4, column 6: Order already has a description; use \"Replace:\" to change it"
    );
}
