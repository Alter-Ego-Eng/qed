//! Past participles of verbs, for readings in the passive (step 37h): the
//! regular ones by spelling (`contained`, `placed`, `carried`, `stopped`),
//! the irregular ones from qed's own lexicon (`model/lexicon/verbs.tuml`,
//! compiled in: `held`, `written`), so a model reads the same with or
//! without the word data of step 37.

/// The bases a verb's word may come from: itself, or the word it is the
/// third person of (`contains` from `contain`, `carries` from `carry`).
pub(crate) fn bases(word: &str) -> Vec<String> {
    let mut out = vec![word.to_string()];
    for (end, by) in [("ies", "y"), ("es", ""), ("s", "")] {
        if let Some(stem) = word.strip_suffix(end) {
            let b = format!("{stem}{by}");
            if !b.is_empty() && crate::naming::plural(&b) == word && !out.contains(&b) {
                out.push(b);
            }
        }
    }
    out
}

/// The past participle of a verb's base form: from the list when the verb
/// is irregular, by spelling otherwise (`e` takes `d`, a consonant and `y`
/// take `ied`, a consonant after one vowel doubles, as in `stopped`; the
/// spelling may give two, `visited` and `visitted`, the first being right).
pub(crate) fn participles(base: &str) -> Vec<String> {
    if let Some(p) = crate::lexicon::irregular_participle(base) {
        return vec![p.to_string()];
    }
    let vowel = |c: char| "aeiou".contains(c);
    if base.ends_with('e') {
        return vec![format!("{base}d")];
    }
    if let Some(stem) = base.strip_suffix('y')
        && !stem.ends_with(vowel)
    {
        return vec![format!("{stem}ied")];
    }
    let mut out = vec![format!("{base}ed")];
    let c: Vec<char> = base.chars().collect();
    if let [.., x, y, z] = c[..]
        && !vowel(x)
        && vowel(y)
        && !vowel(z)
        && !"wxy".contains(z)
    {
        out.push(format!("{base}{z}ed"));
    }
    out
}

/// Whether a word reads as a past participle qed knows how to form: a
/// regular one (`…ed`) or one of the list.
pub(crate) fn known(written: &str) -> bool {
    written.ends_with("ed") || crate::lexicon::is_irregular_participle(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regular_and_irregular_participles() {
        assert_eq!(participles("contain"), ["contained"]);
        assert_eq!(participles("place"), ["placed"]);
        assert_eq!(participles("carry"), ["carried"]);
        assert_eq!(participles("stop"), ["stoped", "stopped"]);
        assert_eq!(participles("hold"), ["held"]);
        assert_eq!(participles("pay"), ["paid"]);
        assert_eq!(participles("write"), ["written"]);
    }
}
