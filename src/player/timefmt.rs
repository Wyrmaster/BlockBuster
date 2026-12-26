//! Playback time as shown next to the seek bar: `m:ss`, or `h:mm:ss` from one hour on.

/// Negative, infinite and NaN values (mpv has no position yet) show as `0:00`.
pub fn format_time(seconds: f64) -> String {
  let total = if seconds.is_finite() && seconds > 0.0 {
    seconds as u64
  } else {
    0
  };
  let (hours, minutes, secs) = (total / 3600, total / 60 % 60, total % 60);
  if hours > 0 {
    format!("{hours}:{minutes:02}:{secs:02}")
  } else {
    format!("{minutes}:{secs:02}")
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn formats_minutes_and_seconds() {
    assert_eq!(format_time(0.0), "0:00");
    assert_eq!(format_time(5.9), "0:05");
    assert_eq!(format_time(65.0), "1:05");
    assert_eq!(format_time(3599.9), "59:59");
  }

  #[test]
  fn adds_hours_from_one_hour() {
    assert_eq!(format_time(3600.0), "1:00:00");
    assert_eq!(format_time(3723.0), "1:02:03");
    assert_eq!(format_time(36000.0), "10:00:00");
  }

  #[test]
  fn invalid_values_show_zero() {
    assert_eq!(format_time(-3.0), "0:00");
    assert_eq!(format_time(f64::NAN), "0:00");
    assert_eq!(format_time(f64::INFINITY), "0:00");
  }
}
