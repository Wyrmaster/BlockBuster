use super::audio::AudioOutcome;
use super::stats::{summarize, Summary};

#[derive(Debug, Clone, Copy)]
pub struct Record {
  pub delta: f64,
  pub latency_ms: f64,
  /// `time-pos` of the rendered frame minus the expected target, in seconds.
  pub drift: Option<f64>,
  /// Seconds the target lies after the keyframe before it, when the keyframes are known.
  pub depth: Option<f64>,
  pub audio: AudioOutcome,
}

#[derive(Debug, Default)]
pub struct Results {
  pub records: Vec<Record>,
  pub timeouts: usize,
}

pub struct GroupRow {
  pub delta: f64,
  pub summary: Summary,
}

pub fn group_rows(records: &[Record], sizes: &[f64]) -> Vec<GroupRow> {
  let deltas = sizes.iter().flat_map(|size| [*size, -*size]);
  deltas
    .filter_map(|delta| {
      let values: Vec<f64> = records
        .iter()
        .filter(|record| record.delta == delta)
        .map(|record| record.latency_ms)
        .collect();
      summarize(&values).map(|summary| GroupRow { delta, summary })
    })
    .collect()
}

pub fn over_limit(rows: &[GroupRow], limit_ms: f64) -> Vec<&GroupRow> {
  rows
    .iter()
    .filter(|row| row.summary.median > limit_ms)
    .collect()
}

pub fn print_table(rows: &[GroupRow], limit_ms: f64, flag_rows: bool) {
  let judged = if flag_rows {
    "limit on each row's median"
  } else {
    "rows for information, see the pooled verdict"
  };
  println!("jump      n     min  median     p95     max   (ms, limit {limit_ms}: {judged})");
  for row in rows {
    let s = &row.summary;
    let flag = if flag_rows && s.median > limit_ms {
      "  OVER"
    } else {
      ""
    };
    println!(
      "{:+5.0} s  {:3}  {:6.1}  {:6.1}  {:6.1}  {:6.1}{flag}",
      row.delta, s.count, s.min, s.median, s.p95, s.max
    );
  }
}

/// AC-1.7: with an audio track every seek must have resumed audio, none with old audio coming back, and the median
/// resume time must stay within the video limit. Without an audio track there is nothing to check.
pub fn audio_within_limit(records: &[Record], limit_ms: f64, has_audio: bool) -> bool {
  if !has_audio {
    return true;
  }
  let resumes: Vec<f64> = records.iter().filter_map(|r| r.audio.resume_ms).collect();
  let stale: usize = records.iter().map(|record| record.audio.stale).sum();
  resumes.len() == records.len()
    && stale == 0
    && summarize(&resumes).is_some_and(|s| s.median <= limit_ms)
}

/// Median over all records.
pub fn pooled_median(records: &[Record]) -> Option<f64> {
  let values: Vec<f64> = records.iter().map(|record| record.latency_ms).collect();
  summarize(&values).map(|summary| summary.median)
}

/// Sparse clips: the pooled median and the median of the deepest third of the keyframe interval must both stay
/// within the limit, so slow deep targets cannot hide in the pool. There is no limit on p95.
fn sparse_within(records: &[Record], interval: f64, limit_ms: f64) -> bool {
  let deep = depth_bands(records, interval)
    .pop()
    .and_then(|band| band.summary);
  pooled_median(records).is_some_and(|median| median <= limit_ms)
    && deep.is_some_and(|summary| summary.median <= limit_ms)
}

/// The latency half of the verdict. Fails when there is nothing to judge: no records, a jump size without rows,
/// or a seek that timed out. A clip with keyframes about 10 s apart (9 s or more) (`sparse`) is judged on the pooled median of
/// all its seeks, whose targets are spread evenly through the keyframe interval; any other clip on the median of
/// every jump row.
pub fn latency_sound(
  records: &[Record],
  timeouts: usize,
  sizes: &[f64],
  limit_ms: f64,
  (has_audio, sparse_interval): (bool, Option<f64>),
) -> bool {
  let rows = group_rows(records, sizes);
  let within = match sparse_interval {
    Some(interval) => sparse_within(records, interval, limit_ms),
    None => over_limit(&rows, limit_ms).is_empty(),
  };
  !records.is_empty()
    && rows.len() == sizes.len() * 2
    && timeouts == 0
    && within
    && audio_within_limit(records, limit_ms, has_audio)
}

