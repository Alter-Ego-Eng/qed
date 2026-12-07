//! Every IR fixture must decode into the generated IR and already be canonical.

use qed_model::{IR_VERSION, canonical, ir::Model};

#[test]
fn fixtures_are_valid_canonical_ir() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../model/fixtures");
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".ir.json"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no fixtures in {dir}");
    for path in paths {
        let text = std::fs::read_to_string(&path).unwrap();
        let model: Model =
            canonical::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(model.ir_version, IR_VERSION, "{}", path.display());
        assert_eq!(
            canonical::to_string(&model).unwrap(),
            text,
            "{} is not canonical",
            path.display()
        );
    }
}
