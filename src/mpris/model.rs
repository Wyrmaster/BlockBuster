//! What MPRIS reports about the player, as plain values: the snapshot taken from the engine, the changes between two
//! snapshots, and the unit conversions (seconds to microseconds, volume percent to 0..1). No D-Bus connection here.

use gtk::glib;
use gtk::glib::variant::ObjectPath;
use gtk::prelude::*;

use crate::player::engine_props::VOLUME_MAX;

pub const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";
pub const TRACK: &str = "/org/mpris/MediaPlayer2/Track/1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
  Playing,
  Paused,
  Stopped,
}

impl Status {
  pub fn of(has_file: bool, paused: bool) -> Self {
    match (has_file, paused) {
      (false, _) => Self::Stopped,
      (true, true) => Self::Paused,
      (true, false) => Self::Playing,
    }
  }

  pub fn as_str(self) -> &'static str {
    match self {
      Self::Playing => "Playing",
      Self::Paused => "Paused",
      Self::Stopped => "Stopped",
    }
  }
}

/// What the Player interface shows, as far as it changes during playback.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
  pub status: Status,
  /// The loaded file or URL, empty when nothing is loaded.
  pub path: String,
  pub title: String,
  pub duration: Option<f64>,
  /// 0.0 to 1.0
  pub volume: f64,
  /// The playlist has an item before or after the current one (repeat and shuffle respected).
  pub can_go_previous: bool,
  pub can_go_next: bool,
}

impl Snapshot {
  pub fn empty() -> Self {
    Self {
      status: Status::Stopped,
      path: String::new(),
      title: String::new(),
      duration: None,
      volume: 1.0,
      can_go_previous: false,
      can_go_next: false,
    }
  }
}

/// The properties of `org.mpris.MediaPlayer2.Player` that can change by themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Changed {
  PlaybackStatus,
  Metadata,
  Volume,
  CanGoPrevious,
  CanGoNext,
}

pub fn changes(old: &Snapshot, new: &Snapshot) -> Vec<Changed> {
  let mut changed = Vec::new();
  if old.status != new.status {
    changed.push(Changed::PlaybackStatus);
  }
  if old.path != new.path || old.title != new.title || old.duration != new.duration {
    changed.push(Changed::Metadata);
  }
  if (old.volume - new.volume).abs() > f64::EPSILON {
    changed.push(Changed::Volume);
  }
  if old.can_go_previous != new.can_go_previous {
    changed.push(Changed::CanGoPrevious);
  }
  if old.can_go_next != new.can_go_next {
    changed.push(Changed::CanGoNext);
  }
  changed
}

pub fn micros(seconds: f64) -> i64 {
  (seconds * 1_000_000.0).round() as i64
}

pub fn seconds(micros: i64) -> f64 {
  micros as f64 / 1_000_000.0
}

/// MPRIS volume (0 to `VOLUME_MAX` / 100, so 1.3, clamped) as percent; `None` for NaN, which a client must not be able to store.
pub fn volume_to_percent(volume: f64) -> Option<f64> {
  (!volume.is_nan()).then(|| volume.clamp(0.0, VOLUME_MAX / 100.0) * 100.0)
}

/// A local file as a `file://` URI, anything else (already a URL) unchanged.
fn url_of(path: &str) -> String {
  if path.starts_with('/') {
    glib::filename_to_uri(path, None).map_or_else(|_| path.to_string(), |uri| uri.to_string())
  } else {
    path.to_string()
  }
}

/// The `Metadata` dictionary (`a{sv}`).
pub fn metadata(snapshot: &Snapshot) -> glib::Variant {
  let dict = glib::VariantDict::new(None);
  if snapshot.path.is_empty() {
    dict.insert_value("mpris:trackid", &object_path(NO_TRACK));
    return dict.end();
  }
  dict.insert_value("mpris:trackid", &object_path(TRACK));
  dict.insert("xesam:url", url_of(&snapshot.path));
  dict.insert("xesam:title", snapshot.title.as_str());
  if let Some(duration) = snapshot.duration {
    dict.insert("mpris:length", micros(duration));
  }
  dict.end()
}

pub fn object_path(path: &str) -> glib::Variant {
  ObjectPath::try_from(path.to_string()).map_or_else(|_| "/".to_variant(), |path| path.to_variant())
}

