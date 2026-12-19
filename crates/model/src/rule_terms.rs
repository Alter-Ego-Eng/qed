//! The terms the rules of the self metamodels use, for the Rust checks the
//! `self` cartridge generates from them (step 35e): the same functions as
//! Lean's `QedRules` (`lean/QedRules.lean`), so that both checks mean the
//! same.

/// `b` is reached from `a` through the edges (each from its first to its
/// second component) in zero or more steps: `QedRules.Reaches`.
pub fn reaches<'a, T: PartialEq + 'a>(
    edges: impl Iterator<Item = (&'a T, &'a T)>,
    a: &'a T,
    b: &'a T,
) -> bool {
    let edges: Vec<(&T, &T)> = edges.collect();
    let mut reached: Vec<&T> = vec![a];
    let mut i = 0;
    while i < reached.len() {
        let x = reached[i];
        for (from, to) in &edges {
            if *from == x && !reached.contains(to) {
                reached.push(to);
            }
        }
        i += 1;
    }
    reached.contains(&b)
}

/// The text starts with a capital letter: `QedRules.capitalFirst`.
pub fn capital_first(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

/// The text starts with a lowercase letter: `QedRules.lowercaseFirst`.
pub fn lowercase_first(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_lowercase())
}

/// Every character is a letter or a digit: `QedRules.lettersAndDigits`.
pub fn letters_and_digits(s: &str) -> bool {
    s.chars().all(|c| c.is_ascii_alphanumeric())
}

/// The text starts with a digit: `QedRules.digitFirst`.
pub fn digit_first(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_digit())
}

/// The number of characters: `String.length` in Lean.
pub fn length(s: &str) -> i64 {
    s.chars().count() as i64
}

/// The part occurs in the text: `QedRules.contains`.
pub fn contains(text: &str, part: &str) -> bool {
    text.contains(part)
}

/// `A followed by B` (step 35e): `String.append` in Lean.
pub fn concat(a: &str, b: &str) -> String {
    format!("{a}{b}")
}

/// `the characters START to END of TEXT`: `QedRules.slice`.
pub fn slice(text: &str, start: i64, end: i64) -> String {
    crate::expr::slice(text, start, end)
}

/// `the lowercase of TEXT`: `QedRules.lowercase`.
pub fn lowercase(text: &str) -> String {
    crate::expr::lowercase(text)
}

/// `(the concatenation, for each character c at position i of TEXT, of
/// VALUE)`: `QedRules.spell`, positions counted from 1.
pub fn spell(text: &str, value: impl Fn(&str, &i64) -> String) -> String {
    let mut out = String::new();
    for (k, c) in text.chars().enumerate() {
        out.push_str(&value(c.encode_utf8(&mut [0; 4]), &(k as i64 + 1)));
    }
    out
}

/// `for each word w of TEXT, …` (step 28c): the parts between spaces that
/// are not empty, in order: `QedRules.words`.
pub fn words(text: &str) -> Vec<&str> {
    text.split(' ').filter(|w| !w.is_empty()).collect()
}

/// No two elements at different places are the same: `List.Pairwise` of
/// the negation, as the Lean rules state it.
pub fn pairwise<T>(items: &[T], differ: impl Fn(&T, &T) -> bool) -> bool {
    items
        .iter()
        .enumerate()
        .all(|(i, a)| items[i + 1..].iter().all(|b| differ(a, b)))
}

/// `2 to the power of N`, as the Lean rules state it (`2 ^ n.toNat`): a
/// negative exponent reads as 0. Exponents above 62 do not fit and saturate.
pub fn power_of_two(n: i64) -> i64 {
    match n {
        ..=0 => 1,
        1..=62 => 1i64 << n,
        _ => i64::MAX,
    }
}

/// No value occurs twice: `List.Nodup`, as the Lean rules state `… are
/// distinct` (step 28c).
pub fn distinct<T: PartialEq>(items: impl Iterator<Item = T>) -> bool {
    let values: Vec<T> = items.collect();
    pairwise(&values, |a, b| a != b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaching_follows_edges_and_stops_on_circles() {
        let e = [(1, 2), (2, 3), (3, 1), (4, 5)];
        let edges = || e.iter().map(|(a, b)| (a, b));
        assert!(reaches(edges(), &1, &1));
        assert!(reaches(edges(), &1, &3));
        assert!(!reaches(edges(), &1, &4));
        assert!(!reaches(edges(), &5, &4));
    }

    #[test]
    fn texts_have_shapes() {
        assert!(capital_first("Order") && !capital_first("order") && !capital_first(""));
        assert!(lowercase_first("itemCount") && !lowercase_first("Item"));
        assert!(letters_and_digits("a1B") && !letters_and_digits("a-b"));
        assert!(digit_first("2x") && !digit_first("x2") && !digit_first(""));
        assert_eq!(slice("order", 2, 4), "rde");
        assert_eq!(slice("order", 0, 1), "o");
        assert_eq!(slice("order", 5, 9), "r");
        assert_eq!(slice("order", 4, 2), "");
        assert_eq!(lowercase("ItemÉ2"), "itemÉ2");
        assert_eq!(concat("a", "b"), "ab");
        assert_eq!(spell("ab", |c, i| format!("{c}{i}")), "a1b2");
        assert!(pairwise(&[1, 2, 3], |a, b| a != b) && !pairwise(&[1, 2, 1], |a, b| a != b));
    }
}
