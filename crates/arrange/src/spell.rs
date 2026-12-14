//! Note spelling: a chord root is named from its letter (scale step), so ♭VI in C is A♭ and
//! V/V in F♯ is G♯, never G♯/A♭ by accident.

use musiquinhas_core::harmony::Key;

const LETTERS: [char; 7] = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];
const NATURAL: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const SHARPS: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
const FLATS: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

/// Tonic names as written in key signatures (fewest accidentals).
const MAJOR_TONIC: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];
const MINOR_TONIC: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B",
];

/// Key name: `C`, `F#`, `Am`, `Ebm`.
pub fn key_name(k: Key) -> String {
    let t = usize::from(k.tonic % 12);
    if k.minor {
        format!("{}m", MINOR_TONIC[t])
    } else {
        MAJOR_TONIC[t].to_owned()
    }
}

/// Whether the key signature uses flats.
pub fn flat_key(k: Key) -> bool {
    let t = usize::from(k.tonic % 12);
    let name = if k.minor {
        MINOR_TONIC[t]
    } else {
        MAJOR_TONIC[t]
    };
    name.contains('b') || (name == "F" && !k.minor) || matches!((t, k.minor), (2 | 7 | 0 | 5, true))
}

/// Letter index (0 = C) of a spelled name such as `Eb`.
pub fn letter_of(name: &str) -> usize {
    let c = name.chars().next().unwrap_or('C');
    LETTERS.iter().position(|l| *l == c).unwrap_or(0)
}

/// Names `pc` with the given letter (`letter` 0 = C); falls back to the key's accidentals
/// when that would need a double sharp or flat.
pub fn with_letter(letter: usize, pc: u8, flats: bool) -> String {
    let letter = letter % 7;
    let diff = (i32::from(pc % 12) - i32::from(NATURAL[letter])).rem_euclid(12);
    match diff {
        0 => LETTERS[letter].to_string(),
        1 => format!("{}#", LETTERS[letter]),
        11 => format!("{}b", LETTERS[letter]),
        _ => plain(pc, flats).to_owned(),
    }
}

/// Spelling without letter context.
pub fn plain(pc: u8, flats: bool) -> &'static str {
    let i = usize::from(pc % 12);
    if flats {
        FLATS[i]
    } else {
        SHARPS[i]
    }
}

/// Names the root on scale `step` (0..6) of key `k`.
pub fn degree_root(k: Key, step: u8, pc: u8) -> String {
    let t = usize::from(k.tonic % 12);
    let tonic = if k.minor {
        MINOR_TONIC[t]
    } else {
        MAJOR_TONIC[t]
    };
    with_letter(letter_of(tonic) + usize::from(step), pc, flat_key(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spells_by_degree() {
        let c = Key {
            tonic: 0,
            minor: false,
        };
        assert_eq!(degree_root(c, 5, 8), "Ab");
        assert_eq!(degree_root(c, 6, 10), "Bb");
        assert_eq!(degree_root(c, 1, 1), "Db");
        let fs = Key {
            tonic: 6,
            minor: false,
        };
        assert_eq!(degree_root(fs, 1, 8), "G#");
        let am = Key {
            tonic: 9,
            minor: true,
        };
        assert_eq!(degree_root(am, 6, 8), "G#");
        assert_eq!(
            key_name(Key {
                tonic: 3,
                minor: true
            }),
            "Ebm"
        );
        assert!(flat_key(Key {
            tonic: 5,
            minor: false
        }));
        assert!(flat_key(Key {
            tonic: 2,
            minor: true
        }));
        assert!(!flat_key(Key {
            tonic: 7,
            minor: false
        }));
    }
}
