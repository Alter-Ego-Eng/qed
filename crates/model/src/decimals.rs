//! Measures with decimals (`measure in metres with 2 decimals`, step 49):
//! the canonical model keeps values as written (`2.40`), and its range in
//! counts of the resolution (`from 0.6 to 30` is 60 to 3000). [`lower`]
//! turns them into whole numbers for the gate, the evaluator and the
//! generators: the unit becomes the resolution (a hundredth of a metre),
//! and every value written next to such a measure becomes a count of it.
//! What it cannot place is left a decimal, which the gate refuses, so a
//! value is never silently read at the wrong scale.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

use crate::ir::Model;

/// `text` (`12`, `0.6`, `2.40`) as a count of `10^-decimals`; none if it
/// has more decimals than that (`2.405` with 2), or is too large.
pub fn count(text: &str, decimals: u32) -> Option<i64> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let fraction = fraction.trim_end_matches('0');
    if fraction.len() > decimals as usize
        || whole.is_empty()
        || !whole.chars().all(|c| c.is_ascii_digit())
        || !fraction.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let digits = format!("{whole}{fraction:0<width$}", width = decimals as usize);
    digits.parse().ok()
}

/// A count of `10^-decimals` as the language writes it: `60` with 2 is
/// `0.6`, `3000` is `30`.
pub fn text(count: i64, decimals: u32) -> String {
    let scale = 10i64.pow(decimals);
    let (whole, fraction) = (
        count.unsigned_abs() / scale as u64,
        count.unsigned_abs() % scale as u64,
    );
    let sign = if count < 0 { "-" } else { "" };
    if fraction == 0 {
        return format!("{sign}{whole}");
    }
    let f = format!("{fraction:0>width$}", width = decimals as usize);
    format!("{sign}{whole}.{}", f.trim_end_matches('0'))
}

/// Where a value sits: a literal, an expression of known scale, or one
/// whose scale is unknown (and whether it reads a measure with decimals).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scale {
    Literal,
    Known(u32),
    Unknown { decimals: bool },
}

struct Lowering {
    decimals: BTreeMap<String, u32>,
}

/// The model with measures with decimals as whole numbers (see the module).
pub fn lower(model: &Model) -> Model {
    let decimals: BTreeMap<String, u32> = model
        .classes
        .iter()
        .flat_map(|c| c.attrs.iter())
        .filter_map(|a| a.decimals.map(|d| (a.id.clone(), d as u32)))
        .collect();
    if decimals.is_empty() {
        return model.clone();
    }
    let l = Lowering { decimals };
    let mut json = serde_json::to_value(model).expect("the IR serializes");
    l.walk(&mut json);
    let mut m: Model = serde_json::from_value(json).expect("lowering keeps the IR's shape");
    for a in m.classes.iter_mut().flat_map(|c| c.attrs.iter_mut()) {
        let Some(d) = a.decimals else { continue };
        if let Some(u) = &mut a.unit {
            u.name = format!("{} with {d} decimals", u.name);
            u.denominator *= 10i64.pow(d as u32);
            let g = gcd(u.numerator, u.denominator);
            u.numerator /= g;
            u.denominator /= g;
        }
        if let Some(v) = &a.initial {
            a.initial = Some(scaled_expr(v, d as u32));
        }
    }
    m
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        a.abs().max(1)
    } else {
        gcd(b, a % b)
    }
}

/// A literal at scale `d`: a whole number when exact, else the decimal as
/// written (refused by the gate).
fn scaled_expr(e: &crate::ir::Expr, d: u32) -> crate::ir::Expr {
    let v = serde_json::to_value(e).expect("the IR serializes");
    serde_json::from_value(scaled(&v, d).unwrap_or(v)).expect("an expression")
}

/// The literal `e` (`{"IntLit": …}`, `{"DecimalLit": …}`) at scale `d`.
fn scaled(e: &Value, d: u32) -> Option<Value> {
    let (negative, text) = literal(e)?;
    let n = count(&text, d)?;
    Some(json!({"IntLit": {"value": if negative { -n } else { n }}}))
}

/// A number written as a literal: its sign and digits.
fn literal(e: &Value) -> Option<(bool, String)> {
    if let Some(v) = e.pointer("/IntLit/value").and_then(Value::as_i64) {
        return Some((v < 0, v.unsigned_abs().to_string()));
    }
    let t = e.pointer("/DecimalLit/value").and_then(Value::as_str)?;
    Some(match t.strip_prefix('-') {
        Some(rest) => (true, rest.to_string()),
        None => (false, t.to_string()),
    })
}

/// A literal the gate refuses: a decimal (when no scale can be found for it).
fn unplaced(e: &Value) -> Option<Value> {
    let (negative, text) = literal(e)?;
    let text = if text.contains('.') {
        text
    } else {
        format!("{text}.0")
    };
    Some(json!({"DecimalLit": {"value": if negative { format!("-{text}") } else { text }}}))
}

impl Lowering {
    fn of(&self, id: Option<&Value>) -> Option<u32> {
        id.and_then(Value::as_str)
            .and_then(|i| self.decimals.get(i).copied())
    }

