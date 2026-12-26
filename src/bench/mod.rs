//! `--bench-seek <file>`: measures seek latency in the real window. A development tool; it never runs otherwise.
//!
//! What the numbers mean:
//! - A measurement ends when the GL render of the first frame after the seek's `PlaybackRestart` has completed
//!   (after mpv's `render()` returned), not when the compositor swapped it onto the display.
//! - Audio resume is the first `audio-pts` sample near the target. Audio that played before the resume (old
//!   position) is not counted; only old audio coming back after the resume counts as stale.
//! - Each jump size and direction has 5 repetitions, so the p95 of a row equals its maximum.
//! - Verdict: a clip with a median keyframe gap of 9 s or more (one keyframe every 10 s) is judged on the pooled
//!   median of all its seeks, whose targets are spread evenly through the keyframe interval, and also on the median
//!   of the deepest third of the interval (a deep target needs the most decoding); there is no p95 limit. Every other
//!   clip, including an 8.3 s GOP, is judged on the median of each jump row. With an audio track, the median time
//!   until audio is at the new position must stay within the same limit, with no stale audio and no seek without an
//!   audio resume.
//! - The limit applies to the median (150 ms up to 1080 lines, 350 ms above, or `--bench-limit-ms`). The run
//!   fails (exit code 1) when anything timed out, a jump size has no rows, nothing was checked for exactness, the
//!   file has audio but a seek had no audio resume, or the window never rendered (for example a locked screen).

pub mod audio;
pub mod probe;
pub mod report;
pub mod runner;
pub mod scenario;
pub mod stats;

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct BenchConfig {
  pub file: PathBuf,
  /// `None`: 150 ms for HD, 350 ms for 4K (see `scenario::default_limit_ms`).
  pub limit_ms: Option<f64>,
}

/// Splits the bench flags from the arguments GTK should see; `None` config means a normal start.
pub fn parse_args(args: &[String]) -> Result<(Vec<String>, Option<BenchConfig>), String> {
  let mut rest = Vec::new();
  let mut file = None;
  let mut limit_ms = None;
  let mut iter = args.iter();
  while let Some(arg) = iter.next() {
    match arg.as_str() {
      "--bench-seek" => file = Some(value(&mut iter, arg)?),
      "--bench-limit-ms" => limit_ms = Some(number(&value(&mut iter, arg)?)?),
      _ => rest.push(arg.clone()),
    }
  }
  let config = file.map(|file| BenchConfig {
    file: PathBuf::from(file),
    limit_ms,
  });
  Ok((rest, config))
}

fn value(iter: &mut std::slice::Iter<'_, String>, flag: &str) -> Result<String, String> {
  iter
    .next()
    .cloned()
    .ok_or_else(|| format!("{flag} needs a value"))
}

fn number(text: &str) -> Result<f64, String> {
  text
    .parse::<f64>()
    .ok()
    .filter(|limit| limit.is_finite() && *limit > 0.0)
    .ok_or_else(|| format!("--bench-limit-ms needs a positive number, got {text}"))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
  }

  #[test]
  fn normal_start_has_no_config() {
    let (rest, config) = parse_args(&args(&["blockbuster", "a.mkv"])).unwrap();
    assert_eq!(rest, args(&["blockbuster", "a.mkv"]));
    assert_eq!(config, None);
  }

  #[test]
  fn bench_flags_are_removed_from_the_rest() {
    let input = args(&["bb", "--bench-seek", "a.mkv", "--bench-limit-ms", "300"]);
    let (rest, config) = parse_args(&input).unwrap();
    assert_eq!(rest, args(&["bb"]));
    let config = config.unwrap();
    assert_eq!(config.file, PathBuf::from("a.mkv"));
    assert_eq!(config.limit_ms, Some(300.0));
  }

  #[test]
  fn limit_defaults_to_the_resolution() {
    let (_, config) = parse_args(&args(&["bb", "--bench-seek", "a.mkv"])).unwrap();
    assert_eq!(config.unwrap().limit_ms, None);
  }

  #[test]
  fn missing_or_bad_values_are_errors() {
    assert!(parse_args(&args(&["bb", "--bench-seek"])).is_err());
    assert!(parse_args(&args(&["bb", "--bench-limit-ms", "x"])).is_err());
    assert!(parse_args(&args(&["bb", "--bench-limit-ms", "-1"])).is_err());
  }
}
