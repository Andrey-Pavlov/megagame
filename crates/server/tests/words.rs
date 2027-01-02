//! What soldiers shout, in every language.
use std::collections::BTreeMap;

fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../{n}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// Kind of shout: English lines, Russian lines.
fn lines() -> BTreeMap<String, [Vec<String>; 2]> {
    let mut all = BTreeMap::new();
    let mut kind = String::new();
    for l in text("tools/lines.txt").lines().map(str::trim).filter(|l| !l.starts_with('#')) {
        if let Some(k) = l.strip_prefix('[') {
            kind = k.trim_end_matches(']').to_string();
            all.insert(kind.clone(), [vec![], vec![]]);
        } else if let Some((lang, say)) = l.split_once('=') {
            if let Some(n) = ["en", "ru"].iter().position(|x| *x == lang.trim()) {
                all.get_mut(&kind).unwrap()[n] = say.split('|').map(|s| s.trim().to_string()).collect();
            }
        }
    }
    all
}

/// Every shout of the simulation has words in English and in Russian.
#[test]
fn every_shout_has_words_in_both_languages() {
    let (code, lines) = (text("crates/server/src/crowd.rs"), lines());
    let shouts: Vec<&str> = code.lines().filter(|l| l.contains("Shout::") && l.contains("=> \"")).filter_map(|l| l.split('"').nth(1)).collect();
    assert!(shouts.len() > 25);
    for s in shouts {
        let l = lines.get(s).unwrap_or_else(|| panic!("nobody knows what to say for '{s}'"));
        assert!(!l[0].is_empty() && !l[1].is_empty(), "{s}");
    }
}

/// English lines are written in Latin letters, Russian ones in Cyrillic.
#[test]
fn no_language_is_mixed_up() {
    for (kind, [en, ru]) in lines() {
        assert!(en.iter().all(|l| l.is_ascii()), "{kind}: {en:?}");
        assert!(ru.iter().all(|l| !l.chars().any(|c| c.is_ascii_alphabetic())), "{kind}: {ru:?}");
    }
}

/// The list the game reads holds exactly the written lines, each with a place in the
/// recording for both voices: nobody forgot to record something.
#[test]
fn every_line_is_recorded() {
    let made = text("client/street/words.gd");
    for (kind, both) in lines() {
        assert_eq!(made.matches(&format!("\"{kind}\": [")).count(), 2, "{kind}");
        for l in both.iter().flatten() {
            assert!(made.contains(&format!("[\"{l}\", [[")), "{kind}: {l}");
        }
    }
}
