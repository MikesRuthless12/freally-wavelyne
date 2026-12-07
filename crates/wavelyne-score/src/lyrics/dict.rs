//! How English words sound (PRD FR-128): the CMU Pronouncing Dictionary (BSD licence, its
//! notice in `core/data/lyrics/CMUDICT-LICENSE` and the app's notices), packed one word a line
//! by `scripts/pack-cmudict.mjs`, each phoneme one character of [`ALPHABET`]; and, for a word it
//! lacks, a spelling-to-sound rule good enough for counting syllables and finding the stressed
//! vowel. Read once, on first use, never on the audio thread.

use std::collections::HashMap;
use std::sync::OnceLock;

static PACKED: &str = include_str!("../../data/lyrics/cmudict.txt");

/// The vowels, each with its three stresses; then the consonants (`scripts/pack-cmudict.mjs`).
const VOWELS: [&str; 15] = [
    "AA", "AE", "AH", "AO", "AW", "AY", "EH", "ER", "EY", "IH", "IY", "OW", "OY", "UH", "UW",
];
const CONSONANTS: [&str; 24] = [
    "B", "CH", "D", "DH", "F", "G", "HH", "JH", "K", "L", "M", "N", "NG", "P", "R", "S", "SH", "T",
    "TH", "V", "W", "Y", "Z", "ZH",
];
const ALPHABET: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!#$%&*+-./:;<=>?@";

/// One sound of a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Phone {
    /// Its ARPAbet name without the stress (`"AH"`, `"T"`).
    pub sym: &'static str,
    /// A vowel's stress: 1 primary, 2 secondary, 0 none; `None` for a consonant.
    pub stress: Option<u8>,
}

impl Phone {
    pub fn vowel(self) -> bool {
        self.stress.is_some()
    }
}

fn decode(c: u8) -> Option<Phone> {
    let i = ALPHABET.iter().position(|&a| a == c)?;
    Some(if i < VOWELS.len() * 3 {
        Phone {
            sym: VOWELS[i / 3],
            stress: Some((i % 3) as u8),
        }
    } else {
        Phone {
            sym: CONSONANTS.get(i - VOWELS.len() * 3)?,
            stress: None,
        }
    })
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static TABLE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| PACKED.lines().filter_map(|l| l.split_once(' ')).collect())
}

/// A word as the dictionary keys it: lower case, the punctuation around it dropped, a curly
/// apostrophe made straight.
pub fn key(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’')
        .replace('’', "'")
        .trim_matches('\'')
        .to_lowercase()
}

/// The word's sounds from the dictionary, if it has the word.
pub fn lookup(word: &str) -> Option<Vec<Phone>> {
    let packed = table().get(key(word).as_str())?;
    packed.bytes().map(decode).collect()
}

/// The word's sounds: the dictionary's, or the spelling rule's — and which it was.
pub fn pronounce(word: &str) -> (Vec<Phone>, bool) {
    match lookup(word) {
        Some(p) => (p, true),
        None => (guess(&key(word)), false),
    }
}

/// How many syllables the word has (its vowels).
pub fn syllables(word: &str) -> usize {
    pronounce(word)
        .0
        .iter()
        .filter(|p| p.vowel())
        .count()
        .max(1)
}

/// A spelling-to-sound rule for a word the dictionary lacks (a name, slang): each group of
/// vowel letters one syllable (a silent final `e` and an `-ed` after a consonant not counted),
/// the first syllable stressed, the vowel named by its letters and the consonants by theirs —
/// enough to count syllables and to rhyme by the last vowel and what follows it.
pub fn guess(word: &str) -> Vec<Phone> {
    let letters: Vec<char> = word.chars().filter(char::is_ascii_alphabetic).collect();
    if letters.is_empty() {
        return vec![Phone {
            sym: "AH",
            stress: Some(1),
        }];
    }
    let n = letters.len();
    let vowel = |c: char| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
    // A final silent e (not "be", not "the", not after another vowel or an "l" making "-le").
    let silent_e = n > 2
        && letters[n - 1] == 'e'
        && !vowel(letters[n - 2])
        && !(letters[n - 2] == 'l' && !vowel(letters[n - 3]));
    let mut out = Vec::new();
    let mut i = 0;
    let mut first = true;
    while i < n {
        let c = letters[i];
        let vowel_here = vowel(c) && !(c == 'y' && i == 0);
        if vowel_here {
            let start = i;
            while i < n && vowel(letters[i]) {
                i += 1;
            }
            let group: String = letters[start..i].iter().collect();
            if silent_e && start == n - 1 {
                continue;
            }
            out.push(Phone {
                sym: vowel_sound(&group),
                stress: Some(if first { 1 } else { 0 }),
            });
            first = false;
            continue;
        }
        let pair: String = letters[i..(i + 2).min(n)].iter().collect();
        let (sym, used) = match pair.as_str() {
            "ch" => ("CH", 2),
            "sh" => ("SH", 2),
            "th" => ("TH", 2),
            "ng" => ("NG", 2),
            "ph" => ("F", 2),
            "ck" => ("K", 2),
            "wh" => ("W", 2),
            _ => (consonant_sound(c), 1),
        };
        if !sym.is_empty() {
            out.push(Phone { sym, stress: None });
        }
        i += used;
    }
    if !out.iter().any(|p| p.vowel()) {
        out.push(Phone {
            sym: "AH",
            stress: Some(1),
        });
    }
    out
}

fn vowel_sound(group: &str) -> &'static str {
    match group {
        "ee" | "ea" | "ie" | "ey" => "IY",
        "oo" => "UW",
        "ou" | "ow" => "AW",
        "oi" | "oy" => "OY",
        "ai" | "ay" | "ei" => "EY",
        "oa" => "OW",
        "au" | "aw" => "AO",
        g => match g.chars().next() {
            Some('a') => "AE",
            Some('e') => "EH",
            Some('i') => "IH",
            Some('o') => "AA",
            Some('u') => "AH",
            _ => "IY",
        },
    }
}

fn consonant_sound(c: char) -> &'static str {
    match c {
        'b' => "B",
        'c' | 'k' | 'q' => "K",
        'd' => "D",
        'f' => "F",
        'g' => "G",
        'h' => "HH",
        'j' => "JH",
        'l' => "L",
        'm' => "M",
        'n' => "N",
        'p' => "P",
        'r' => "R",
        's' => "S",
        't' => "T",
        'v' => "V",
        'w' => "W",
        'x' => "K",
        'y' => "Y",
        'z' => "Z",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dictionary_knows_its_words_and_their_stress() {
        let p = lookup("Morning").unwrap();
        let vowels: Vec<(&str, u8)> = p
            .iter()
            .filter_map(|p| p.stress.map(|s| (p.sym, s)))
            .collect();
        assert_eq!(vowels, vec![("AO", 1), ("IH", 0)]);
        assert_eq!(syllables("tomorrow"), 3);
        assert_eq!(syllables("light,"), 1);
        assert!(lookup("zzqx").is_none());
    }

    #[test]
    fn an_unknown_word_still_counts_and_rhymes() {
        let (p, known) = pronounce("blorptastic");
        assert!(!known);
        assert_eq!(p.iter().filter(|p| p.vowel()).count(), 3);
        assert_eq!(syllables("snake"), 1);
    }
}
