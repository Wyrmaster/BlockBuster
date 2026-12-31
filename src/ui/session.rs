//! The playing session: which file of the playlist plays, what happens when it ends, and the resume position and
//! tracks saved per file. The playlist model (`playlist`) and the resume file (`store::resume`) hold the data; this
//! wires them to the engine and the playlist panel. The resume file is cached (`ResumeCache`) and re-read
//! when its modification time changes, so "Clear saved positions" in the preferences takes effect at once.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gtk::glib;
use gtk::prelude::*;

use super::osd::Osd;
use super::playlist_panel::{PanelState, PlaylistPanel, Request};
use super::session_rules::{
  self, after_remove, decode_track, encode_track, gave_up, key_text, may_record, tracks_settled,
  RemoveEffect, SaveGate, StopPlan, TrackChoice,
};
use crate::media_files;
use crate::player::engine::Engine;
use crate::player::engine_events::PlayerEvent;
use crate::player::tracks::{self, TrackKind};
use crate::playlist::Playlist;
use crate::store::config::Config;
use crate::store::resume::{ResumeStore, SAVE_INTERVAL_SECS};
use crate::store::resume_cache::{ResumeCache, ResumeSwitch};

const LOG_DOMAIN: &str = "blockbuster";
/// A burst of seeks (key repeat, dragging) is saved once, this long after the last one.
const SEEK_SAVE_DELAY: Duration = Duration::from_millis(500);

thread_local! {
  static CURRENT: RefCell<Option<Rc<Session>>> = const { RefCell::new(None) };
}

/// The file mpv has loaded, as far as the resume file is concerned.
struct Loaded {
  key: String,
  at: Instant,
  /// Played to the end: nothing more is saved for it until the user seeks again.
  finished: bool,
  /// The saved positions were cleared: nothing is saved for it until the next load.
  blocked: bool,
  /// Where the resume seek of this load goes to; no position is recorded before it has arrived.
  resume_target: Option<f64>,
}

pub struct Session {
  engine: Weak<Engine>,
  playlist: RefCell<Playlist>,
  panel: Rc<PlaylistPanel>,
  /// The split view that shows and hides the playlist panel.
  split: glib::WeakRef<adw::OverlaySplitView>,
  loaded: RefCell<Option<Loaded>>,
  seek_save_pending: Cell<bool>,
  /// Stop came while a file was still loading: when mpv reports it loaded it is rewound and paused instead of resumed.
  stop_on_load: Cell<bool>,
  /// The file `start` asked mpv for, until mpv reports it loaded or failed: the path as the file system has it.
  attempting: RefCell<Option<PathBuf>>,
  /// Loads that failed in a row.
  failures: Cell<usize>,
  /// Counts the opens; a folder listing that finishes after another open is dropped.
  open_count: Cell<u64>,
  cache: RefCell<ResumeCache>,
  switch: RefCell<ResumeSwitch>,
}

/// Creates the session for `engine`, puts the playlist panel into `split` and starts the save timer.
pub fn install(engine: &Rc<Engine>, split: &adw::OverlaySplitView) -> Rc<Session> {
  let session = Rc::new_cyclic(|weak: &Weak<Session>| {
    let sink = weak.clone();
    let panel = PlaylistPanel::new(Rc::new(move |request| {
      if let Some(session) = sink.upgrade() {
        session.request(request);
      }
    }));
    Session {
      engine: Rc::downgrade(engine),
      playlist: RefCell::new(Playlist::new(time_seed())),
      panel,
      split: split.downgrade(),
      loaded: RefCell::new(None),
      seek_save_pending: Cell::new(false),
      stop_on_load: Cell::new(false),
      attempting: RefCell::new(None),
      failures: Cell::new(0),
      open_count: Cell::new(0),
      cache: RefCell::new(ResumeCache::new(ResumeStore::default_path())),
      switch: RefCell::new(ResumeSwitch::new()),
    }
  });
  split.set_sidebar(Some(session.panel.widget()));
  session.clean(false);
  session.connect(engine);
  CURRENT.with_borrow_mut(|current| *current = Some(session.clone()));
  session
}