pub struct DepthBand {
  pub name: &'static str,
  pub from: f64,
  pub to: f64,
  pub summary: Option<Summary>,
}

/// Latency of the shallow, middle and deep third of the keyframe interval, to show what the distance of a target
/// from the keyframe before it costs.
pub fn depth_bands(records: &[Record], interval: f64) -> Vec<DepthBand> {
  let third = interval / 3.0;
  let bounds = [
    ("shallow", 0.0, third),
    ("middle", third, 2.0 * third),
    ("deep", 2.0 * third, interval),
  ];
  bounds
    .into_iter()
    .map(|(name, from, to)| {
      let values: Vec<f64> = records
        .iter()
        .filter(|record| {
          record
            .depth
            .is_some_and(|depth| depth >= from && depth < to)
        })
        .map(|record| record.latency_ms)
        .collect();
      DepthBand {
        name,
        from,
        to,
        summary: summarize(&values),
      }
    })
    .collect()
}

pub fn print_depth_bands(records: &[Record], interval: f64) {
  for band in depth_bands(records, interval) {
    if let Some(s) = band.summary {
      println!(
        "  {:7} (target {:.1}-{:.1} s after a keyframe): n {:2} median {:6.1} p95 {:6.1} max {:6.1} ms",
        band.name, band.from, band.to, s.count, s.median, s.p95, s.max
      );
    }
  }
}

