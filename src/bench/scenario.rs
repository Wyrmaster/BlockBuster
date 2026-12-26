/// AC-1.1 for HD, AC-1.2 for 4K (taller than 1080 lines); also the limit for the audio resume time (AC-1.7).
pub const HD_LIMIT_MS: f64 = 150.0;
pub const UHD_LIMIT_MS: f64 = 350.0;

pub fn default_limit_ms(height: f64) -> f64 {
  if height > 1080.0 {
    UHD_LIMIT_MS
  } else {
    HD_LIMIT_MS
  }
}

pub const SIZES: [f64; 3] = [5.0, 30.0, 60.0];
pub const REPS: usize = 5;
/// Keeps starts and targets away from the very beginning and end of the file.
const MARGIN: f64 = 2.0;
const START_FRACTIONS: [f64; REPS] = [0.15, 0.3, 0.5, 0.7, 0.85];
/// Moves starts off the grid of keyframes (multiples of 1 s or 10 s) so jumps cross GOP boundaries mid-way.
const JITTER: f64 = 0.137;

/// How many keyframes get their neighbourhood tested, spread over the file.
const KEYFRAME_SAMPLES: usize = 6;
/// Offsets from a keyframe, in frames: four just before it, one just after.
const KEYFRAME_OFFSETS: [f64; 5] = [-2.0, -1.5, -1.0, -0.5, 0.5];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
  pub start: f64,
  pub delta: f64,
}

impl Step {
  pub fn target(&self) -> f64 {
    self.start + self.delta
  }
}

/// Every size forward and backward, `reps` times each, with starts spread over the file.
/// A jump that does not fit into the file is left out.
pub fn steps(duration: f64, sizes: &[f64], reps: usize) -> Vec<Step> {
  let deltas = sizes.iter().flat_map(|size| [*size, -*size]);
  deltas
    .flat_map(|delta| (0..reps).filter_map(move |rep| step(duration, delta, rep)))
    .collect()
}

fn step(duration: f64, delta: f64, rep: usize) -> Option<Step> {
  let low = MARGIN + (-delta).max(0.0);
  let high = duration - MARGIN - delta.max(0.0);
  if high <= low {
    return None;
  }
  let fraction = START_FRACTIONS[rep % START_FRACTIONS.len()];
  let start = (low + (high - low) * fraction + JITTER * rep as f64).min(high);
  Some(Step { start, delta })
}

/// Keyframe times from `ffprobe -show_entries packet=pts_time,flags -of csv=p=0` lines (`12.000000,K__`).
pub fn parse_keyframes(csv: &str) -> Vec<f64> {
  let mut times: Vec<f64> = csv
    .lines()
    .filter_map(|line| line.split_once(','))
    .filter(|(_, flags)| flags.starts_with('K'))
    .filter_map(|(time, _)| time.trim().parse::<f64>().ok())
    .collect();
  times.sort_by(f64::total_cmp);
  times
}

/// A clip whose median gap between keyframes is at least this long (one keyframe every 10 s) is judged on the
/// pooled median of all its seeks, see `report::latency_sound`: the cost of a seek grows with the distance of its
/// target from the keyframe before it. A normal GOP (8.3 s and shorter) keeps the per-row rule.
pub const SPARSE_MIN_INTERVAL: f64 = 9.0;

/// Median gap between keyframes, `None` with fewer than two.
pub fn keyframe_interval(keyframes: &[f64]) -> Option<f64> {
  let mut gaps: Vec<f64> = keyframes.windows(2).map(|pair| pair[1] - pair[0]).collect();
  gaps.sort_by(f64::total_cmp);
  gaps.get(gaps.len() / 2).copied()
}

pub fn is_sparse(keyframes: &[f64]) -> bool {
  keyframe_interval(keyframes).is_some_and(|interval| interval >= SPARSE_MIN_INTERVAL)
}

/// Distance after the previous keyframe for sample `rep` of jump row `row`: spreads `rows * reps` samples evenly
/// from 0.5 s to `interval - 0.5` s, and gives every row `reps` different depths.
pub fn depth_for(row: usize, rep: usize, rows: usize, reps: usize, interval: f64) -> f64 {
  let total = rows * reps;
  if total < 2 {
    return interval / 2.0;
  }
  let index = (rep * rows + row) as f64;
  0.5 + index * (interval - 1.0) / (total - 1) as f64
}