/// Opens files and folders as a new playlist (command line, open dialogs).
pub fn open(paths: &[PathBuf]) {
  with_session(|session| session.open(paths, true));
}

pub fn next() {
  with_session(|session| session.request(Request::Next));
}

pub fn previous() {
  with_session(|session| session.request(Request::Previous));
}

/// The "Show or hide playlist" key (FR-19).
pub fn toggle_playlist() {
  with_session(|session| {
    if let Some(split) = session.split.upgrade() {
      split.set_show_sidebar(!split.shows_sidebar());
    }
  });
}

/// The Stop button, key and MPRIS Stop: pauses and rewinds the loaded file to its first position. The file, the
/// playlist and the current item stay; the old position is not kept for resume. Does nothing without a loaded file.
pub fn stop() {
  with_session(|session| session.stop_playback());
}

/// Whether the previous and the next button have an item to go to, as `(previous, next)`. Both are false while
/// nothing is current (nothing opened yet), and when there is no session.
pub fn neighbours() -> (bool, bool) {
  CURRENT.with_borrow(|current| {
    current.as_ref().map_or((false, false), |session| {
      let playlist = session.playlist.borrow();
      (playlist.has_previous(), playlist.has_next())
    })
  })
}

/// Saves the position and tracks one last time when the window closes.
pub fn save_on_close(window: &adw::ApplicationWindow) {
  window.connect_close_request(|_| {
    glib::g_debug!(LOG_DOMAIN, "window closes: saving");
    with_session(|session| session.save_now());
    glib::Propagation::Proceed
  });
}

/// Saves the position and tracks one last time and lets go of the session (application shutdown).
pub fn shutdown() {
  match CURRENT.with_borrow_mut(Option::take) {
    Some(session) => session.save_now(),
    None => glib::g_debug!(LOG_DOMAIN, "shutdown without a session: nothing to save"),
  }
}

/// "Clear saved positions": empties the resume file and keeps the file that plays now from being recorded again until
/// the next file loads.
pub fn clear_resume() {
  with_session(|session| session.clear_resume());
}

/// "Clean up saved positions now" (FR-17): applies the age and watched limits at once and returns how many saved
/// positions were removed. The video that plays now keeps its position while it is below the watched limit.
pub fn clean_resume() -> usize {
  let session = CURRENT.with_borrow(Clone::clone);
  session.map_or(0, |session| session.clean(true))
}

/// FR-16: exactly one path that is a file (not a folder, not a subtitle), and the switch is on.
fn folder_siblings_wanted(paths: &[PathBuf], items: &[PathBuf]) -> bool {
  session_rules::wants_siblings(
    paths.len(),
    items.len(),
    paths.first().is_some_and(|path| path.is_dir()),
  ) && FOLDER_SIBLINGS.get()
}

thread_local! {
  /// The "Load other videos from the same folder" switch, read on every open (FR-16); the preferences keep it current.
  static FOLDER_SIBLINGS: Cell<bool> = const { Cell::new(true) };
}

/// For the preferences: the switch takes effect with the next open.
pub fn set_folder_siblings(on: bool) {
  FOLDER_SIBLINGS.set(on);
}

fn with_session(action: impl FnOnce(&Rc<Session>)) {
  let session = CURRENT.with_borrow(Clone::clone);
  match session {
    Some(session) => action(&session),
    None => glib::g_debug!(LOG_DOMAIN, "no session"),
  }
}

fn time_seed() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(1, |elapsed| elapsed.as_nanos() as u64)
}

fn unix_now() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |elapsed| elapsed.as_secs())
}

/// The key of a file in the resume file: its canonical path (a URL or a vanished file keeps its text), in a form that
/// also holds for file names that are not UTF-8.
pub fn resume_key(path: &Path) -> String {
  key_text(&std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()))
}

