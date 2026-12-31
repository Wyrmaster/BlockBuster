//! The decisions of the playing session that need no display or player: how track choices are stored, when a position
//! may be recorded, what removing an item does, where a shuffled list starts. Unit tested.

use std::fmt::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;

/// FR-20: the window title for the current item: its file name without the extension, then the app name; just the app
/// name without a current item.
pub fn window_title(current: Option<&Path>, app_name: &str) -> String {
  let stem = current
    .and_then(|path| path.file_stem())
    .map(|stem| stem.to_string_lossy())
    .filter(|stem| !stem.is_empty());
  match stem {
    Some(stem) => format!("{stem} \u{2014} {app_name}"),
    None => app_name.to_string(),
  }
}

/// Tracks are only saved this long after a load, so the file's default tracks never overwrite the saved choice
/// before it has been restored.
pub const TRACKS_SETTLE: Duration = Duration::from_secs(2);
/// A resume seek that has not arrived after this long no longer holds back the saves.
pub const RESUME_SETTLE: Duration = Duration::from_secs(5);
/// How close to the resume target the position has to be before it counts as arrived.
const RESUME_TOLERANCE: f64 = 1.0;
/// Stored in a resume entry for a track that is switched off; `null` there means "not chosen" (mpv's default).
const OFF: i64 = 0;

/// What a resume entry says about one track kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackChoice {
  /// Nothing stored (also every entry of older files): leave mpv's own choice.
  Default,
  Off,
  Id(i64),
}

/// The stored form of the track that is selected now (`None`: none is, the track is off).
pub fn encode_track(selected: Option<i64>) -> Option<i64> {
  Some(selected.unwrap_or(OFF))
}

pub fn decode_track(stored: Option<i64>) -> TrackChoice {
  match stored {
    None => TrackChoice::Default,
    Some(OFF) => TrackChoice::Off,
    Some(id) => TrackChoice::Id(id),
  }
}

pub fn tracks_settled(since_load: Duration) -> bool {
  since_load >= TRACKS_SETTLE
}

/// Everything that decides whether the position of the loaded file may be recorded now.
#[derive(Debug, Clone, Copy)]
pub struct SaveGate {
  /// The file played to its end.
  pub finished: bool,
  /// The saved positions were cleared; nothing is recorded until the next load.
  pub blocked: bool,
  /// Where the resume seek of this load goes to, `None` when there was none.
  pub resume_target: Option<f64>,
  pub position: f64,
  pub since_load: Duration,
}

pub fn may_record(gate: &SaveGate) -> bool {
  if gate.finished || gate.blocked {
    return false;
  }
  match gate.resume_target {
    None => true,
    Some(target) => gate.position >= target - RESUME_TOLERANCE || gate.since_load >= RESUME_SETTLE,
  }
}

/// What to do after an item was removed from the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveEffect {
  Nothing,
  /// The playing item went and another one follows.
  PlayCurrent,
  /// The playing item was the last one: playback stops.
  Stop,
}

pub fn after_remove(was_current: bool, remaining: usize) -> RemoveEffect {
  match (was_current, remaining) {
    (false, _) => RemoveEffect::Nothing,
    (true, 0) => RemoveEffect::Stop,
    (true, _) => RemoveEffect::PlayCurrent,
  }
}

/// Shown when a file has a video stream and mpv has no decoder for it.
pub const NO_DECODER_NOTICE: &str =
  "No decoder for this video format (H.264/HEVC may need extra codecs)";

/// After this many failed loads in a row every item of the list has been tried once: stop instead of looping.
pub fn gave_up(failures: usize, list_len: usize) -> bool {
  failures >= list_len.max(1)
}

/// The key of a (canonical) path in the resume file. A path that is not UTF-8 is written out byte by byte as
/// `nonutf8:` and percent-encoding, which no real absolute path starts with, so keys never collide.
pub fn key_text(path: &Path) -> String {
  if let Some(text) = path.to_str() {
    return text.to_string();
  }
  let mut key = String::from("nonutf8:");
  for &byte in path.as_os_str().as_bytes() {
    if byte.is_ascii_alphanumeric() || b"/._-".contains(&byte) {
      key.push(char::from(byte));
    } else {
      let _ = write!(key, "%{byte:02X}");
    }
  }
  key
}

