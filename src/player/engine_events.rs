//! Playback events the app reacts to (end of the file, pause, a finished seek), taken from mpv property changes so
//! they are reported whatever started them (keys, the seek bar, the end of the stream).

use libmpv2::events::PropertyData;
use libmpv2::{Format, Mpv};

use super::error::Result;

const EOF_REACHED: &str = "eof-reached";
const PAUSE: &str = "pause";
const SEEKING: &str = "seeking";
const EOF_REACHED_ID: u64 = 4;
const PAUSE_ID: u64 = 5;
const SEEKING_ID: u64 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerEvent {
  /// The file played to its end (mpv stays on the last frame, `keep-open`).
  EndOfFile,
  Paused,
  /// A seek has finished.
  Seeked,
  /// mpv could not play the file (unknown format, unreadable, broken).
  LoadFailed,
  /// The file has a video stream but mpv has no decoder for it (H.264/HEVC without the codecs extension).
  NoVideoDecoder,
}

pub fn observe(mpv: &Mpv) -> Result<()> {
  mpv.observe_property(EOF_REACHED, Format::Flag, EOF_REACHED_ID)?;
  mpv.observe_property(PAUSE, Format::Flag, PAUSE_ID)?;
  mpv.observe_property(SEEKING, Format::Flag, SEEKING_ID)?;
  Ok(())
}

/// The event a property change stands for, if any: eof and pause turning on, seeking turning off.
pub fn from_property(name: &str, change: &PropertyData) -> Option<PlayerEvent> {
  let PropertyData::Flag(on) = change else {
    return None;
  };
  match (name, *on) {
    (EOF_REACHED, true) => Some(PlayerEvent::EndOfFile),
    (PAUSE, true) => Some(PlayerEvent::Paused),
    (SEEKING, false) => Some(PlayerEvent::Seeked),
    _ => None,
  }
}

/// mpv's `MPV_ERROR_LOADING_FAILED`, `MPV_ERROR_NOTHING_TO_PLAY` and `MPV_ERROR_UNKNOWN_FORMAT`.
const LOAD_ERRORS: [i32; 3] = [-13, -16, -17];

/// libmpv2 turns an `end-file` with an error into an `Err` of `wait_event` (the reason is lost, only the code stays):
/// the load errors among them mean the file cannot be played. Other errors (a failed command reply) are not events.
pub fn from_error(error: &libmpv2::Error) -> Option<PlayerEvent> {
  match error {
    libmpv2::Error::Raw(code) if LOAD_ERRORS.contains(code) => Some(PlayerEvent::LoadFailed),
    _ => None,
  }
}

/// True when the file has a video stream (not cover art) but the decoder never produced a picture size: mpv found no
/// working decoder, so it plays the audio alone (or nothing).
pub fn lacks_video_decoder(video_tracks: usize, decoded_width: Option<i64>) -> bool {
  video_tracks > 0 && decoded_width.is_none_or(|width| width <= 0)
}

/// Asks mpv, right after the first playback start of a file: the number of real video tracks (cover art decodes
/// anywhere) and the size the decoder reported (`video-dec-params`, independent of the video output).
pub fn video_decoder_missing(mpv: &Mpv) -> bool {
  let count = mpv.get_property::<i64>("track-list/count").unwrap_or(0);
  let video_tracks = (0..count)
    .filter(|index| is_real_video_track(mpv, *index))
    .count();
  let width = mpv.get_property::<i64>("video-dec-params/w").ok();
  lacks_video_decoder(video_tracks, width)
}

fn is_real_video_track(mpv: &Mpv, index: i64) -> bool {
  let field = |name: &str| format!("track-list/{index}/{name}");
  let is_video = mpv
    .get_property::<String>(&field("type"))
    .is_ok_and(|kind| kind == "video");
  is_video
    && !mpv
      .get_property::<bool>(&field("albumart"))
      .unwrap_or(false)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn event(name: &str, on: bool) -> Option<PlayerEvent> {
    from_property(name, &PropertyData::Flag(on))
  }

  #[test]
  fn flags_map_to_events_in_one_direction_only() {
    assert_eq!(event("eof-reached", true), Some(PlayerEvent::EndOfFile));
    assert_eq!(event("eof-reached", false), None);
    assert_eq!(event("pause", true), Some(PlayerEvent::Paused));
    assert_eq!(event("pause", false), None);
    assert_eq!(event("seeking", false), Some(PlayerEvent::Seeked));
    assert_eq!(event("seeking", true), None);
  }

  #[test]
  fn a_video_track_without_a_decoded_size_means_no_decoder() {
    assert!(lacks_video_decoder(1, None));
    assert!(lacks_video_decoder(2, Some(0)));
  }

  #[test]
  fn decoded_video_audio_only_and_cover_art_files_are_fine() {
    assert!(!lacks_video_decoder(1, Some(1920)));
    assert!(!lacks_video_decoder(0, None));
  }

  #[test]
  fn only_load_errors_are_events() {
    for code in [-13, -16, -17] {
      assert_eq!(
        from_error(&libmpv2::Error::Raw(code)),
        Some(PlayerEvent::LoadFailed)
      );
    }
    for code in [-4, -9, -10, -12, -15] {
      assert_eq!(from_error(&libmpv2::Error::Raw(code)), None);
    }
    assert_eq!(from_error(&libmpv2::Error::Null), None);
  }

  #[test]
  fn other_properties_and_formats_are_ignored() {
    assert_eq!(event("volume", true), None);
    assert_eq!(from_property("pause", &PropertyData::None), None);
    assert_eq!(from_property("pause", &PropertyData::Int64(1)), None);
  }
}