pub fn print_audio(records: &[Record], limit_ms: f64) {
  let resumes: Vec<f64> = records.iter().filter_map(|r| r.audio.resume_ms).collect();
  let stale: usize = records.iter().map(|record| record.audio.stale).sum();
  match summarize(&resumes) {
    Some(s) => println!(
      "audio-pts at new position after (ms): n {} min {:.1} median {:.1} p95 {:.1} max {:.1} (median limit {limit_ms}); stale samples after resume: {stale}",
      s.count, s.min, s.median, s.p95, s.max
    ),
    None => println!("audio: no audio-pts samples"),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn record(delta: f64, latency_ms: f64) -> Record {
    Record {
      delta,
      latency_ms,
      drift: None,
      depth: None,
      audio: AudioOutcome::default(),
    }
  }

  fn audio_record(resume_ms: Option<f64>, stale: usize) -> Record {
    let mut record = record(5.0, 1.0);
    record.audio = AudioOutcome { resume_ms, stale };
    record
  }

  #[test]
  fn audio_limit_uses_the_median() {
    let records = [10.0, 20.0, 500.0].map(|ms| audio_record(Some(ms), 0));
    assert!(audio_within_limit(&records, 150.0, true));
    assert!(!audio_within_limit(&records, 15.0, true));
  }

  #[test]
  fn audio_fails_on_stale_samples_or_a_seek_without_resume() {
    let stale = [audio_record(Some(10.0), 1), audio_record(Some(10.0), 0)];
    assert!(!audio_within_limit(&stale, 150.0, true));
    let missing = [audio_record(None, 0), audio_record(Some(10.0), 0)];
    assert!(!audio_within_limit(&missing, 150.0, true));
  }

  #[test]
  fn no_audio_track_means_nothing_to_check_but_a_track_without_records_fails() {
    assert!(audio_within_limit(&[audio_record(None, 0)], 150.0, false));
    assert!(!audio_within_limit(&[], 150.0, true));
  }

  #[test]
  fn nothing_measured_is_not_a_pass() {
    assert!(!latency_sound(&[], 30, &[5.0, 30.0], 150.0, (true, None)));
    assert!(!latency_sound(&[], 0, &[5.0, 30.0], 150.0, (false, None)));
  }

  #[test]
  fn every_jump_size_and_direction_needs_rows() {
    let sizes = [5.0, 30.0];
    let all: Vec<Record> = sizes
      .iter()
      .flat_map(|size| [*size, -*size])
      .map(|delta| record(delta, 20.0))
      .collect();
    assert!(latency_sound(&all, 0, &sizes, 150.0, (false, None)));
    assert!(!latency_sound(&all[1..], 0, &sizes, 150.0, (false, None)));
    assert!(!latency_sound(&all, 1, &sizes, 150.0, (false, None)));
  }

  #[test]
  fn groups_by_jump_and_direction() {
    let records = [record(5.0, 10.0), record(5.0, 30.0), record(-5.0, 100.0)];
    let rows = group_rows(&records, &[5.0, 30.0]);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].delta, 5.0);
    assert_eq!(rows[0].summary.median, 20.0);
    assert_eq!(rows[1].delta, -5.0);
  }

  #[test]
  fn over_limit_looks_at_the_median() {
    let records = [record(5.0, 10.0), record(5.0, 400.0), record(5.0, 20.0)];
    let rows = group_rows(&records, &[5.0]);
    assert!(over_limit(&rows, 150.0).is_empty());
    assert_eq!(over_limit(&rows, 15.0).len(), 1);
  }

  fn spread_records(latencies: &[f64]) -> Vec<Record> {
    let sizes = [5.0, 30.0];
    let deltas: Vec<f64> = sizes.iter().flat_map(|size| [*size, -*size]).collect();
    latencies
      .iter()
      .enumerate()
      .map(|(index, latency)| {
        let mut record = record(deltas[index % deltas.len()], *latency);
        record.depth = Some(0.5 + index as f64);
        record
      })
      .collect()
  }

  #[test]
  fn sparse_clips_are_judged_on_the_pooled_median_not_on_each_row() {
    // The -5 row has only slow samples, but the pool of all 8 is mostly fast.
    let records = spread_records(&[40.0, 300.0, 50.0, 310.0, 45.0, 60.0, 55.0, 70.0]);
    let sizes = [5.0, 30.0];
    assert!(!latency_sound(&records, 0, &sizes, 150.0, (false, None)));
    assert!(latency_sound(
      &records,
      0,
      &sizes,
      150.0,
      (false, Some(9.0))
    ));
  }

  #[test]
  fn slow_deep_targets_cannot_hide_in_a_fast_pool() {
    // Pool median is 55 ms, but the deepest third (depth >= 6 s of 9) has a median of 400 ms.
    let records = spread_records(&[40.0, 45.0, 50.0, 55.0, 60.0, 65.0, 400.0, 410.0]);
    let sizes = [5.0, 30.0];
    assert_eq!(pooled_median(&records), Some(57.5));
    assert!(!latency_sound(
      &records,
      0,
      &sizes,
      150.0,
      (false, Some(9.0))
    ));
    let fast_deep = spread_records(&[40.0, 45.0, 50.0, 55.0, 60.0, 65.0, 100.0, 110.0]);
    assert!(latency_sound(
      &fast_deep,
      0,
      &sizes,
      150.0,
      (false, Some(9.0))
    ));
  }

  #[test]
  fn a_sparse_clip_without_deep_samples_fails() {
    let mut records = spread_records(&[40.0; 8]);
    for record in &mut records {
      record.depth = Some(1.0);
    }
    assert!(!latency_sound(
      &records,
      0,
      &[5.0, 30.0],
      150.0,
      (false, Some(9.0))
    ));
  }

  #[test]
  fn a_slow_pool_fails_a_sparse_clip() {
    let records = spread_records(&[200.0; 8]);
    assert!(!latency_sound(
      &records,
      0,
      &[5.0, 30.0],
      150.0,
      (false, Some(9.0))
    ));
    assert_eq!(pooled_median(&records), Some(200.0));
  }

  #[test]
  fn sparse_clips_still_need_every_row_and_no_timeouts() {
    let records = spread_records(&[40.0; 8]);
    let sizes = [5.0, 30.0];
    assert!(!latency_sound(
      &records[..3],
      0,
      &sizes,
      150.0,
      (false, Some(9.0))
    ));
    assert!(!latency_sound(
      &records,
      1,
      &sizes,
      150.0,
      (false, Some(9.0))
    ));
    assert!(!latency_sound(&[], 0, &sizes, 150.0, (false, Some(9.0))));
  }

  #[test]
  fn depth_bands_split_the_interval_in_thirds() {
    let records = spread_records(&[10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0]);
    let bands = depth_bands(&records, 9.0);
    assert_eq!(bands[0].summary.unwrap().count, 3);
    assert_eq!(bands[1].summary.unwrap().median, 50.0);
    assert_eq!(bands[2].summary.unwrap().max, 90.0);
  }
}
