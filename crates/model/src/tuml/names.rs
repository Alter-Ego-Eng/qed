//! Conversion between readable names ("item count") and IR names ("itemCount").
//! Name words are lowercase ASCII letters and digits, so the mapping is a bijection.

/// `["item", "count"]` -> `"itemCount"`.
pub fn camel(words: &[String]) -> String {
    let mut out = String::new();
    for (i, w) in words.iter().enumerate() {
        if i == 0 {
            out.push_str(w);
        } else {
            let mut cs = w.chars();
            if let Some(c) = cs.next() {
                out.push(c.to_ascii_uppercase());
                out.extend(cs);
            }
        }
    }
    out
}

/// `"itemCount"` -> `"item count"`.
pub fn words(camel: &str) -> String {
    let mut out = String::new();
    for c in camel.chars() {
        if c.is_ascii_uppercase() {
            out.push(' ');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// A valid name word: starts with a lowercase letter, then lowercase letters or digits.
pub fn is_valid_word(w: &str) -> bool {
    w.starts_with(|c: char| c.is_ascii_lowercase())
        && w.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

/// The last segment of a qualified id: `Order.itemCount` -> `itemCount`.
pub fn last_segment(id: &str) -> &str {
    id.rsplit('.').next().unwrap_or(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camel_and_words_are_inverse() {
        let ws: Vec<String> = ["paid", "amount", "2"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(camel(&ws[..2]), "paidAmount");
        assert_eq!(words("paidAmount"), "paid amount");
        assert_eq!(
            words(&camel(&["ir".into(), "version".into()])),
            "ir version"
        );
    }
}
