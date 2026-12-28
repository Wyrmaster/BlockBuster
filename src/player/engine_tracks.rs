//! Audio and subtitle tracks of the loaded file: reading mpv's `track-list`, choosing a track, adding a subtitle file
//! and the subtitle size. Reads are property gets (cheap, and only done when the track menu opens); changes are queued
//! without waiting for mpv, so the GTK thread never blocks.

use libmpv2::Mpv;

use super::audio_settings;
use super::engine::Engine;
use super::error::Result;
use super::subtitle_settings::SubtitleSettings;
use super::tracks::{self, AudioPick, SubtitleChoice, Track, TrackKind};

/// The default subtitle size; `Engine::set_subtitle_settings` changes it later.
pub fn configure(mpv: &Mpv) -> Result<()> {
  mpv.set_property("sub-scale", SubtitleSettings::default().scale())?;
  Ok(())
}

impl Engine {
  /// True once a file is loaded.
  pub fn has_file(&self) -> bool {
    super::ffi::property_bytes(self.handle(), "path").is_some()
  }

  /// The audio and subtitle tracks of the loaded file (empty while nothing is loaded).
  pub fn tracks(&self) -> Vec<Track> {
    let mpv = self.handle();
    let count = mpv.get_property::<i64>("track-list/count").unwrap_or(0);
    (0..count)
      .filter_map(|index| read_track(mpv, index))
      .collect()
  }

  /// Like `tracks`, with the choice that was queued but is not in mpv's list yet (see `pending_audio`).
  fn tracks_now(&self) -> Vec<Track> {
    let mut all = self.tracks();
    for (kind, pending) in [
      (TrackKind::Audio, &self.pending_audio),
      (TrackKind::Subtitle, &self.pending_subtitle),
    ] {
      match pending.get() {
        Some(want) if tracks::selected_id(&all, kind) == want => pending.set(None),
        Some(want) => tracks::select_in(&mut all, kind, want),
        None => {}
      }
    }
    all
  }

  pub fn select_audio(&self, id: i64) -> Result<()> {
    self.queue("set", &["aid", &id.to_string()])?;
    self.pending_audio.set(Some(Some(id)));
    Ok(())
  }

  /// Switches the audio off.
  pub fn deselect_audio(&self) -> Result<()> {
    self.queue("set", &["aid", "no"])?;
    self.pending_audio.set(Some(None));
    Ok(())
  }

  /// `None` turns the subtitles off.
  pub fn select_subtitle(&self, id: Option<i64>) -> Result<()> {
    if id.is_none() {
      self.remember_subtitle(&self.tracks_now());
    }
    let value = id.map_or_else(|| "no".to_string(), |id| id.to_string());
    self.queue("set", &["sid", &value])?;
    self.pending_subtitle.set(Some(id));
    Ok(())
  }

  /// Keeps the showing subtitle track, so that turning the subtitles on again brings it back.
  fn remember_subtitle(&self, tracks: &[Track]) {
    if let Some(id) = tracks::selected_id(tracks, TrackKind::Subtitle) {
      self.last_subtitle.set(Some(id));
    }
  }

  /// The V key: subtitles off, or on again with the track that was chosen. The message is "No subtitles" when the
  /// file has none.
  pub fn toggle_subtitles(&self) -> Option<String> {
    let all = self.tracks_now();
    let choice = tracks::toggle_subtitle(&all, self.last_subtitle.get());
    self.apply_subtitle_choice(&all, choice)
  }

  /// The Shift+S key: the next subtitle track, after the last one off, then the first again.
  pub fn cycle_subtitle(&self) -> Option<String> {
    let all = self.tracks_now();
    let choice = tracks::next_subtitle(&all);
    self.apply_subtitle_choice(&all, choice)
  }

