//! Naming conventions of the platform. Deterministic, documented in
//! `docs/guide/lowering.md`. Shared by the lowering in Rust (`qed-mda`) and
//! the transformation language (`the snake case of …`, step 34b).

/// `itemCount` or `OrderLine` to `item_count` or `order_line`.
pub fn snake(name: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() {
            // A word starts at an uppercase letter that follows a lowercase
            // letter or digit, or that starts a new word after an acronym
            // (`IRVersion` -> `ir_version`).
            let prev_lower =
                i > 0 && (chars[i - 1].is_ascii_lowercase() || chars[i - 1].is_ascii_digit());
            let acronym_end = i > 0
                && chars[i - 1].is_ascii_uppercase()
                && chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase());
            if prev_lower || acronym_end {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The English plural of the last word of a snake_case name, by spelling only:
/// `order_line` to `order_lines`, `category` to `categories`, `address` to
/// `addresses`.
pub fn plural(name: &str) -> String {
    let vowel = |c: char| "aeiou".contains(c);
    let chars: Vec<char> = name.chars().collect();
    let n = chars.len();
    if n >= 2 && chars[n - 1] == 'y' && !vowel(chars[n - 2]) {
        format!("{}ies", &name[..name.len() - 1])
    } else if ["s", "x", "z", "ch", "sh"]
        .iter()
        .any(|e| name.ends_with(e))
    {
        format!("{name}es")
    } else {
        format!("{name}s")
    }
}

/// `itemCount` to `item-count`: snake case with hyphens.
pub fn kebab(name: &str) -> String {
    snake(name).replace('_', "-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snake_case() {
        assert_eq!(snake("itemCount"), "item_count");
        assert_eq!(snake("OrderLine"), "order_line");
        assert_eq!(snake("IRVersion"), "ir_version");
        assert_eq!(snake("total"), "total");
        assert_eq!(snake("address2Line"), "address2_line");
    }

    #[test]
    fn plurals() {
        assert_eq!(plural("order"), "orders");
        assert_eq!(plural("category"), "categories");
        assert_eq!(plural("day"), "days");
        assert_eq!(plural("address"), "addresses");
        assert_eq!(plural("box"), "boxes");
        assert_eq!(plural("order_line"), "order_lines");
    }
}