/// Where a `Seek` by `offset` seconds lands, kept inside the file.
pub fn seek_target(position: f64, offset: f64, duration: Option<f64>) -> f64 {
  let target = (position + offset).max(0.0);
  duration.map_or(target, |duration| target.min(duration))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn playing() -> Snapshot {
    Snapshot {
      status: Status::Playing,
      path: "/videos/a b.mkv".into(),
      title: "A".into(),
      duration: Some(90.5),
      volume: 0.5,
      can_go_previous: false,
      can_go_next: true,
    }
  }

  #[test]
  fn status_follows_file_and_pause() {
    assert_eq!(Status::of(false, false), Status::Stopped);
    assert_eq!(Status::of(false, true), Status::Stopped);
    assert_eq!(Status::of(true, true), Status::Paused);
    assert_eq!(Status::of(true, false), Status::Playing);
    assert_eq!(Status::Paused.as_str(), "Paused");
  }

  #[test]
  fn changes_name_only_what_differs() {
    assert!(changes(&playing(), &playing()).is_empty());
    let mut paused = playing();
    paused.status = Status::Paused;
    assert_eq!(changes(&playing(), &paused), [Changed::PlaybackStatus]);
    let mut other = playing();
    other.path = "/videos/b.mkv".into();
    other.volume = 1.0;
    assert_eq!(
      changes(&playing(), &other),
      [Changed::Metadata, Changed::Volume]
    );
  }

  #[test]
  fn after_stop_the_file_stays_loaded_and_shows_as_paused() {
    let mut stopped = playing();
    stopped.status = Status::of(true, true);
    assert_eq!(stopped.status, Status::Paused);
    assert_eq!(changes(&playing(), &stopped), [Changed::PlaybackStatus]);
  }

  #[test]
  fn neighbour_flags_are_reported_when_they_change() {
    let mut other = playing();
    other.can_go_previous = true;
    assert_eq!(changes(&playing(), &other), [Changed::CanGoPrevious]);
    other.can_go_previous = false;
    other.can_go_next = false;
    assert_eq!(changes(&playing(), &other), [Changed::CanGoNext]);
    assert!(!Snapshot::empty().can_go_next && !Snapshot::empty().can_go_previous);
  }

  #[test]
  fn units_convert_both_ways() {
    assert_eq!(micros(1.5), 1_500_000);
    assert_eq!(seconds(2_500_000), 2.5);
    assert_eq!(volume_to_percent(0.25), Some(25.0));
    assert_eq!(volume_to_percent(1.0), Some(100.0));
    assert_eq!(volume_to_percent(3.0), Some(VOLUME_MAX));
    assert_eq!(volume_to_percent(-1.0), Some(0.0));
    assert_eq!(volume_to_percent(f64::INFINITY), Some(VOLUME_MAX));
    assert_eq!(volume_to_percent(f64::NEG_INFINITY), Some(0.0));
    assert_eq!(volume_to_percent(f64::NAN), None);
  }

  #[test]
  fn seek_stays_inside_the_file() {
    assert_eq!(seek_target(10.0, 5.0, Some(100.0)), 15.0);
    assert_eq!(seek_target(10.0, -20.0, Some(100.0)), 0.0);
    assert_eq!(seek_target(95.0, 20.0, Some(100.0)), 100.0);
    assert_eq!(seek_target(95.0, 20.0, None), 115.0);
  }

  #[test]
  fn metadata_holds_track_url_title_and_length() {
    let dict = glib::VariantDict::new(Some(&metadata(&playing())));
    assert_eq!(
      dict.lookup::<String>("xesam:url").unwrap().as_deref(),
      Some("file:///videos/a%20b.mkv")
    );
    assert_eq!(
      dict.lookup::<i64>("mpris:length").unwrap(),
      Some(90_500_000)
    );
    assert_eq!(
      dict.lookup::<String>("xesam:title").unwrap().as_deref(),
      Some("A")
    );
  }

  #[test]
  fn metadata_without_a_file_is_only_the_no_track_id() {
    let dict = glib::VariantDict::new(Some(&metadata(&Snapshot::empty())));
    assert_eq!(dict.end().n_children(), 1);
  }
}
