//! Tempo/tick conversions. Pure functions, safe to call from the audio thread.

/// Playback speed bounds (25%..=200%), as required by the player.
pub const MIN_SPEED: f64 = 0.25;
pub const MAX_SPEED: f64 = 2.0;

/// Clamps a playback speed multiplier into the supported range.
pub fn clamp_speed(speed: f64) -> f64 {
    if speed.is_nan() {
        return 1.0;
    }
    speed.clamp(MIN_SPEED, MAX_SPEED)
}

/// Seconds elapsed for `ticks` at `bpm` (quarter notes) with `ppq` ticks per
/// quarter, scaled by playback `speed`. Changing speed never changes pitch:
/// we resynthesize from MIDI, we do not time-stretch audio.
pub fn ticks_to_seconds(ticks: u64, ppq: u32, bpm: f64, speed: f64) -> f64 {
    let quarters = ticks as f64 / f64::from(ppq);
    quarters * 60.0 / (bpm * clamp_speed(speed))
}

/// Inverse of [`ticks_to_seconds`].
pub fn seconds_to_ticks(seconds: f64, ppq: u32, bpm: f64, speed: f64) -> u64 {
    let quarters = seconds * bpm * clamp_speed(speed) / 60.0;
    (quarters * f64::from(ppq)).round().max(0.0) as u64
}

/// Tick positions of metronome clicks for one measure of `beats` beats whose
/// unit is `beat_unit` (4 = quarter, 8 = eighth). Compound meters (6/8, 9/8,
/// 12/8) click on the dotted-quarter pulse.
pub fn metronome_clicks(beats: u8, beat_unit: u8, ppq: u32) -> Vec<u64> {
    let unit_ticks = u64::from(ppq) * 4 / u64::from(beat_unit.max(1));
    let compound = beat_unit == 8 && beats % 3 == 0 && beats > 3;
    let (pulses, pulse_ticks) = if compound {
        (beats / 3, unit_ticks * 3)
    } else {
        (beats, unit_ticks)
    };
    (0..u64::from(pulses)).map(|i| i * pulse_ticks).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_quarter_at_60_bpm_is_one_second() {
        assert!((ticks_to_seconds(480, 480, 60.0, 1.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn half_speed_doubles_duration() {
        let normal = ticks_to_seconds(960, 480, 115.0, 1.0);
        let half = ticks_to_seconds(960, 480, 115.0, 0.5);
        assert!((half - normal * 2.0).abs() < 1e-9);
    }

    #[test]
    fn speed_is_clamped() {
        assert_eq!(clamp_speed(0.1), MIN_SPEED);
        assert_eq!(clamp_speed(5.0), MAX_SPEED);
        assert_eq!(clamp_speed(f64::NAN), 1.0);
    }

    #[test]
    fn roundtrip_ticks_seconds() {
        let s = ticks_to_seconds(12_345, 480, 140.0, 1.3);
        assert_eq!(seconds_to_ticks(s, 480, 140.0, 1.3), 12_345);
    }

    #[test]
    fn metronome_simple_and_compound_meters() {
        assert_eq!(metronome_clicks(4, 4, 480), vec![0, 480, 960, 1440]);
        assert_eq!(metronome_clicks(3, 4, 480), vec![0, 480, 960]);
        // 12/8 => 4 dotted-quarter pulses of 720 ticks.
        assert_eq!(metronome_clicks(12, 8, 480), vec![0, 720, 1440, 2160]);
        // 5/4 stays simple.
        assert_eq!(metronome_clicks(5, 4, 480).len(), 5);
    }
}