  fn apply_subtitle_choice(&self, all: &[Track], choice: SubtitleChoice) -> Option<String> {
    match choice {
      SubtitleChoice::NoTracks => Some(tracks::NO_SUBTITLES.to_string()),
      SubtitleChoice::Off => {
        self.select_subtitle(None).ok()?;
        Some(tracks::SUBTITLES_OFF.to_string())
      }
      SubtitleChoice::On(id) => {
        self.select_subtitle(Some(id)).ok()?;
        self.last_subtitle.set(Some(id));
        Some(tracks::subtitle_message(&name_of(
          all,
          TrackKind::Subtitle,
          id,
        )))
      }
    }
  }

  /// The Shift+A key: the next audio track, wrapping around.
  pub fn cycle_audio(&self) -> Option<String> {
    let all = self.tracks_now();
    let Some(pick) = tracks::next_audio(&all) else {
      return Some(tracks::NO_AUDIO.to_string());
    };
    let name = name_of(&all, TrackKind::Audio, pick.id);
    self.select_audio_pick(pick, &name)
  }

  fn select_audio_pick(&self, pick: AudioPick, name: &str) -> Option<String> {
    self.select_audio(pick.id).ok()?;
    Some(tracks::audio_pick_message(pick, name))
  }

  /// Loads a subtitle file and shows it.
  pub fn add_subtitle(&self, path: &str) -> Result<()> {
    self.queue("sub-add", &[path, "select"])
  }

  /// Switches the loudness normalization filter (preferences); it applies to what plays from now on.
  pub fn set_loudness_normalization(&self, normalize: bool) -> Result<()> {
    self.queue("set", &["af", audio_settings::filter_chain(normalize)])
  }

  pub fn set_subtitle_settings(&self, settings: SubtitleSettings) -> Result<()> {
    self.queue("set", &["sub-scale", &settings.scale().to_string()])
  }
}

fn name_of(all: &[Track], kind: TrackKind, id: i64) -> String {
  all
    .iter()
    .find(|track| track.kind == kind && track.id == id)
    .map_or_else(|| format!("Track {id}"), Track::name)
}

fn read_track(mpv: &Mpv, index: i64) -> Option<Track> {
  let text = |field: &str| {
    mpv
      .get_property::<String>(&format!("track-list/{index}/{field}"))
      .ok()
  };
  let flag = |field: &str| {
    mpv
      .get_property::<bool>(&format!("track-list/{index}/{field}"))
      .unwrap_or(false)
  };
  let kind = TrackKind::parse(&text("type")?)?;
  let id = mpv
    .get_property::<i64>(&format!("track-list/{index}/id"))
    .ok()?;
  let channels = mpv
    .get_property::<i64>(&format!("track-list/{index}/demux-channel-count"))
    .ok()
    .and_then(|count| u32::try_from(count).ok());
  Some(Track {
    id,
    kind,
    language: text("lang"),
    title: text("title"),
    codec: text("codec"),
    channels,
    default: flag("default"),
    forced: flag("forced"),
    external: flag("external"),
    selected: flag("selected"),
  })
}

#[cfg(test)]
mod tests {
  use std::path::{Path, PathBuf};
  use std::sync::OnceLock;
  use std::time::Instant;

  use libmpv2::events::Event;

  use super::super::{options, test_support};
  use super::*;

  const SRT: &str = "1\n00:00:00,000 --> 00:00:01,500\nHello\n\n";

  /// A 2 s clip with two audio tracks (eng stereo, deu mono) and two subtitle tracks (eng, deu), in a fresh folder
  /// with a sidecar `film.srt` next to a second copy without subtitles.
  fn fixture() -> Option<(PathBuf, PathBuf)> {
    static FIXTURE: OnceLock<Option<(PathBuf, PathBuf)>> = OnceLock::new();
    FIXTURE.get_or_init(generate).clone()
  }