    fn scale(&self, e: &Value) -> Scale {
        let Some((tag, body)) = e.as_object().and_then(|o| o.iter().next()) else {
            return Scale::Unknown { decimals: false };
        };
        let known = |d: Option<u32>| match d {
            Some(d) => Scale::Known(d),
            None => Scale::Known(0),
        };
        match tag.as_str() {
            "IntLit" | "DecimalLit" => Scale::Literal,
            "AttrRef" => known(self.of(body.get("attr"))),
            "Member" => known(self.of(body.get("attr"))),
            "Sum" | "Extreme" => known(self.of(body.get("list"))),
            "Count" | "Length" => Scale::Known(0),
            "Unary" => self.scale(&body["operand"]),
            "Choice" => self.join(self.scale(&body["chosen"]), self.scale(&body["other"])),
            "Binary" => {
                let (l, r) = (self.scale(&body["lhs"]), self.scale(&body["rhs"]));
                match body["op"].as_str() {
                    Some("Add" | "Sub") => self.join(l, r),
                    Some("Mul") => match (l, r) {
                        (Scale::Known(a), Scale::Known(b)) => Scale::Known(a + b),
                        (Scale::Known(a), Scale::Literal) | (Scale::Literal, Scale::Known(a))
                            if !is_decimal(&body["lhs"]) && !is_decimal(&body["rhs"]) =>
                        {
                            Scale::Known(a)
                        }
                        (Scale::Literal, Scale::Literal) => Scale::Literal,
                        _ => Scale::Unknown {
                            decimals: self.mentions(e),
                        },
                    },
                    _ => Scale::Known(0),
                }
            }
            _ => Scale::Unknown {
                decimals: self.mentions(e),
            },
        }
    }

    fn join(&self, a: Scale, b: Scale) -> Scale {
        match (a, b) {
            (Scale::Literal, x) | (x, Scale::Literal) => x,
            (Scale::Known(x), Scale::Known(y)) if x == y => Scale::Known(x),
            (Scale::Unknown { decimals: p }, Scale::Unknown { decimals: q }) => {
                Scale::Unknown { decimals: p || q }
            }
            // Different scales: left for the gate's unit check.
            (Scale::Known(x), Scale::Known(_)) => Scale::Known(x),
            (Scale::Known(x), _) | (_, Scale::Known(x)) => Scale::Unknown { decimals: x > 0 },
        }
    }

    /// Whether `e` reads a measure with decimals anywhere.
    fn mentions(&self, e: &Value) -> bool {
        match e {
            Value::String(s) => self.decimals.contains_key(s),
            Value::Array(v) => v.iter().any(|x| self.mentions(x)),
            Value::Object(o) => o.values().any(|x| self.mentions(x)),
            _ => false,
        }
    }

    /// Place the literal `side` next to a value of scale `other`.
    fn place(&self, side: &mut Value, other: Scale) {
        if self.scale(side) != Scale::Literal {
            return;
        }
        let new = match other {
            Scale::Known(d) if d > 0 => scaled(side, d).or_else(|| unplaced(side)),
            Scale::Unknown { decimals: true } => unplaced(side),
            _ => None,
        };
        if let Some(v) = new {
            *side = v;
        }
    }

    fn walk(&self, v: &mut Value) {
        match v {
            Value::Array(items) => items.iter_mut().for_each(|x| self.walk(x)),
            Value::Object(o) => {
                o.values_mut().for_each(|x| self.walk(x));
                self.binary(o);
                self.assignment(o);
                self.slot(o);
            }
            _ => {}
        }
    }

    /// `{"Binary": {op, lhs, rhs}}`: a literal beside a measure with
    /// decimals, in a comparison, a sum or a difference.
    fn binary(&self, o: &mut Map<String, Value>) {
        let Some(Value::Object(b)) = o.get_mut("Binary") else {
            return;
        };
        if !matches!(
            b.get("op").and_then(Value::as_str),
            Some("Add" | "Sub" | "Eq" | "Ne" | "Lt" | "Le" | "Gt" | "Ge")
        ) {
            return;
        }
        let (l, r) = (self.scale(&b["lhs"]), self.scale(&b["rhs"]));
        if let Some(lhs) = b.get_mut("lhs") {
            self.place(lhs, r);
        }
        if let Some(rhs) = b.get_mut("rhs") {
            self.place(rhs, l);
        }
    }

    /// An assignment (`set the width to 2.4`): `{target, value}`.
    fn assignment(&self, o: &mut Map<String, Value>) {
        let Some(d) = self.of(o.get("target")) else {
            return;
        };
        if let Some(value) = o.get_mut("value") {
            self.place(value, Scale::Known(d));
        }
    }

    /// A value of an instance: `{feature, value: {"DecimalDatum": …}}`.
    fn slot(&self, o: &mut Map<String, Value>) {
        let Some(d) = self.of(o.get("feature")) else {
            return;
        };
        let Some(value) = o.get_mut("value") else {
            return;
        };
        let (negative, text) =
            if let Some(v) = value.pointer("/IntDatum/value").and_then(Value::as_i64) {
                (v < 0, v.unsigned_abs().to_string())
            } else if let Some(t) = value.pointer("/DecimalDatum/value").and_then(Value::as_str) {
                match t.strip_prefix('-') {
                    Some(r) => (true, r.to_string()),
                    None => (false, t.to_string()),
                }
            } else {
                return;
            };
        *value = match count(&text, d) {
            Some(n) => json!({"IntDatum": {"value": if negative { -n } else { n }}}),
            None => {
                json!({"DecimalDatum": {"value": if negative { format!("-{text}") } else { text }}})
            }
        };
    }
}

fn is_decimal(e: &Value) -> bool {
    e.get("DecimalLit").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_texts() {
        assert_eq!(count("2.40", 2), Some(240));
        assert_eq!(count("0.6", 2), Some(60));
        assert_eq!(count("30", 2), Some(3000));
        assert_eq!(count("2.405", 2), None);
        assert_eq!(count("2.400", 2), Some(240));
        assert_eq!(text(60, 2), "0.6");
        assert_eq!(text(3000, 2), "30");
        assert_eq!(text(-245, 2), "-2.45");
    }
}
