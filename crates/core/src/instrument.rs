use serde::{Deserialize, Serialize};

/// A playable instrument.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instrument {
    pub name: String,
    /// General MIDI program number (0-based, 0..=127).
    pub gm_program: u8,
    /// Written-to-sounding transposition in semitones (e.g. B♭ clarinet = -2).
    pub transposition: i8,
    /// Lowest sounding MIDI note.
    pub range_low: u8,
    /// Highest sounding MIDI note.
    pub range_high: u8,
}

impl Instrument {
    /// Converts a written pitch into the sounding pitch for this instrument.
    pub fn sounding_pitch(&self, written: u8) -> Option<u8> {
        let p = i16::from(written) + i16::from(self.transposition);
        u8::try_from(p).ok().filter(|p| *p <= 127)
    }

    /// Whether a sounding MIDI pitch falls inside the instrument's range.
    pub fn in_range(&self, sounding: u8) -> bool {
        (self.range_low..=self.range_high).contains(&sounding)
    }

    pub fn piano() -> Self {
        Self {
            name: "Piano".into(),
            gm_program: 0,
            transposition: 0,
            range_low: 21,
            range_high: 108,
        }
    }

    pub fn clarinet_bb() -> Self {
        Self {
            name: "Clarinete em Si♭".into(),
            gm_program: 71,
            transposition: -2,
            range_low: 50,
            range_high: 94,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bb_clarinet_sounds_a_major_second_lower() {
        let c = Instrument::clarinet_bb();
        // Written D5 (74) sounds C5 (72).
        assert_eq!(c.sounding_pitch(74), Some(72));
    }

    #[test]
    fn sounding_pitch_rejects_out_of_midi_range() {
        let mut i = Instrument::piano();
        i.transposition = 5;
        assert_eq!(i.sounding_pitch(125), None);
        i.transposition = -5;
        assert_eq!(i.sounding_pitch(2), None);
    }

    #[test]
    fn piano_range_is_88_keys() {
        let p = Instrument::piano();
        assert_eq!(p.range_high - p.range_low + 1, 88);
        assert!(p.in_range(60));
        assert!(!p.in_range(20));
    }
}
