//! Audio check from `audio-pts` samples taken while a seek runs.

/// How far `audio-pts` may sit before the target (output latency) and ahead of real time.
const TOLERANCE: f64 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
  pub elapsed_ms: f64,
  pub pts: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AudioOutcome {
  /// Milliseconds from the seek command until `audio-pts` first showed the new position.
  pub resume_ms: Option<f64>,
  /// Samples after the resume that were not at the new position (old audio coming back).
  pub stale: usize,
}

fn near_target(sample: &Sample, target: f64) -> bool {
  let ahead = sample.elapsed_ms / 1000.0 + TOLERANCE;
  sample.pts >= target - TOLERANCE && sample.pts <= target + ahead
}

pub fn analyze(samples: &[Sample], target: f64) -> AudioOutcome {
  let Some(first) = samples
    .iter()
    .position(|sample| near_target(sample, target))
  else {
    return AudioOutcome::default();
  };
  let stale = samples[first..]
    .iter()
    .filter(|sample| !near_target(sample, target))
    .count();
  AudioOutcome {
    resume_ms: Some(samples[first].elapsed_ms),
    stale,
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn sample(elapsed_ms: f64, pts: f64) -> Sample {
    Sample { elapsed_ms, pts }
  }

  #[test]
  fn resume_is_the_first_sample_at_the_target() {
    let samples = [
      sample(5.0, 10.0),
      sample(60.0, 10.1),
      sample(90.0, 45.0),
      sample(95.0, 45.01),
    ];
    let outcome = analyze(&samples, 45.0);
    assert_eq!(outcome.resume_ms, Some(90.0));
    assert_eq!(outcome.stale, 0);
  }

  #[test]
  fn old_audio_after_the_resume_is_counted() {
    let samples = [sample(50.0, 45.0), sample(60.0, 10.5), sample(70.0, 45.02)];
    assert_eq!(analyze(&samples, 45.0).stale, 1);
  }

  #[test]
  fn never_resuming_is_reported() {
    let samples = [sample(5.0, 10.0), sample(10.0, 10.01)];
    assert_eq!(analyze(&samples, 45.0), AudioOutcome::default());
  }
}
