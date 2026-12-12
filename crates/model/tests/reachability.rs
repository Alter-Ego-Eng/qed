//! Closures: `the name of the place is reachable from the home through the
//! roads from the start to the end`.

use qed_model::ir::Expr;
use qed_model::tuml;

const ROADS: &str = include_str!("../../../model/fixtures/gate/reachability.tuml");

#[test]
fn reachability_round_trips() {
    let m = tuml::parse(ROADS).unwrap();
    assert_eq!(tuml::print(&m).unwrap(), ROADS);
    let map = m.classes.iter().find(|c| c.name == "Map").unwrap();
    let Expr::ForAll { body, .. } = &map.invariants[0].expr else {
        panic!("a for each rule");
    };
    let Expr::Reachable {
        edges,
        source,
        target,
        ..
    } = &**body
    else {
        panic!("a reachability: {body:?}");
    };
    assert_eq!(
        (edges.as_str(), source.as_str(), target.as_str()),
        ("Map.roads", "Road.start", "Road.end")
    );
}

#[test]
fn an_edge_joins_values_of_one_type() {
    let text = ROADS.replace("from the start to the end", "from the start to the length");
    let e = tuml::parse(&text).unwrap_err().to_string();
    assert!(e.contains("have different types"), "{e}");
}

#[test]
fn the_edges_are_objects() {
    let text = ROADS
        .replace(
            "  - roads: list of Road",
            "  - roads: list of Road\n  - names: list of identifier",
        )
        .replace("through the roads from", "through the names from");
    let e = tuml::parse(&text).unwrap_err().to_string();
    assert!(e.contains("are not objects"), "{e}");
}