thread_local! {
  static OSD: RefCell<Option<Rc<Osd>>> = const { RefCell::new(None) };
}

/// The on-screen message the session reports to (set where the OSD is made).
pub fn set_osd(osd: Rc<Osd>) {
  OSD.with_borrow_mut(|slot| *slot = Some(osd));
}

fn notice(text: &str) {
  OSD.with_borrow(|slot| {
    if let Some(osd) = slot {
      osd.show(text);
    }
  });
}

impl Session {
  fn connect(self: &Rc<Self>, engine: &Engine) {
    let session = Rc::downgrade(self);
    engine.on_load(move |path| {
      if let Some(session) = session.upgrade() {
        session.on_loaded(path);
      }
    });
    let session = Rc::downgrade(self);
    engine.on_event(move |event| {
      if let Some(session) = session.upgrade() {
        session.on_event(event);
      }
    });
    let session = Rc::downgrade(self);
    glib::timeout_add_seconds_local(SAVE_INTERVAL_SECS as u32, move || {
      let Some(session) = session.upgrade() else {
        return glib::ControlFlow::Break;
      };
      session.on_timer();
      glib::ControlFlow::Continue
    });
  }

  fn engine(&self) -> Option<Rc<Engine>> {
    self.engine.upgrade()
  }

  fn resume_enabled(&self) -> bool {
    self.switch.borrow_mut().enabled()
  }

  /// `siblings` is false for a drop on an empty playlist: it opens the dropped files and nothing else (AC-19.3).
  fn open(self: &Rc<Self>, paths: &[PathBuf], siblings: bool) {
    let items = media_files::expand(paths);
    if items.is_empty() {
      glib::g_debug!(
        LOG_DOMAIN,
        "nothing to play in {} opened path(s)",
        paths.len()
      );
      return;
    }
    let wanted = folder_siblings_wanted(paths, &items);
    let siblings_of = session_rules::queue_siblings(siblings, wanted).then(|| items[0].clone());
    {
      let mut playlist = self.playlist.borrow_mut();
      playlist.set_items(items);
      if playlist.shuffle() {
        let start = session_rules::random_start(playlist.len(), time_seed());
        playlist.select(start);
        playlist.set_shuffle(true);
      }
    }
    self.open_count.set(self.open_count.get() + 1);
    self.play_current();
    if let Some(opened) = siblings_of {
      self.queue_siblings(opened);
    }
  }

  /// Lists the folder of `opened` on a worker thread, so playback has started already, and fills the playlist
  /// around it when the listing returns (FR-16). A result that arrives after another open is dropped.
  fn queue_siblings(self: &Rc<Self>, opened: PathBuf) {
    let generation = self.open_count.get();
    let session = Rc::downgrade(self);
    glib::spawn_future_local(async move {
      let path = opened.clone();
      let listing = gtk::gio::spawn_blocking(move || media_files::siblings_of(&path)).await;
      if let (Some(session), Ok(Some((items, index)))) = (session.upgrade(), listing) {
        session.fill_siblings(generation, &opened, items, index);
      }
    });
  }

  /// Replaces the one-item list by the folder's files with the opened file still current; playback is untouched.
  fn fill_siblings(&self, generation: u64, opened: &Path, items: Vec<PathBuf>, index: usize) {
    let unchanged = {
      let playlist = self.playlist.borrow();
      self.open_count.get() == generation
        && playlist.items() == [opened]
        && playlist.current_index().is_some()
    };
    if !unchanged {
      glib::g_debug!(LOG_DOMAIN, "folder listing of {} dropped", opened.display());
      return;
    }
    self.playlist.borrow_mut().set_items_around(items, index);
    self.refresh_panel();
  }