/// Steps for a sparse-keyframe clip: like `steps`, but every target lies at an evenly spread distance after a
/// keyframe, so the verdict does not depend on which jumps happen to land deep in a keyframe interval.
pub fn sparse_steps(keyframes: &[f64], duration: f64, sizes: &[f64], reps: usize) -> Vec<Step> {
  let Some(interval) = keyframe_interval(keyframes) else {
    return Vec::new();
  };
  let deltas: Vec<f64> = sizes.iter().flat_map(|size| [*size, -*size]).collect();
  let rows = deltas.len();
  deltas
    .iter()
    .enumerate()
    .flat_map(|(row, delta)| {
      (0..reps).filter_map(move |rep| {
        let depth = depth_for(row, rep, rows, reps, interval);
        sparse_step(keyframes, duration, *delta, rep, depth)
      })
    })
    .collect()
}

fn sparse_step(
  keyframes: &[f64],
  duration: f64,
  delta: f64,
  rep: usize,
  depth: f64,
) -> Option<Step> {
  let low = MARGIN + delta.max(0.0);
  let high = duration - MARGIN + delta.min(0.0);
  if high <= low {
    return None;
  }
  let wanted = low + (high - low) * START_FRACTIONS[rep % START_FRACTIONS.len()];
  let keyframe = keyframes
    .iter()
    .copied()
    .take_while(|time| *time + depth <= wanted)
    .last()?;
  let target = keyframe + depth;
  (low..=high).contains(&target).then_some(Step {
    start: target - delta,
    delta,
  })
}

/// Seconds from the last keyframe at or before `time` to `time`; `None` before the first keyframe.
pub fn since_keyframe(keyframes: &[f64], time: f64) -> Option<f64> {
  keyframes
    .iter()
    .copied()
    .take_while(|keyframe| *keyframe <= time)
    .last()
    .map(|keyframe| time - keyframe)
}