  fn generate() -> Option<(PathBuf, PathBuf)> {
    test_support::clips()?;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/testmedia/tracks");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let (eng, deu) = (dir.join("eng.srt"), dir.join("deu.srt"));
    std::fs::write(&eng, SRT).expect("srt");
    std::fs::write(&deu, SRT).expect("srt");
    let full = dir.join("full.mkv");
    let encoder = test_support::pick_encoder().expect("encoder");
    let mut args: Vec<String> = [
      "-y",
      "-loglevel",
      "error",
      "-f",
      "lavfi",
      "-i",
      "testsrc2=size=160x90:rate=10:duration=2",
      "-f",
      "lavfi",
      "-i",
      "sine=d=2",
      "-ac",
      "1",
      "-f",
      "lavfi",
      "-i",
      "sine=f=880:d=2",
      "-i",
    ]
    .map(String::from)
    .to_vec();
    args.extend([
      eng.display().to_string(),
      "-i".into(),
      deu.display().to_string(),
    ]);
    args.extend(test_support::encoder_args(&encoder, 10));
    let rest = [
      "-map",
      "0",
      "-map",
      "1",
      "-map",
      "2",
      "-map",
      "3",
      "-map",
      "4",
      "-c:a",
      "aac",
      "-c:s",
      "srt",
      "-metadata:s:a:0",
      "language=eng",
      "-metadata:s:a:1",
      "language=deu",
      "-metadata:s:s:0",
      "language=eng",
      "-metadata:s:s:1",
      "language=deu",
    ];
    args.extend(rest.map(String::from));
    args.push(full.display().to_string());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    test_support::run("ffmpeg", &args).expect("ffmpeg");
    let plain = dir.join("film.mkv");
    let args = [
      "-y",
      "-loglevel",
      "error",
      "-i",
      full.to_str()?,
      "-map",
      "0:v",
      "-c",
      "copy",
      plain.to_str()?,
    ];
    test_support::run("ffmpeg", &args).expect("ffmpeg");
    std::fs::write(dir.join("film.srt"), SRT).expect("srt");
    Some((full, plain))
  }

  fn open(path: &Path) -> Mpv {
    let mpv = Mpv::with_initializer(|init| options::apply_headless(&init)).expect("mpv starts");
    mpv
      .command("loadfile", &[path.to_str().expect("utf-8")])
      .expect("loadfile");
    let deadline = Instant::now() + test_support::WAIT;
    while Instant::now() < deadline {
      if let Some(Ok(Event::FileLoaded)) = mpv.wait_event(0.05) {
        return mpv;
      }
    }
    panic!("the file did not load");
  }

  fn list(mpv: &Mpv) -> Vec<Track> {
    let count = mpv.get_property::<i64>("track-list/count").unwrap_or(0);
    (0..count)
      .filter_map(|index| read_track(mpv, index))
      .collect()
  }

  #[test]
  fn embedded_tracks_are_listed_with_language_codec_and_channels() {
    let Some((full, _)) = fixture() else {
      return;
    };
    let tracks = list(&open(&full));
    let audio = super::super::tracks::of_kind(&tracks, TrackKind::Audio);
    let subtitles = super::super::tracks::of_kind(&tracks, TrackKind::Subtitle);
    assert_eq!(audio.len(), 2);
    assert_eq!(subtitles.len(), 2);
    assert_eq!(audio[0].label(), "English (AAC, mono)");
    assert_eq!(audio[1].label(), "German (AAC, mono)");
    assert_eq!(subtitles[1].label(), "German (SRT)");
    assert!(audio[0].selected, "the first audio track plays");
    assert!(!audio[1].selected);
  }

  #[test]
  fn switching_and_turning_off_changes_the_selection() {
    let Some((full, _)) = fixture() else {
      return;
    };
    let mpv = open(&full);
    mpv.set_property("aid", 2_i64).expect("aid");
    mpv.set_property("sid", "no").expect("sid");
    let tracks = list(&mpv);
    assert_eq!(
      super::super::tracks::selected_id(&tracks, TrackKind::Audio),
      Some(2)
    );
    assert_eq!(
      super::super::tracks::selected_id(&tracks, TrackKind::Subtitle),
      None
    );
    mpv.set_property("sid", 2_i64).expect("sid");
    let tracks = list(&mpv);
    assert_eq!(
      super::super::tracks::selected_id(&tracks, TrackKind::Subtitle),
      Some(2)
    );
  }