  fn request(self: &Rc<Self>, request: Request) {
    match request {
      Request::Play(index) => self.play_index(index),
      Request::Remove(index) => self.remove(index),
      Request::Move { from, to } => {
        self.playlist.borrow_mut().move_item(from, to);
        self.refresh_panel();
      }
      Request::Insert { at, paths } => self.insert(at, &paths),
      Request::Next => self.step(true),
      Request::Previous => self.step(false),
      Request::CycleRepeat => {
        let mut playlist = self.playlist.borrow_mut();
        let repeat = playlist.repeat().cycle();
        playlist.set_repeat(repeat);
        drop(playlist);
        self.refresh_panel();
      }
      Request::ToggleShuffle => {
        let mut playlist = self.playlist.borrow_mut();
        let shuffle = !playlist.shuffle();
        playlist.set_shuffle(shuffle);
        drop(playlist);
        self.refresh_panel();
      }
    }
  }

  /// Files or folders dropped on the playlist: their media files join the list at `at` (other file types are ignored)
  /// and the playing video keeps playing. An empty playlist opens them like the Open dialog does.
  fn insert(self: &Rc<Self>, at: usize, paths: &[PathBuf]) {
    let items = media_files::media_in(paths);
    if items.is_empty() {
      return;
    }
    if self.playlist.borrow().is_empty() {
      self.open(&items, false);
      return;
    }
    self.playlist.borrow_mut().insert_at(at, items);
    self.refresh_panel();
  }

  fn play_index(&self, index: usize) {
    if self.playlist.borrow_mut().select(index) {
      self.play_current();
    }
  }

  /// Removing the playing item starts the one that follows it; removing the last one stops playback.
  fn remove(&self, index: usize) {
    let (was_current, remaining) = {
      let mut playlist = self.playlist.borrow_mut();
      let was_current = playlist.current_index() == Some(index);
      if !playlist.remove(index) {
        return;
      }
      (was_current, playlist.items().len())
    };
    match after_remove(was_current, remaining) {
      RemoveEffect::Nothing => {}
      RemoveEffect::PlayCurrent => self.play_current(),
      RemoveEffect::Stop => self.unload(),
    }
    self.refresh_panel();
  }

  /// Stop: pause and seek to the very first position (the same exact seek as the keyboard). The position that was
  /// reached is not kept: the file reopens from its start.
  fn stop_playback(&self) {
    let Some(engine) = self.engine() else {
      return;
    };
    let loading = self.attempting.borrow().is_some();
    let plan = session_rules::stop_plan(loading, engine.has_file());
    glib::g_debug!(LOG_DOMAIN, "stop: loading={loading} plan={plan:?}");
    match plan {
      StopPlan::Ignore => {}
      StopPlan::RewindNow => self.rewind(&engine),
      StopPlan::WaitForLoad { pause_now } => {
        self.stop_on_load.set(true);
        if pause_now {
          pause(&engine);
        }
      }
    }
  }

  fn rewind(&self, engine: &Engine) {
    // The track choice is kept; the position is overwritten with 0 right after.
    self.save_now();
    self.mark_finished();
    pause(engine);
    engine.seek_absolute(0.0);
  }

  /// Unloads the file (the last playing item was removed).
  fn unload(&self) {
    self.save_now();
    *self.loaded.borrow_mut() = None;
    *self.attempting.borrow_mut() = None;
    self.stop_on_load.set(false);
    if let Some(engine) = self.engine() {
      log_failure(engine.stop());
    }
  }

  /// Next or previous button and key. Previous with nothing before restarts the current file.
  fn step(&self, forward: bool) {
    let target = {
      let mut playlist = self.playlist.borrow_mut();
      let item = if forward {
        playlist.next()
      } else {
        playlist.previous()
      };
      item.map(Path::to_path_buf)
    };
    match target {
      Some(path) => self.start(&path),
      None if !forward => self.restart_current(),
      None => {}
    }
  }

  fn restart_current(&self) {
    if let Some(engine) = self.engine() {
      engine.seek_absolute(0.0);
    }
  }

  fn play_current(&self) {
    let current = self.playlist.borrow().current().map(Path::to_path_buf);
    if let Some(path) = current {
      self.start(&path);
    }
  }