/// FR-16: the folder of an opened video is queued only for exactly one opened path that is a file and plays.
pub fn wants_siblings(path_count: usize, item_count: usize, is_folder: bool) -> bool {
  path_count == 1 && item_count == 1 && !is_folder
}

/// Whether the folder of the opened video is queued: only when the open allows it (a drop on the playlist never
/// does, AC-19.3) and FR-16 wants it.
pub fn queue_siblings(allowed: bool, wanted: bool) -> bool {
  allowed && wanted
}

/// What Stop does, from whether a load is in flight and whether mpv holds a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopPlan {
  /// Nothing to stop.
  Ignore,
  /// A file is loaded and settled: pause and seek to 0 now.
  RewindNow,
  /// A load is in flight: rewind and pause when it reports loaded; `pause_now` when a previous file is still there.
  WaitForLoad { pause_now: bool },
}

pub fn stop_plan(loading: bool, has_file: bool) -> StopPlan {
  match (loading, has_file) {
    (true, has_file) => StopPlan::WaitForLoad {
      pause_now: has_file,
    },
    (false, true) => StopPlan::RewindNow,
    (false, false) => StopPlan::Ignore,
  }
}

/// The item a shuffled list starts with, drawn from `seed` (any value; it is mixed first).
pub fn random_start(len: usize, seed: u64) -> usize {
  if len == 0 {
    return 0;
  }
  let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
  x ^= x >> 33;
  x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
  x ^= x >> 33;
  (x % len as u64) as usize
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_drop_on_the_playlist_never_queues_folder_neighbours() {
    assert!(queue_siblings(true, true));
    assert!(!queue_siblings(true, false));
    assert!(!queue_siblings(false, true));
  }

  #[test]
  fn the_title_names_the_current_video() {
    let title = |path: &str| window_title(Some(Path::new(path)), "BlockBuster");
    assert_eq!(
      title("/media/Show S01 E01.mkv"),
      "Show S01 E01 \u{2014} BlockBuster"
    );
    assert_eq!(title("a.b.c.mp4"), "a.b.c \u{2014} BlockBuster");
    assert_eq!(
      title("/media/noextension"),
      "noextension \u{2014} BlockBuster"
    );
    assert_eq!(
      title("https://example.org/clip.webm"),
      "clip \u{2014} BlockBuster"
    );
  }

  #[test]
  fn without_a_current_video_the_title_is_the_app_name() {
    assert_eq!(window_title(None, "BlockBuster"), "BlockBuster");
    assert_eq!(
      window_title(Some(Path::new("/")), "BlockBuster"),
      "BlockBuster"
    );
  }

  #[test]
  fn removing_the_last_playing_item_is_a_stop_and_other_removals_are_not() {
    assert_eq!(after_remove(true, 0), RemoveEffect::Stop);
    assert_eq!(after_remove(true, 2), RemoveEffect::PlayCurrent);
    assert_eq!(after_remove(false, 0), RemoveEffect::Nothing);
  }

  fn gate(target: Option<f64>, position: f64, secs: u64) -> SaveGate {
    SaveGate {
      finished: false,
      blocked: false,
      resume_target: target,
      position,
      since_load: Duration::from_secs(secs),
    }
  }

  #[test]
  fn off_and_default_are_stored_differently() {
    assert_eq!(encode_track(Some(3)), Some(3));
    assert_eq!(encode_track(None), Some(0));
    assert_eq!(decode_track(Some(3)), TrackChoice::Id(3));
    assert_eq!(decode_track(Some(0)), TrackChoice::Off);
  }

  #[test]
  fn entries_of_older_files_without_a_choice_stay_default() {
    assert_eq!(decode_track(None), TrackChoice::Default);
  }

  #[test]
  fn every_choice_survives_encoding() {
    for selected in [None, Some(1), Some(7)] {
      let choice = decode_track(encode_track(selected));
      let expected = selected.map_or(TrackChoice::Off, TrackChoice::Id);
      assert_eq!(choice, expected);
    }
  }

  #[test]
  fn tracks_wait_for_the_settle_time() {
    assert!(!tracks_settled(Duration::from_millis(500)));
    assert!(tracks_settled(TRACKS_SETTLE));
  }

  #[test]
  fn a_load_without_resume_seek_records_at_once() {
    assert!(may_record(&gate(None, 0.0, 0)));
  }

  #[test]
  fn position_zero_after_load_never_beats_the_resume_target() {
    assert!(!may_record(&gate(Some(61.0), 0.0, 1)));
    assert!(!may_record(&gate(Some(61.0), 30.0, 4)));
    assert!(may_record(&gate(Some(61.0), 60.5, 1)));
    assert!(may_record(&gate(Some(61.0), 0.0, 5)));
  }

  #[test]
  fn finished_or_cleared_files_record_nothing() {
    let mut finished = gate(None, 10.0, 10);
    finished.finished = true;
    assert!(!may_record(&finished));
    let mut cleared = gate(None, 10.0, 10);
    cleared.blocked = true;
    assert!(!may_record(&cleared));
  }

  #[test]
  fn removing_the_last_item_stops_playback() {
    assert_eq!(after_remove(true, 0), RemoveEffect::Stop);
    assert_eq!(after_remove(true, 2), RemoveEffect::PlayCurrent);
    assert_eq!(after_remove(false, 0), RemoveEffect::Nothing);
    assert_eq!(after_remove(false, 3), RemoveEffect::Nothing);
  }

  #[test]
  fn a_pass_of_failures_ends_the_advance() {
    assert!(!gave_up(1, 3));
    assert!(!gave_up(2, 3));
    assert!(gave_up(3, 3));
    assert!(gave_up(1, 1));
    assert!(gave_up(1, 0));
  }

  #[test]
  fn keys_of_utf8_paths_stay_as_they_are() {
    assert_eq!(key_text(Path::new("/a/b é.mkv")), "/a/b é.mkv");
  }

  #[test]
  fn keys_of_other_paths_are_unambiguous() {
    use std::ffi::OsStr;
    let one = OsStr::from_bytes(b"/a/\xff.mkv");
    let two = OsStr::from_bytes(b"/a/\xfe.mkv");
    assert_eq!(key_text(Path::new(one)), "nonutf8:/a/%FF.mkv");
    assert_ne!(key_text(Path::new(one)), key_text(Path::new(two)));
    // A real file whose name looks like an encoded key is a different key.
    assert_ne!(key_text(Path::new(one)), key_text(Path::new("/a/%FF.mkv")));
  }

  #[test]
  fn only_one_opened_file_queues_its_folder() {
    assert!(wants_siblings(1, 1, false));
    assert!(!wants_siblings(2, 2, false));
    assert!(!wants_siblings(1, 5, true));
    assert!(!wants_siblings(1, 0, false));
  }

  #[test]
  fn stop_rewinds_now_waits_for_a_load_or_is_ignored() {
    assert_eq!(stop_plan(false, true), StopPlan::RewindNow);
    assert_eq!(stop_plan(false, false), StopPlan::Ignore);
    assert_eq!(
      stop_plan(true, true),
      StopPlan::WaitForLoad { pause_now: true }
    );
    assert_eq!(
      stop_plan(true, false),
      StopPlan::WaitForLoad { pause_now: false }
    );
  }

  #[test]
  fn the_random_start_is_in_range_and_varies() {
    assert_eq!(random_start(0, 5), 0);
    let starts: Vec<usize> = (0..50).map(|seed| random_start(7, seed)).collect();
    assert!(starts.iter().all(|&start| start < 7));
    assert!(starts.iter().any(|&start| start != starts[0]));
    assert_eq!(random_start(1, 99), 0);
  }
}
