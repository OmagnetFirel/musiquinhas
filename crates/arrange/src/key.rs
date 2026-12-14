//! Key finding: Krumhansl–Kessler profile correlation per bar window, smoothed by a Viterbi
//! over the 24 keys (changing key has a cost, so short chromatic passages do not modulate).

use musiquinhas_core::harmony::Key;

const MAJOR: [f32; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR: [f32; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

/// Cost of a modulation between consecutive bars (correlations are in −1..1).
const CHANGE: f32 = 0.6;
/// Bars on each side of the analysed bar.
const WINDOW: usize = 2;

/// Key index: tonic + 12 for minor.
pub fn index(k: Key) -> usize {
    usize::from(k.tonic % 12) + if k.minor { 12 } else { 0 }
}

pub fn from_index(i: usize) -> Key {
    Key {
        tonic: (i % 12) as u8,
        minor: i >= 12,
    }
}

/// The 24 profiles rotated, zero-mean and unit-norm, so a correlation is one dot product.
fn profiles() -> &'static [[f32; 12]; 24] {
    static P: std::sync::OnceLock<[[f32; 12]; 24]> = std::sync::OnceLock::new();
    P.get_or_init(build_profiles)
}

fn build_profiles() -> [[f32; 12]; 24] {
    let mut out = [[0.0; 12]; 24];
    for (m, base) in [MAJOR, MINOR].iter().enumerate() {
        let mean = base.iter().sum::<f32>() / 12.0;
        let norm = base.iter().map(|v| (v - mean).powi(2)).sum::<f32>().sqrt();
        for tonic in 0..12 {
            for pc in 0..12 {
                out[m * 12 + tonic][pc] = (base[(pc + 12 - tonic) % 12] - mean) / norm;
            }
        }
    }
    out
}

/// Pearson correlation of a histogram with every key (0 when the histogram is flat).
pub fn correlate(h: &[f32; 12]) -> [f32; 24] {
    let p = profiles();
    let mean = h.iter().sum::<f32>() / 12.0;
    let norm = h.iter().map(|v| (v - mean).powi(2)).sum::<f32>().sqrt();
    let mut out = [0.0; 24];
    if norm < 1e-9 {
        return out;
    }
    for (k, prof) in p.iter().enumerate() {
        out[k] = (0..12).map(|i| (h[i] - mean) * prof[i]).sum::<f32>() / norm;
    }
    out
}

/// The key of every bar. `bars[i]` is the pitch-class histogram of bar `i`; `last_pc` is
/// the final melody note (a light hint for the tonic).
pub fn keys_per_bar(bars: &[[f32; 12]], last_pc: Option<u8>) -> Vec<Key> {
    if bars.is_empty() {
        return Vec::new();
    }
    let mut global = [0.0; 12];
    for b in bars {
        for i in 0..12 {
            global[i] += b[i];
        }
    }
    let g = correlate(&global);
    let n = bars.len();
    let mut scores = vec![[0.0f32; 24]; n];
    for (bi, row) in scores.iter_mut().enumerate() {
        let mut h = [0.0; 12];
        for b in &bars[bi.saturating_sub(WINDOW)..(bi + WINDOW + 1).min(n)] {
            for i in 0..12 {
                h[i] += b[i];
            }
        }
        let c = correlate(&h);
        for k in 0..24 {
            row[k] = c[k] + 0.25 * g[k];
        }
    }
    if let Some(pc) = last_pc {
        for k in 0..24 {
            if k % 12 == usize::from(pc % 12) {
                scores[n - 1][k] += 0.15;
                scores[0][k] += 0.05;
            }
        }
    }
    let states = vec![24; n];
    crate::viterbi::best_path(
        &states,
        |t, j| scores[t][j],
        |_, i, j| if i == j { 0.0 } else { -CHANGE },
    )
    .into_iter()
    .map(from_index)
    .collect()
}

/// Notes of the key's scale as a bit mask (minor: natural + raised 6th/7th).
pub fn scale_mask(k: Key) -> u16 {
    let steps: &[u8] = if k.minor {
        &[0, 2, 3, 5, 7, 8, 9, 10, 11]
    } else {
        &[0, 2, 4, 5, 7, 9, 11]
    };
    steps
        .iter()
        .fold(0u16, |m, s| m | 1 << ((k.tonic + s) % 12))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hist(pcs: &[(u8, f32)]) -> [f32; 12] {
        let mut h = [0.0; 12];
        for &(pc, w) in pcs {
            h[usize::from(pc)] += w;
        }
        h
    }

    #[test]
    fn finds_major_and_minor_keys() {
        let c = hist(&[
            (0, 3.0),
            (2, 1.0),
            (4, 2.0),
            (5, 1.0),
            (7, 2.5),
            (9, 1.0),
            (11, 1.0),
        ]);
        let k = from_index(argmax(&correlate(&c)));
        assert_eq!((k.tonic, k.minor), (0, false));
        let am = hist(&[
            (9, 3.0),
            (11, 1.0),
            (0, 2.0),
            (2, 1.0),
            (4, 2.5),
            (5, 1.0),
            (8, 1.0),
        ]);
        let k = from_index(argmax(&correlate(&am)));
        assert_eq!((k.tonic, k.minor), (9, true));
    }

    #[test]
    fn modulation_needs_several_bars() {
        let c = hist(&[(0, 3.0), (4, 2.0), (7, 2.5), (5, 1.0), (2, 1.0), (11, 1.0)]);
        let g = hist(&[(7, 3.0), (11, 2.0), (2, 2.5), (0, 1.0), (9, 1.0), (6, 1.5)]);
        let mut bars = vec![c; 8];
        bars[3] = g; // one bar: no modulation
        let keys = keys_per_bar(&bars, Some(0));
        assert!(keys.iter().all(|k| k.tonic == 0 && !k.minor), "{keys:?}");
        let mut bars = vec![c; 6];
        bars.extend(vec![g; 8]);
        let keys = keys_per_bar(&bars, Some(7));
        assert_eq!(keys[0].tonic, 0);
        assert_eq!(keys[13].tonic, 7);
    }

    fn argmax(v: &[f32; 24]) -> usize {
        (0..24).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap()
    }
}
