//! Conversions between units (`the width in millimetres`, step 49): the
//! unit of the value converted, and the whole factor of the conversion.

use super::*;

/// The unit and decimals of a measure the resolver can name: an attribute,
/// a parameter, a value of another object, or a sum, extreme, negation,
/// sum or difference of those.
fn measure_of(scope: &Scope<'_>, e: &Expr) -> Option<(crate::types::Unit, u32)> {
    let attr = |id: &str| {
        scope
            .model
            .classes
            .iter()
            .flat_map(|c| &c.attrs)
            .find(|a| a.id == id)
            .and_then(|a| Some((a.unit.clone()?, a.decimals.unwrap_or(0) as u32)))
    };
    match e {
        Expr::AttrRef { attr: a }
        | Expr::Before { attr: a }
        | Expr::Member { attr: a, .. }
        | Expr::Sum { list: a }
        | Expr::Extreme { list: a, .. } => attr(a),
        Expr::ParamRef { name } => scope
            .params
            .iter()
            .find(|p| &p.name == name)
            .and_then(|p| Some((p.unit.clone()?, p.decimals.unwrap_or(0) as u32))),
        Expr::Unary { operand, .. } => measure_of(scope, operand),
        Expr::Binary {
            op: crate::ir::BinaryOp::Add | crate::ir::BinaryOp::Sub,
            lhs,
            rhs,
        } => measure_of(scope, lhs).or_else(|| measure_of(scope, rhs)),
        Expr::Convert { unit, .. } => Some((unit.clone(), 0)),
        _ => None,
    }
}

/// How many of `to` one resolution step of `value` makes: a whole number,
/// or the conversion is refused (it would lose precision).
pub(super) fn factor(
    scope: &Scope<'_>,
    value: &Expr,
    to: &crate::types::Unit,
    pos: crate::tuml::Pos,
) -> Result<i64, Error> {
    let Some((from, decimals)) = measure_of(scope, value) else {
        return Err(Error::at(
            pos,
            "only a measure can be converted: an attribute or parameter declared \"measure in UNIT\"",
        ));
    };
    if !crate::units::same_dimension(&from, to) {
        return Err(Error::at(
            pos,
            format!(
                "{} and {} measure different quantities: no conversion between them",
                from.name, to.name
            ),
        ));
    }
    // One step of `from` is num / (den * 10^decimals) of the coherent unit;
    // one `to` is to.num / to.den: the factor is their ratio.
    let num = i128::from(from.numerator) * i128::from(to.denominator);
    let den = i128::from(from.denominator) * 10i128.pow(decimals) * i128::from(to.numerator);
    let from_name = if decimals > 0 {
        format!("{} with {decimals} decimals", from.name)
    } else {
        from.name.clone()
    };
    if num % den != 0 {
        return Err(Error::at(
            pos,
            format!(
                "{from_name} are not a whole number of {}: convert the other value to {from_name} instead, so no precision is lost",
                to.name
            ),
        ));
    }
    i64::try_from(num / den).map_err(|_| Error::at(pos, "this conversion is too large"))
}