  /// Loads `path` (also when it is the file that plays now) after saving where the previous one stopped.
  fn start(&self, path: &Path) {
    self.save_now();
    *self.loaded.borrow_mut() = None;
    self.stop_on_load.set(false);
    let Some(engine) = self.engine() else {
      return;
    };
    let target = path.to_string_lossy();
    glib::g_debug!(LOG_DOMAIN, "playing {target}");
    *self.attempting.borrow_mut() = Some(path.to_path_buf());
    if let Err(error) = engine.load_path(path) {
      glib::g_warning!(LOG_DOMAIN, "cannot load {target}: {error}");
      *self.attempting.borrow_mut() = None;
    }
    // mpv stays paused on the last frame of a file that ended (`keep-open`); the next file has to play.
    if let Err(error) = engine.handle().set_property("pause", false) {
      glib::g_warning!(LOG_DOMAIN, "cannot unpause: {error}");
    }
    self.refresh_panel();
  }

  fn refresh_panel(&self) {
    let playlist = self.playlist.borrow();
    self.show_title(playlist.current());
    self.panel.set_state(PanelState {
      items: playlist.items().to_vec(),
      current: playlist.current_index(),
      repeat: playlist.repeat(),
      shuffle: playlist.shuffle(),
    });
  }

  /// FR-20: the window title names the current video.
  fn show_title(&self, current: Option<&Path>) {
    let window = self.panel.widget().root().and_downcast::<gtk::Window>();
    if let Some(window) = window {
      let title = session_rules::window_title(current, crate::app::APP_NAME);
      glib::g_debug!(LOG_DOMAIN, "title {title}");
      window.set_title(Some(&title));
    }
  }

  fn on_event(self: &Rc<Self>, event: PlayerEvent) {
    glib::g_debug!(LOG_DOMAIN, "player event {event:?}");
    match event {
      PlayerEvent::EndOfFile => self.on_end(),
      PlayerEvent::Paused => self.save_now(),
      PlayerEvent::Seeked => self.on_seeked(),
      PlayerEvent::LoadFailed => self.on_load_failed(),
      PlayerEvent::NoVideoDecoder => notice(session_rules::NO_DECODER_NOTICE),
    }
  }

  /// The file played to its end: its saved position goes (it starts over next time, FR-17), and the next item plays
  /// (a replay with repeat one).
  fn on_end(&self) {
    self.forget_finished();
    let next = self
      .playlist
      .borrow_mut()
      .next_on_end()
      .map(Path::to_path_buf);
    if let Some(path) = next {
      self.start(&path);
    }
  }

  /// mpv could not play the file: say so and go on with the next item, until every item has failed once.
  fn on_load_failed(&self) {
    let Some(failed) = self.attempting.borrow_mut().take() else {
      glib::g_debug!(LOG_DOMAIN, "load error without a load under way");
      return;
    };
    let name = failed
      .file_name()
      .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    notice(&if name.is_empty() {
      "Cannot play the file".to_string()
    } else {
      format!("Cannot play {name}")
    });
    let failures = self.failures.get() + 1;
    self.failures.set(failures);
    if gave_up(failures, self.playlist.borrow().len()) {
      self.failures.set(0);
      return;
    }
    let next = self.playlist.borrow_mut().next().map(Path::to_path_buf);
    match next {
      Some(path) => self.start(&path),
      None => self.failures.set(0),
    }
  }

  /// Marks the loaded file as finished (nothing is saved for it until the user seeks again) and returns its key,
  /// unless it was finished already or the saved positions were cleared.
  fn finish_loaded(&self) -> Option<String> {
    let mut loaded = self.loaded.borrow_mut();
    let loaded = loaded.as_mut().filter(|loaded| !loaded.finished)?;
    loaded.finished = true;
    (!loaded.blocked).then(|| loaded.key.clone())
  }

  /// Stop: the file is rewound, and the position 0 is saved so it reopens from its start.
  fn mark_finished(&self) {
    if let Some(key) = self.finish_loaded().filter(|_| self.resume_enabled()) {
      self.record(&key, 0.0, None);
    }
  }

