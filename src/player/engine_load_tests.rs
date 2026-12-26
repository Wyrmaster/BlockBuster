//! Loading files that are hard to load: names that are not UTF-8 and files mpv cannot play.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::time::Instant;

use libmpv2::events::Event;
use libmpv2::Mpv;

use super::engine_events::{self, PlayerEvent};
use super::{ffi, options, test_support};

fn headless() -> Mpv {
  Mpv::with_initializer(|init| options::apply_headless(&init)).expect("mpv starts")
}

fn first_event(mpv: &Mpv, mut pick: impl FnMut(&Event) -> Option<bool>) -> bool {
  let deadline = Instant::now() + test_support::WAIT;
  while Instant::now() < deadline {
    if let Some(Ok(event)) = mpv.wait_event(0.05) {
      if let Some(found) = pick(&event) {
        return found;
      }
    }
  }
  panic!("timed out");
}

fn scratch(name: &str) -> PathBuf {
  let dir = std::env::temp_dir().join(format!("bb-load-{name}-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  std::fs::create_dir_all(&dir).unwrap();
  dir
}

#[test]
fn a_file_name_that_is_not_utf8_plays() {
  let Some(clips) = test_support::clips() else {
    return;
  };
  let dir = scratch("bytes");
  let odd = dir.join(OsStr::from_bytes(b"clip-\xff\xfe.mkv"));
  std::fs::copy(&clips.short.path, &odd).unwrap();
  let mpv = headless();
  ffi::command_os(&mpv, "loadfile", &[odd.as_os_str()]).expect("queued");
  let loaded = first_event(&mpv, |event| match event {
    Event::FileLoaded => Some(true),
    Event::EndFile(_) => Some(false),
    _ => None,
  });
  assert!(loaded, "mpv could not open the file");
  assert_eq!(
    ffi::property_bytes(&mpv, "path").as_deref(),
    Some(odd.as_os_str().as_bytes())
  );
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_mpv_cannot_play_ends_with_a_load_failed_event() {
  let dir = scratch("broken");
  let broken = dir.join("broken.mkv");
  std::fs::write(&broken, b"this is not a video").unwrap();
  let mpv = headless();
  ffi::command_os(&mpv, "loadfile", &[broken.as_os_str()]).expect("queued");
  let deadline = Instant::now() + test_support::WAIT;
  let mut event = None;
  while event.is_none() && Instant::now() < deadline {
    if let Some(Err(error)) = mpv.wait_event(0.05) {
      event = engine_events::from_error(&error);
    }
  }
  assert_eq!(event, Some(PlayerEvent::LoadFailed));
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_property_gives_no_bytes() {
  let mpv = headless();
  assert_eq!(ffi::property_bytes(&mpv, "path"), None);
}

/// A file whose video decoder works is not reported (the failing side needs a codec the host ffmpeg lacks, which
/// the unit tests of `lacks_video_decoder` cover; it was verified by hand in the Flatpak without the extension).
#[test]
fn a_file_with_a_working_decoder_is_not_reported() {
  let Some(clips) = test_support::clips() else {
    return;
  };
  let mpv = headless();
  ffi::command_os(&mpv, "loadfile", &[clips.short.path.as_os_str()]).expect("queued");
  let restarted = first_event(&mpv, |event| match event {
    Event::PlaybackRestart => Some(true),
    Event::EndFile(_) => Some(false),
    _ => None,
  });
  assert!(restarted, "playback did not start");
  assert!(!engine_events::video_decoder_missing(&mpv));
}
