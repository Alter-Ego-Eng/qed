//! Values of the transformation language added for the lowering (step 34):
//! texts and lists joined (`followed by`), the naming conventions, values
//! chosen by conditions, and derived attributes that call themselves, with
//! a cycle stopped by the depth limit.

use qed_model::tuml;

const SOURCE: &str = "Model Shapes, version 1.

A Shapes has:
  - kinds: list of Kind

A Kind has:
  - id: text
  - name: text
  - parent: optional text
  - size: integer
";

const TARGET: &str = "Model Names, version 1.

A Names has:
  - entries: list of Entry

An Entry has:
  - path: text
  - table: text
  - chain: list of text
  - label: text
  - big: boolean
";

const TRANSFORMATION: &str = "Transformation Naming, version 1, from Shapes to Names.

The chain of a Kind are (the chain of the Kind identified by the parent of the kind followed by the kind if the kind has a parent, otherwise the kind).
> The kind's ancestors, the root first, then the kind.

Make a Names from a Shapes:
  - entries: an Entry from each kind of the kinds of the shapes

Make an Entry from a Kind:
  - path: \"/api/\" followed by the kebab case of the plural of the snake case of the name of the kind
  - table: the snake case of the name of the kind
  - chain: the name of the chain of the kind
  - label: (\"large\" if the size of the kind is greater than 10, \"medium\" if the size of the kind is greater than 5, otherwise \"small\") followed by \" \" followed by the size of the kind
  - big: whether (the size of the kind if the kind has a parent, otherwise 0) is greater than 5
";

fn run(input: serde_json::Value) -> Result<serde_json::Value, String> {
    let t = tuml::transformation::parse(TRANSFORMATION).unwrap_or_else(|e| panic!("{e:?}"));
    let source = tuml::parse(SOURCE).unwrap();
    let target = tuml::parse(TARGET).unwrap();
    qed_transform::run(&t, &[&source], &target, &[input])
}

fn kind(id: &str, name: &str, parent: Option<&str>, size: i64) -> serde_json::Value {
    serde_json::json!({"id": id, "name": name, "parent": parent, "size": size})
}

#[test]
fn joins_names_cases_and_recursion() {
    let out = run(serde_json::json!({"kinds": [
        kind("Item", "Item", None, 3),
        kind("OrderLine", "OrderLine", Some("Item"), 7),
        kind("Category", "Category", Some("OrderLine"), 12),
    ]}))
    .unwrap();
    let entries = out["entries"].as_array().unwrap();
    let field = |i: usize, f: &str| entries[i][f].clone();
    assert_eq!(field(0, "path"), "/api/items");
    assert_eq!(field(1, "path"), "/api/order-lines");
    assert_eq!(field(2, "path"), "/api/categories");
    assert_eq!(field(1, "table"), "order_line");
    assert_eq!(
        field(2, "chain"),
        serde_json::json!(["Item", "OrderLine", "Category"])
    );
    assert_eq!(field(0, "chain"), serde_json::json!(["Item"]));
    assert_eq!(field(0, "label"), "small 3");
    assert_eq!(field(1, "label"), "medium 7");
    assert_eq!(field(2, "label"), "large 12");
    // A conditional value inside a comparison, not a group of conditions.
    assert_eq!(field(0, "big"), false);
    assert_eq!(field(1, "big"), true);
}

#[test]
fn a_cycle_stops_at_the_depth_limit() {
    let err = run(serde_json::json!({"kinds": [
        kind("A", "A", Some("B"), 1),
        kind("B", "B", Some("A"), 1),
    ]}))
    .unwrap_err();
    assert!(
        err.contains("the chain of") && err.contains("a cycle?"),
        "{err}"
    );
}

#[test]
fn the_new_values_print_as_written() {
    let t = tuml::transformation::parse(TRANSFORMATION).unwrap();
    let printed = tuml::transformation::print(&t);
    assert_eq!(printed, TRANSFORMATION);
}
