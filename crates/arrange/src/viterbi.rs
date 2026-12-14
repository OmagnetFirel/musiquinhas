//! Max-sum Viterbi over a trellis with a variable number of states per step. Shared by the
//! key finder, the harmonizer and the instrument shape planner.

/// Best path (state index per step). `states[t]` is the number of states at step `t`;
/// `emit(t, j)` scores state `j` at step `t`; `trans(t, i, j)` scores moving from state `i`
/// at `t - 1` to state `j` at `t`. Scores are added (log domain); higher is better.
///
/// Time `O(Σ states[t-1]·states[t])`, two score rows plus one back-pointer table.
pub fn best_path(
    states: &[usize],
    mut emit: impl FnMut(usize, usize) -> f32,
    mut trans: impl FnMut(usize, usize, usize) -> f32,
) -> Vec<usize> {
    let steps = states.len();
    if steps == 0 || states.contains(&0) {
        return Vec::new();
    }
    let mut offsets = Vec::with_capacity(steps + 1);
    let mut total = 0;
    for &n in states {
        offsets.push(total);
        total += n;
    }
    let mut back = vec![0u32; total];
    let mut prev: Vec<f32> = (0..states[0]).map(|j| emit(0, j)).collect();
    let mut cur: Vec<f32> = Vec::new();
    for t in 1..steps {
        cur.clear();
        let row = offsets[t];
        for j in 0..states[t] {
            let mut best = f32::NEG_INFINITY;
            let mut arg = 0u32;
            for (i, &p) in prev.iter().enumerate() {
                let s = p + trans(t, i, j);
                if s > best {
                    best = s;
                    arg = i as u32;
                }
            }
            back[row + j] = arg;
            cur.push(best + emit(t, j));
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    let mut j = prev
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(i, _)| i);
    let mut path = vec![0; steps];
    for t in (0..steps).rev() {
        path[t] = j;
        if t > 0 {
            j = back[offsets[t] + j] as usize;
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trades_emission_against_transition() {
        // Two states; state 1 is better at step 1 alone, but switching costs too much.
        let emit = [[1.0, 0.0], [0.0, 0.5], [1.0, 0.0]];
        let path = best_path(
            &[2, 2, 2],
            |t, j| emit[t][j],
            |_, i, j| if i == j { 0.0 } else { -1.0 },
        );
        assert_eq!(path, vec![0, 0, 0]);
        let path = best_path(&[2, 2, 2], |t, j| emit[t][j], |_, _, _| 0.0);
        assert_eq!(path, vec![0, 1, 0]);
    }

    #[test]
    fn handles_ragged_trellis() {
        let path = best_path(&[1, 3, 2], |t, j| (t * 10 + j) as f32, |_, _, _| 0.0);
        assert_eq!(path, vec![0, 2, 1]);
        assert!(best_path(&[], |_, _| 0.0, |_, _, _| 0.0).is_empty());
    }
}