  /// The file played to its end: its entry is dropped.
  fn forget_finished(&self) {
    let Some(key) = self.finish_loaded().filter(|_| self.resume_enabled()) else {
      return;
    };
    if let Err(error) = self.cache.borrow_mut().forget(&key) {
      glib::g_warning!(LOG_DOMAIN, "could not drop the saved position: {error}");
    }
  }

  fn on_seeked(self: &Rc<Self>) {
    if let Some(loaded) = self.loaded.borrow_mut().as_mut() {
      loaded.finished = false;
    }
    if self.seek_save_pending.replace(true) {
      return;
    }
    let session = Rc::downgrade(self);
    glib::timeout_add_local_once(SEEK_SAVE_DELAY, move || {
      if let Some(session) = session.upgrade() {
        session.seek_save_pending.set(false);
        session.save_now();
      }
    });
  }

  fn on_timer(&self) {
    let playing = self.engine().is_some_and(|engine| !engine.is_paused());
    if playing {
      self.save_now();
    }
  }

  /// mpv has loaded `path`: continue where it was left and bring back the audio and subtitle track.
  fn on_loaded(&self, reported: &str) {
    if self.playlist.borrow().current_index().is_none() {
      glib::g_debug!(LOG_DOMAIN, "stale loaded event for {reported} ignored");
      return;
    }
    self.failures.set(0);
    let asked = self.attempting.borrow_mut().take();
    // mpv reports the name as text; the path asked for keeps it exact when it is the same file.
    let path = asked
      .filter(|asked| asked.to_string_lossy() == reported)
      .unwrap_or_else(|| PathBuf::from(reported));
    let key = resume_key(&path);
    let mut loaded = Loaded {
      key: key.clone(),
      at: Instant::now(),
      finished: false,
      blocked: false,
      resume_target: None,
    };
    let rewind = self.stop_on_load.replace(false);
    glib::g_debug!(LOG_DOMAIN, "loaded {reported}: rewind={rewind}");
    if self.resume_enabled() && !rewind {
      loaded.resume_target = self.resume(&key);
    }
    *self.loaded.borrow_mut() = Some(loaded);
    if let Some(engine) = self.engine().filter(|_| rewind) {
      self.rewind(&engine);
    }
  }

  /// Seeks to the saved position and restores the tracks; returns where the seek goes to.
  fn resume(&self, key: &str) -> Option<f64> {
    let engine = self.engine()?;
    let start = {
      let mut cache = self.cache.borrow_mut();
      let start = engine
        .duration()
        .and_then(|duration| cache.start_position(key, duration));
      if let Some(entry) = cache.entry(key) {
        restore_track(TrackKind::Audio, decode_track(entry.audio), &engine);
        restore_track(TrackKind::Subtitle, decode_track(entry.subtitle), &engine);
      }
      start
    };
    if let Some(start) = start {
      glib::g_debug!(LOG_DOMAIN, "resuming {key} at {start}");
      engine.seek_absolute(start);
    }
    start
  }

  fn record(&self, key: &str, position: f64, tracks: Option<(Option<i64>, Option<i64>)>) {
    let duration = self.engine().and_then(|engine| engine.duration());
    let rules = self.switch.borrow_mut().rules();
    let mut cache = self.cache.borrow_mut();
    cache.set_rules(rules);
    let result = cache.record(key, position, duration, tracks, unix_now());
    drop(cache);
    if let Err(error) = result {
      glib::g_warning!(LOG_DOMAIN, "could not save the resume position: {error}");
    }
  }

  /// Applies the FR-17 limits to the saved positions: from the config file when `fresh`, else as the cache last read
  /// it. Returns how many were removed.
  fn clean(&self, fresh: bool) -> usize {
    let rules = if fresh {
      Config::load().prune_rules()
    } else {
      self.switch.borrow_mut().rules()
    };
    let mut cache = self.cache.borrow_mut();
    cache.set_rules(rules);
    match cache.clean(unix_now()) {
      Ok(removed) => removed,
      Err(error) => {
        glib::g_warning!(LOG_DOMAIN, "could not clean the saved positions: {error}");
        0
      }
    }
  }

