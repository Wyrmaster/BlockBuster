//! Arithmetic and bookkeeping of the seek-bar preview card, free of GTK so it can be tested.

use crate::player::thumbs_math::bucket_of;

/// The time under the pointer. `left` and `width` describe the track of the seek bar in the same coordinates as
/// `x`. Gives `None` while the duration is unknown or the track has no width; the time is clamped to the video.
pub fn time_at(x: f64, left: f64, width: f64, duration: Option<f64>) -> Option<f64> {
  let duration = duration.filter(|value| value.is_finite() && *value > 0.0)?;
  if !x.is_finite() || width.is_nan() || width <= 0.0 {
    return None;
  }
  Some(((x - left) / width).clamp(0.0, 1.0) * duration)
}

/// Previews come from a second mpv handle that opens the file itself, which is only cheap for a local file; a URL or
/// stream gets none.
pub fn is_local_path(path: &str) -> bool {
  !path.contains("://") || path.starts_with("file://")
}

/// Left edge of the card: centred on the pointer and kept `margin` inside the container. A container that is
/// narrower than the card puts the card at the margin.
pub fn card_left(pointer_x: f64, card_width: f64, container_width: f64, margin: f64) -> f64 {
  let most = (container_width - card_width - margin).max(margin);
  (pointer_x - card_width / 2.0).clamp(margin, most)
}

/// Which preview the card shows and which it is waiting for.
#[derive(Debug, Default)]
pub struct PreviewState {
  /// The bucket of the last request.
  wanted: Option<u32>,
  /// Bucket and frame time of the picture on the card.
  shown: Option<(u32, f64)>,
}

impl PreviewState {
  /// The pointer is at `seconds`. Gives the bucket to request when it changed since the last request; moving inside
  /// one bucket needs no new request.
  pub fn hover(&mut self, seconds: f64) -> Option<u32> {
    let bucket = bucket_of(seconds);
    if self.wanted == Some(bucket) {
      return None;
    }
    self.wanted = Some(bucket);
    Some(bucket)
  }

  /// A preview arrived. True when it answers the latest request (and is now shown); an older bucket is dropped.
  pub fn ready(&mut self, bucket: u32, frame_time: f64) -> bool {
    if self.wanted != Some(bucket) {
      return false;
    }
    self.shown = Some((bucket, frame_time));
    true
  }

  /// The time for the card's caption: the frame's own time once its picture is shown, the hover time until then.
  pub fn caption_time(&self, hover: f64) -> f64 {
    match (self.shown, self.wanted) {
      (Some((bucket, frame)), Some(wanted)) if bucket == wanted => frame,
      _ => hover,
    }
  }

  /// The pointer left, the bar hid or the file changed: nothing is wanted and nothing is shown.
  pub fn reset(&mut self) {
    *self = Self::default();
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn pointer_maps_to_a_clamped_time() {
    assert_eq!(time_at(150.0, 100.0, 200.0, Some(60.0)), Some(15.0));
    assert_eq!(time_at(50.0, 100.0, 200.0, Some(60.0)), Some(0.0));
    assert_eq!(time_at(900.0, 100.0, 200.0, Some(60.0)), Some(60.0));
  }

  #[test]
  fn no_time_without_duration_or_track() {
    assert_eq!(time_at(150.0, 100.0, 200.0, None), None);
    assert_eq!(time_at(150.0, 100.0, 200.0, Some(0.0)), None);
    assert_eq!(time_at(150.0, 100.0, 200.0, Some(f64::NAN)), None);
    assert_eq!(time_at(150.0, 100.0, 0.0, Some(60.0)), None);
    assert_eq!(time_at(f64::NAN, 100.0, 200.0, Some(60.0)), None);
  }

  #[test]
  fn only_local_files_get_previews() {
    assert!(is_local_path("/home/me/film.mkv"));
    assert!(is_local_path("film.mkv"));
    assert!(is_local_path("file:///home/me/film.mkv"));
    assert!(!is_local_path("https://example.org/film.mkv"));
    assert!(!is_local_path("rtsp://camera/stream"));
  }

  #[test]
  fn card_follows_the_pointer_inside_the_window() {
    assert_eq!(card_left(500.0, 100.0, 1000.0, 8.0), 450.0);
    assert_eq!(card_left(10.0, 100.0, 1000.0, 8.0), 8.0);
    assert_eq!(card_left(990.0, 100.0, 1000.0, 8.0), 892.0);
    assert_eq!(card_left(50.0, 100.0, 90.0, 8.0), 8.0);
  }

  #[test]
  fn a_request_only_goes_out_when_the_bucket_changes() {
    let mut state = PreviewState::default();
    assert_eq!(state.hover(12.0), Some(2));
    assert_eq!(state.hover(14.9), None);
    assert_eq!(state.hover(15.0), Some(3));
    state.reset();
    assert_eq!(state.hover(15.0), Some(3));
  }

  #[test]
  fn an_overtaken_preview_is_dropped() {
    let mut state = PreviewState::default();
    state.hover(12.0);
    state.hover(40.0);
    assert!(!state.ready(2, 12.5), "one request behind");
    assert!(state.ready(8, 42.5));
  }

  #[test]
  fn caption_shows_the_frame_time_only_for_the_current_bucket() {
    let mut state = PreviewState::default();
    state.hover(12.0);
    assert_eq!(state.caption_time(12.0), 12.0, "pending");
    state.ready(2, 10.0);
    assert_eq!(state.caption_time(13.0), 10.0);
    state.hover(40.0);
    assert_eq!(state.caption_time(40.0), 40.0, "old picture, new bucket");
    state.reset();
    assert_eq!(state.caption_time(5.0), 5.0);
  }
}
