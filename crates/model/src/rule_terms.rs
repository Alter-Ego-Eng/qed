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

/// No two elements at different places are the same: `List.Pairwise` of
/// the negation, as the Lean rules state it.
pub fn pairwise<T>(items: &[T], differ: impl Fn(&T, &T) -> bool) -> bool {
    items
        .iter()
        .enumerate()
        .all(|(i, a)| items[i + 1..].iter().all(|b| differ(a, b)))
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
        assert!(pairwise(&[1, 2, 3], |a, b| a != b) && !pairwise(&[1, 2, 1], |a, b| a != b));
    }
}