  fn clear_resume(&self) {
    if let Err(error) = self.cache.borrow_mut().clear() {
      glib::g_warning!(LOG_DOMAIN, "could not clear the saved positions: {error}");
    }
    if let Some(loaded) = self.loaded.borrow_mut().as_mut() {
      loaded.blocked = true;
    }
  }

  /// Saves the position (and, once settled, the tracks) of the loaded file; does nothing without resume.
  pub fn save_now(&self) {
    if !self.resume_enabled() {
      return;
    }
    let Some(engine) = self.engine() else {
      glib::g_debug!(LOG_DOMAIN, "cannot save: the player is gone");
      return;
    };
    let Some(position) = engine.position() else {
      return;
    };
    let (key, tracks_ready) = {
      let loaded = self.loaded.borrow();
      let Some(loaded) = loaded.as_ref() else {
        return;
      };
      let gate = SaveGate {
        finished: loaded.finished,
        blocked: loaded.blocked,
        resume_target: loaded.resume_target,
        position,
        since_load: loaded.at.elapsed(),
      };
      if !may_record(&gate) {
        return;
      }
      (loaded.key.clone(), tracks_settled(loaded.at.elapsed()))
    };
    let tracks = tracks_ready.then(|| selected_tracks(&engine));
    glib::g_debug!(LOG_DOMAIN, "saving {key} at {position}");
    self.record(&key, position, tracks);
  }
}

/// Pauses mpv.
fn pause(engine: &Engine) {
  if let Err(error) = engine.handle().set_property("pause", true) {
    glib::g_warning!(LOG_DOMAIN, "cannot pause: {error}");
  }
}

/// The stored form of the audio and subtitle track that are selected now.
fn selected_tracks(engine: &Engine) -> (Option<i64>, Option<i64>) {
  let all = engine.tracks();
  (
    encode_track(tracks::selected_id(&all, TrackKind::Audio)),
    encode_track(tracks::selected_id(&all, TrackKind::Subtitle)),
  )
}

fn restore_track(kind: TrackKind, choice: TrackChoice, engine: &Engine) {
  let result = match (kind, choice) {
    (_, TrackChoice::Default) => return,
    (TrackKind::Audio, TrackChoice::Off) => engine.deselect_audio(),
    (TrackKind::Audio, TrackChoice::Id(id)) => engine.select_audio(id),
    (_, TrackChoice::Off) => engine.select_subtitle(None),
    (_, TrackChoice::Id(id)) => engine.select_subtitle(Some(id)),
  };
  log_failure(result);
}

fn log_failure(result: crate::player::error::Result<()>) {
  if let Err(error) = result {
    glib::g_warning!(LOG_DOMAIN, "player command failed: {error}");
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_stored_off_switch_stops_the_folder_queueing() {
    let paths = [PathBuf::from("/a/b.mkv")];
    let items = paths.to_vec();
    set_folder_siblings(false);
    assert!(!folder_siblings_wanted(&paths, &items));
    set_folder_siblings(true);
    assert!(folder_siblings_wanted(&paths, &items));
  }

  #[test]
  fn an_existing_file_is_keyed_by_its_canonical_path() {
    let dir = std::env::temp_dir().join(format!("bb-session-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("a.mkv");
    std::fs::write(&file, b"").unwrap();
    let dotted = dir.join(".").join("a.mkv");
    assert_eq!(resume_key(&dotted), resume_key(&file));
    assert!(!resume_key(&file).contains("/./"));
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_missing_file_or_url_keeps_its_text() {
    assert_eq!(
      resume_key(Path::new("/no/such/file.mkv")),
      "/no/such/file.mkv"
    );
    assert_eq!(
      resume_key(Path::new("http://host/a.mkv")),
      "http://host/a.mkv"
    );
  }
}