  #[test]
  fn a_sidecar_file_next_to_the_video_is_found_and_added_files_are_selected() {
    let Some((_, plain)) = fixture() else {
      return;
    };
    let mpv = open(&plain);
    let tracks = list(&mpv);
    let subtitles = super::super::tracks::of_kind(&tracks, TrackKind::Subtitle);
    assert_eq!(subtitles.len(), 1, "film.srt is loaded without being asked");
    assert!(subtitles[0].external);
    let extra = plain.with_file_name("deu.srt");
    mpv
      .command("sub-add", &[extra.to_str().expect("utf-8"), "select"])
      .expect("sub-add");
    let tracks = list(&mpv);
    assert_eq!(
      super::super::tracks::of_kind(&tracks, TrackKind::Subtitle).len(),
      2
    );
    assert_eq!(
      super::super::tracks::selected_id(&tracks, TrackKind::Subtitle),
      Some(2)
    );
  }

  fn engine_with(path: &Path) -> Engine {
    let engine =
      Engine::with_hwdec(super::super::hwdec::HwDecoding::Software).expect("engine starts");
    // A runner without a sound card fails the audio output; with no video output either, mpv then ends playback and
    // the track list empties. The null output keeps the file playing everywhere.
    engine.handle().set_property("ao", "null").expect("ao");
    engine.load(path.to_str().expect("utf-8")).expect("load");
    eventually("the tracks", || !engine.tracks().is_empty());
    engine
  }

