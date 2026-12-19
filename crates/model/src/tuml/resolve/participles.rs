//! Past participles of verbs, for readings in the passive (step 37h): the
//! regular ones by spelling (`contained`, `placed`, `carried`, `stopped`),
//! the irregular ones from a list written here (`held`, `written`), so a
//! model reads the same with or without the word data of step 37.

/// Verbs whose past participle is not regular, with it (common English
/// verbs and the compounds models use).
const IRREGULAR: &[(&str, &str)] = &[
    ("arise", "arisen"),
    ("awake", "awoken"),
    ("bear", "borne"),
    ("beat", "beaten"),
    ("become", "become"),
    ("begin", "begun"),
    ("bend", "bent"),
    ("bid", "bid"),
    ("bind", "bound"),
    ("bite", "bitten"),
    ("blow", "blown"),
    ("break", "broken"),
    ("bring", "brought"),
    ("broadcast", "broadcast"),
    ("build", "built"),
    ("buy", "bought"),
    ("catch", "caught"),
    ("choose", "chosen"),
    ("cling", "clung"),
    ("come", "come"),
    ("cost", "cost"),
    ("creep", "crept"),
    ("cut", "cut"),
    ("deal", "dealt"),
    ("dig", "dug"),
    ("do", "done"),
    ("draw", "drawn"),
    ("drink", "drunk"),
    ("drive", "driven"),
    ("eat", "eaten"),
    ("fall", "fallen"),
    ("feed", "fed"),
    ("feel", "felt"),
    ("fight", "fought"),
    ("find", "found"),
    ("flee", "fled"),
    ("fly", "flown"),
    ("forbid", "forbidden"),
    ("forecast", "forecast"),
    ("forget", "forgotten"),
    ("forgive", "forgiven"),
    ("freeze", "frozen"),
    ("get", "got"),
    ("give", "given"),
    ("go", "gone"),
    ("grind", "ground"),
    ("grow", "grown"),
    ("hang", "hung"),
    ("have", "had"),
    ("hear", "heard"),
    ("hide", "hidden"),
    ("hit", "hit"),
    ("hold", "held"),
    ("hurt", "hurt"),
    ("keep", "kept"),
    ("know", "known"),
    ("lay", "laid"),
    ("lead", "led"),
    ("leave", "left"),
    ("lend", "lent"),
    ("let", "let"),
    ("lie", "lain"),
    ("light", "lit"),
    ("lose", "lost"),
    ("make", "made"),
    ("mean", "meant"),
    ("meet", "met"),
    ("mislead", "misled"),
    ("override", "overridden"),
    ("oversee", "overseen"),
    ("overwrite", "overwritten"),
    ("pay", "paid"),
    ("put", "put"),
    ("quit", "quit"),
    ("read", "read"),
    ("rebuild", "rebuilt"),
    ("resend", "resent"),
    ("rewrite", "rewritten"),
    ("ride", "ridden"),
    ("ring", "rung"),
    ("rise", "risen"),
    ("run", "run"),
    ("say", "said"),
    ("see", "seen"),
    ("seek", "sought"),
    ("sell", "sold"),
    ("send", "sent"),
    ("set", "set"),
    ("shake", "shaken"),
    ("shed", "shed"),
    ("shine", "shone"),
    ("shoot", "shot"),
    ("show", "shown"),
    ("shut", "shut"),
    ("sing", "sung"),
    ("sink", "sunk"),
    ("sit", "sat"),
    ("slide", "slid"),
    ("speak", "spoken"),
    ("spend", "spent"),
    ("spin", "spun"),
    ("split", "split"),
    ("spread", "spread"),
    ("stand", "stood"),
    ("steal", "stolen"),
    ("stick", "stuck"),
    ("sting", "stung"),
    ("strike", "struck"),
    ("string", "strung"),
    ("swear", "sworn"),
    ("sweep", "swept"),
    ("swim", "swum"),
    ("swing", "swung"),
    ("take", "taken"),
    ("teach", "taught"),
    ("tear", "torn"),
    ("tell", "told"),
    ("think", "thought"),
    ("throw", "thrown"),
    ("undergo", "undergone"),
    ("understand", "understood"),
    ("undertake", "undertaken"),
    ("uphold", "upheld"),
    ("upset", "upset"),
    ("wake", "woken"),
    ("wear", "worn"),
    ("weave", "woven"),
    ("win", "won"),
    ("wind", "wound"),
    ("withdraw", "withdrawn"),
    ("withhold", "withheld"),
    ("write", "written"),
];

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
    if let Ok(i) = IRREGULAR.binary_search_by(|(b, _)| b.cmp(&base)) {
        return vec![IRREGULAR[i].1.to_string()];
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
    written.ends_with("ed") || IRREGULAR.iter().any(|(_, p)| *p == written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_sorted_for_binary_search() {
        assert!(IRREGULAR.windows(2).all(|w| w[0].0 < w[1].0));
    }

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