/// Targets right around keyframes: where a seek can wrongly land on the keyframe itself or on the one before.
/// Takes up to `KEYFRAME_SAMPLES` keyframes spread over the file, away from its first and last seconds.
pub fn keyframe_targets(keyframes: &[f64], frame: f64, duration: f64) -> Vec<f64> {
  let usable: Vec<f64> = keyframes
    .iter()
    .copied()
    .filter(|time| *time >= MARGIN && *time <= duration - MARGIN)
    .collect();
  let count = usable.len().min(KEYFRAME_SAMPLES);
  (0..count)
    .map(|index| usable[index * usable.len() / count])
    .flat_map(|time| KEYFRAME_OFFSETS.map(|offset| time + offset * frame))
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn covers_every_size_and_direction() {
    let all = steps(180.0, &SIZES, REPS);
    assert_eq!(all.len(), 3 * 2 * REPS);
    for size in SIZES {
      for sign in [1.0, -1.0] {
        let count = all.iter().filter(|s| s.delta == sign * size).count();
        assert_eq!(count, REPS);
      }
    }
  }

  #[test]
  fn start_and_target_stay_inside_the_file() {
    for step in steps(180.0, &SIZES, REPS) {
      assert!(step.start >= MARGIN && step.start <= 180.0 - MARGIN);
      assert!(step.target() >= MARGIN && step.target() <= 180.0 - MARGIN);
    }
  }

  #[test]
  fn starts_are_varied_and_off_the_second_grid() {
    let all = steps(180.0, &[30.0], REPS);
    let mut starts: Vec<f64> = all.iter().map(|s| s.start).collect();
    starts.sort_by(f64::total_cmp);
    starts.dedup();
    assert!(starts.len() >= REPS);
    assert!(all.iter().any(|s| s.start.fract() > 0.01));
  }

  #[test]
  fn middle_start_allows_back_jumps() {
    let all = steps(180.0, &[60.0], REPS);
    assert!(all.iter().any(|s| s.delta < 0.0 && s.start > 60.0));
  }

  #[test]
  fn jumps_longer_than_the_file_are_dropped() {
    assert!(steps(40.0, &[60.0], REPS).is_empty());
    assert_eq!(steps(40.0, &[5.0, 60.0], 2).len(), 4);
  }

  #[test]
  fn parses_keyframes_from_ffprobe_lines() {
    let csv = "0.000000,K__\n0.033000,___\n4.000000,K_\nbad\n,K\n2.000000,K__\n";
    assert_eq!(parse_keyframes(csv), vec![0.0, 2.0, 4.0]);
  }

  #[test]
  fn keyframe_targets_surround_each_sampled_keyframe() {
    let keyframes: Vec<f64> = (0..45).map(|index| f64::from(index) * 4.0).collect();
    let targets = keyframe_targets(&keyframes, 0.04, 180.0);
    assert_eq!(targets.len(), KEYFRAME_SAMPLES * KEYFRAME_OFFSETS.len());
    let first = targets[0];
    assert!((first - (4.0 - 2.0 * 0.04)).abs() < 1e-9);
    assert!(targets.iter().all(|t| *t > MARGIN - 0.1 && *t < 180.0));
    assert!(targets.iter().any(|t| (t - 4.0 - 0.02).abs() < 1e-9));
  }

  #[test]
  fn distance_to_the_previous_keyframe() {
    let keyframes = [0.0, 10.0, 20.0];
    assert_eq!(since_keyframe(&keyframes, 14.5), Some(4.5));
    assert_eq!(since_keyframe(&keyframes, 10.0), Some(0.0));
    assert_eq!(since_keyframe(&keyframes, -1.0), None);
    assert_eq!(since_keyframe(&[], 5.0), None);
  }

  fn grid(duration: f64, interval: f64) -> Vec<f64> {
    (0..)
      .map(|index| f64::from(index) * interval)
      .take_while(|time| *time < duration)
      .collect()
  }

  #[test]
  fn sparse_clips_are_recognised_by_the_median_gap() {
    assert!(is_sparse(&grid(180.0, 10.0)));
    assert!(!is_sparse(&grid(180.0, 8.3)));
    assert!(!is_sparse(&grid(180.0, 4.0)));
    assert!(!is_sparse(&grid(180.0, 2.0)));
    assert!(!is_sparse(&[0.0]));
    assert_eq!(keyframe_interval(&[0.0, 10.0, 20.0, 31.0]), Some(10.0));
  }

  #[test]
  fn depths_cover_the_interval_evenly_and_differ_within_a_row() {
    let (rows, reps) = (6, 5);
    let mut all: Vec<f64> = (0..rows)
      .flat_map(|row| (0..reps).map(move |rep| depth_for(row, rep, rows, reps, 10.0)))
      .collect();
    all.sort_by(f64::total_cmp);
    assert!((all[0] - 0.5).abs() < 1e-9 && (all[29] - 9.5).abs() < 1e-9);
    assert!(all
      .windows(2)
      .all(|pair| (pair[1] - pair[0] - 9.0 / 29.0).abs() < 1e-9));
    let row: Vec<f64> = (0..reps)
      .map(|rep| depth_for(2, rep, rows, reps, 10.0))
      .collect();
    assert!(row.windows(2).all(|pair| pair[1] > pair[0] + 1.0));
  }

  #[test]
  fn sparse_steps_land_at_the_planned_depth_after_a_keyframe() {
    let keyframes = grid(180.0, 10.0);
    let steps = sparse_steps(&keyframes, 180.0, &[5.0, 30.0, 60.0], 5);
    assert_eq!(steps.len(), 30);
    let mut depths: Vec<f64> = steps
      .iter()
      .map(|step| since_keyframe(&keyframes, step.target()).unwrap())
      .collect();
    depths.sort_by(f64::total_cmp);
    assert!(depths[0] >= 0.5 - 1e-6 && depths[29] <= 9.5 + 1e-6);
    assert!(depths.iter().filter(|depth| **depth < 3.4).count() >= 8);
    assert!(depths.iter().filter(|depth| **depth > 6.6).count() >= 8);
    for step in &steps {
      assert!(step.start >= MARGIN && step.start <= 180.0 - MARGIN);
      assert!(step.target() >= MARGIN && step.target() <= 180.0 - MARGIN);
    }
  }

  #[test]
  fn no_keyframes_give_no_sparse_steps() {
    assert!(sparse_steps(&[], 180.0, &[5.0], 5).is_empty());
  }

  #[test]
  fn no_keyframes_give_no_targets() {
    assert!(keyframe_targets(&[], 0.04, 180.0).is_empty());
    assert!(keyframe_targets(&[0.0], 0.04, 180.0).is_empty());
  }

  #[test]
  fn limit_is_150_up_to_1080_lines_and_350_above() {
    assert_eq!(default_limit_ms(1080.0), 150.0);
    assert_eq!(default_limit_ms(1081.0), 350.0);
  }
}
