//! The data structures of a metamodel (records, unions of kinds, choices),
//! made by a transformation written in qed itself
//! (`model/transformations/structure.tuml`) and run by `qed-transform`. The
//! self cartridge prints them in Rust and Lean; how each kind of value is
//! written comes from the target models (`targets::spell`).

use std::sync::LazyLock;

use qed_model::ir::Model;
use qed_model::metamodels;
pub use qed_model::structure::{
    Base, Choice, ChoiceValue, Field, Record, Shape, Structure, Variant,
};
use qed_model::target::ValueKind;
use qed_model::transformation::Transformation;
use qed_model::tuml;

use crate::CartridgeError;
use crate::targets::{self, Target};

static TRANSFORMATION: LazyLock<Transformation> = LazyLock::new(|| {
    tuml::transformation::parse(include_str!(
        "../../../model/transformations/structure.tuml"
    ))
    .unwrap_or_else(|e| panic!("model/transformations/structure.tuml: {e}"))
});

/// The data structures of a metamodel.
pub fn structure(model: &Model) -> Result<Structure, CartridgeError> {
    let input =
        serde_json::to_value(model).map_err(|e| CartridgeError::Transformation(e.to_string()))?;
    let out = qed_transform::run(
        &TRANSFORMATION,
        &[metamodels::qed()],
        metamodels::structure(),
        &[input],
    )
    .map_err(CartridgeError::Transformation)?;
    serde_json::from_value(out).map_err(|e| CartridgeError::Transformation(e.to_string()))
}

/// The base type of a field, as the target writes it: the named
/// enumeration or class, or the target's type for the kind of value.
pub fn base(target: &Target, f: &Field) -> String {
    let kind = match f.base {
        Base::Named => return f.named.clone().unwrap_or_default(),
        Base::TruthValue => ValueKind::TruthValues,
        Base::Integer => ValueKind::Integers,
        Base::DecimalNumber => ValueKind::Decimals,
        Base::TextValue => ValueKind::Texts,
        Base::IdentifierValue => ValueKind::Identifiers,
    };
    targets::spell(target, kind, "")
}

/// The type of a field, as the target writes it: its base, boxed if the
/// field says so and the target has a form for it, then held by the form
/// its shape needs (a list, an optional value).
pub fn field_type(target: &Target, f: &Field) -> String {
    let mut t = base(target, f);
    if f.boxed && target.values.iter().any(|v| v.kind == ValueKind::OwnKind) {
        t = targets::spell(target, ValueKind::OwnKind, &t);
    }
    match f.shape {
        Shape::Single => t,
        Shape::Optional => targets::spell(target, ValueKind::OptionalValues, &t),
        Shape::Many => targets::spell(target, ValueKind::Lists, &t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The structures of qed's metamodels meet the rules of
    /// `model/self/structure.tuml`, and say what the self cartridge prints:
    /// `Expr` is a union whose kinds hold boxed expressions and lists of
    /// them.
    #[test]
    fn metamodels_have_well_formed_structures() {
        for m in [
            metamodels::qed(),
            metamodels::bounded(),
            metamodels::procedure(),
            metamodels::profile(),
            metamodels::psm(),
            metamodels::structure(),
        ] {
            let st = structure(m).unwrap();
            assert_eq!(st.name, m.name);
            assert_eq!(st.choices.len(), m.enums.len(), "{}", m.name);
            for r in &st.records {
                assert!(r.a_union_has_kinds_and_no_fields(), "{}.{}", m.name, r.name);
                for f in r
                    .fields
                    .iter()
                    .chain(r.variants.iter().flat_map(|v| &v.fields))
                {
                    assert!(f.named_fields_name_their_type(), "{}.{}", r.name, f.name);
                    assert!(f.only_single_values_are_boxed(), "{}.{}", r.name, f.name);
                }
            }
        }
        let st = structure(metamodels::qed()).unwrap();
        let expr = st.records.iter().find(|r| r.name == "Expr").unwrap();
        assert!(expr.union);
        let binary = expr.variants.iter().find(|v| v.name == "Binary").unwrap();
        let lhs = binary.fields.iter().find(|f| f.name == "lhs").unwrap();
        assert!(lhs.boxed);
        assert_eq!(field_type(targets::rust(), lhs), "Box<Expr>");
        assert_eq!(field_type(targets::lean(), lhs), "Expr");
        let model = st.records.iter().find(|r| r.name == "Model").unwrap();
        let classes = model.fields.iter().find(|f| f.name == "classes").unwrap();
        assert_eq!(field_type(targets::rust(), classes), "Vec<Class>");
        assert_eq!(field_type(targets::lean(), classes), "Array Class");
    }
}