  fn eventually(what: &str, read: impl Fn() -> bool) {
    let deadline = Instant::now() + test_support::WAIT;
    while Instant::now() < deadline {
      if read() {
        return;
      }
      std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("timed out waiting for {what}");
  }

  fn selected(engine: &Engine, kind: TrackKind) -> Option<i64> {
    tracks::selected_id(&engine.tracks(), kind)
  }

  #[test]
  fn the_audio_key_cycles_with_wrap_around_and_names_the_track() {
    let Some((full, _)) = fixture() else {
      return;
    };
    let engine = engine_with(&full);
    eventually("audio 1", || selected(&engine, TrackKind::Audio) == Some(1));
    assert_eq!(engine.cycle_audio().as_deref(), Some("Audio 2/2: German"));
    eventually("audio 2", || selected(&engine, TrackKind::Audio) == Some(2));
    assert_eq!(engine.cycle_audio().as_deref(), Some("Audio 1/2: English"));
    eventually("audio 1 again", || {
      selected(&engine, TrackKind::Audio) == Some(1)
    });
  }

  #[test]
  fn the_toggle_key_keeps_the_chosen_subtitle_track() {
    let Some((full, _)) = fixture() else {
      return;
    };
    let engine = engine_with(&full);
    engine.select_subtitle(Some(2)).expect("sid");
    eventually("sid 2", || {
      selected(&engine, TrackKind::Subtitle) == Some(2)
    });
    assert_eq!(engine.toggle_subtitles().as_deref(), Some("Subtitles off"));
    eventually("subtitles off", || {
      selected(&engine, TrackKind::Subtitle).is_none()
    });
    assert_eq!(
      engine.toggle_subtitles().as_deref(),
      Some("Subtitles: German")
    );
    eventually("sid 2 back", || {
      selected(&engine, TrackKind::Subtitle) == Some(2)
    });
  }

  #[test]
  fn the_subtitle_key_cycles_through_the_tracks_then_off() {
    let Some((full, _)) = fixture() else {
      return;
    };
    let engine = engine_with(&full);
    engine.select_subtitle(None).expect("sid");
    eventually("subtitles off", || {
      selected(&engine, TrackKind::Subtitle).is_none()
    });
    let expected = [
      ("Subtitles: English", Some(1)),
      ("Subtitles: German", Some(2)),
      ("Subtitles off", None),
      ("Subtitles: English", Some(1)),
    ];
    for (message, id) in expected {
      assert_eq!(engine.cycle_subtitle().as_deref(), Some(message));
      eventually(message, || selected(&engine, TrackKind::Subtitle) == id);
    }
  }

  #[test]
  fn an_external_subtitle_is_cycled_and_a_file_without_tracks_says_so() {
    let Some((full, plain)) = fixture() else {
      return;
    };
    // The engine has no render context here, so only a file with sound loads; the video-only copy gets no tracks.
    let engine = engine_with(&full);
    let extra = plain.with_file_name("deu.srt");
    engine
      .add_subtitle(extra.to_str().expect("utf-8"))
      .expect("sub-add");
    eventually("the added file", || {
      selected(&engine, TrackKind::Subtitle) == Some(3)
    });
    assert_eq!(engine.cycle_subtitle().as_deref(), Some("Subtitles off"));
    eventually("off", || selected(&engine, TrackKind::Subtitle).is_none());
    assert_eq!(
      engine.cycle_subtitle().as_deref(),
      Some("Subtitles: English")
    );
    eventually("first", || {
      selected(&engine, TrackKind::Subtitle) == Some(1)
    });
    assert_eq!(engine.toggle_subtitles().as_deref(), Some("Subtitles off"));
    eventually("hidden", || {
      selected(&engine, TrackKind::Subtitle).is_none()
    });
    assert_eq!(
      engine.toggle_subtitles().as_deref(),
      Some("Subtitles: English")
    );
    let nothing = Engine::with_hwdec(super::super::hwdec::HwDecoding::Software).expect("engine");
    assert_eq!(nothing.toggle_subtitles().as_deref(), Some("No subtitles"));
    assert_eq!(nothing.cycle_subtitle().as_deref(), Some("No subtitles"));
    assert_eq!(nothing.cycle_audio().as_deref(), Some("No audio tracks"));
  }

  #[test]
  fn quick_presses_build_on_each_other_without_waiting_for_mpv() {
    let Some((full, _)) = fixture() else {
      return;
    };
    let engine = engine_with(&full);
    engine.select_subtitle(Some(1)).expect("sid");
    eventually("sid 1", || {
      selected(&engine, TrackKind::Subtitle) == Some(1)
    });
    assert_eq!(engine.toggle_subtitles().as_deref(), Some("Subtitles off"));
    assert_eq!(
      engine.toggle_subtitles().as_deref(),
      Some("Subtitles: English")
    );
    assert_eq!(
      engine.cycle_subtitle().as_deref(),
      Some("Subtitles: German")
    );
    assert_eq!(engine.cycle_audio().as_deref(), Some("Audio 2/2: German"));
    assert_eq!(engine.cycle_audio().as_deref(), Some("Audio 1/2: English"));
    eventually("the last choices", || {
      selected(&engine, TrackKind::Subtitle) == Some(2)
        && selected(&engine, TrackKind::Audio) == Some(1)
    });
  }

  #[test]
  fn a_new_file_forgets_the_remembered_subtitle() {
    let Some((full, _)) = fixture() else {
      return;
    };
    let context = gtk::glib::MainContext::new();
    let _guard = context.acquire().expect("main context");
    context
      .with_thread_default(|| {
        let engine = engine_with(&full);
        engine.last_subtitle.set(Some(2));
        engine.pending_subtitle.set(Some(Some(2)));
        engine.load(full.to_str().expect("utf-8")).expect("load");
        let deadline = Instant::now() + test_support::WAIT;
        while engine.last_subtitle.get().is_some() && Instant::now() < deadline {
          context.iteration(false);
          std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(engine.last_subtitle.get(), None);
        assert_eq!(engine.pending_subtitle.get(), None);
      })
      .expect("thread default");
  }
}
