#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Summary {
  pub count: usize,
  pub min: f64,
  pub median: f64,
  pub p95: f64,
  pub max: f64,
}

/// Nearest-rank percentile of an ascending slice, `fraction` in 0..=1.
fn percentile(sorted: &[f64], fraction: f64) -> f64 {
  let rank = (fraction * sorted.len() as f64).ceil() as usize;
  sorted[rank.clamp(1, sorted.len()) - 1]
}

fn median(sorted: &[f64]) -> f64 {
  let middle = sorted.len() / 2;
  if sorted.len() % 2 == 0 {
    (sorted[middle - 1] + sorted[middle]) / 2.0
  } else {
    sorted[middle]
  }
}

pub fn summarize(values: &[f64]) -> Option<Summary> {
  if values.is_empty() {
    return None;
  }
  let mut sorted = values.to_vec();
  sorted.sort_by(f64::total_cmp);
  Some(Summary {
    count: sorted.len(),
    min: sorted[0],
    median: median(&sorted),
    p95: percentile(&sorted, 0.95),
    max: sorted[sorted.len() - 1],
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn empty_has_no_summary() {
    assert_eq!(summarize(&[]), None);
  }

  #[test]
  fn single_value() {
    let summary = summarize(&[7.0]).unwrap();
    assert_eq!(summary.count, 1);
    assert_eq!(
      (summary.min, summary.median, summary.p95, summary.max),
      (7.0, 7.0, 7.0, 7.0)
    );
  }

  #[test]
  fn odd_count_takes_the_middle() {
    let summary = summarize(&[5.0, 1.0, 3.0]).unwrap();
    assert_eq!(summary.median, 3.0);
    assert_eq!(summary.min, 1.0);
    assert_eq!(summary.max, 5.0);
  }

  #[test]
  fn even_count_averages_the_middle_two() {
    assert_eq!(summarize(&[4.0, 1.0, 2.0, 3.0]).unwrap().median, 2.5);
  }

  #[test]
  fn p95_is_nearest_rank() {
    let values: Vec<f64> = (1..=20).map(f64::from).collect();
    assert_eq!(summarize(&values).unwrap().p95, 19.0);
    let five = [10.0, 20.0, 30.0, 40.0, 50.0];
    assert_eq!(summarize(&five).unwrap().p95, 50.0);
  }
}
