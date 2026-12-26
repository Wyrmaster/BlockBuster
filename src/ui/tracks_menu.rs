//! The track button of the control bar: one menu button whose popover lists the audio tracks, the subtitle tracks
//! (with "Off") and "Add subtitle file...". The list is read from mpv each time the popover opens, so it always
//! matches the loaded file, sidecar subtitles included. It is a GTK menu model with radio actions, so the arrow keys,
//! Enter and Esc work inside it without code here.

use std::cell::RefCell;
use std::path::Path;
use std::rc::{Rc, Weak};

use gtk::prelude::*;
use gtk::{gio, glib};

use super::osd::Osd;
use crate::player::engine::Engine;
use crate::player::subtitle_files::{self, SUBTITLE_EXTENSIONS};
use crate::player::tracks::{self, Track, TrackKind};

const ACTIONS: &str = "tracks";
/// How long mpv gets to add a subtitle file before the track list is checked.
const CONFIRM_AFTER: std::time::Duration = std::time::Duration::from_millis(400);

pub struct TracksMenu {
  button: gtk::MenuButton,
}

impl TracksMenu {
  pub fn new(engine: &Rc<Engine>, osd: &Rc<Osd>) -> Self {
    let menu = gio::Menu::new();
    let inner = Rc::new(Inner {
      engine: Rc::downgrade(engine),
      osd: osd.clone(),
      menu: menu.clone(),
      audio: radio("audio"),
      subtitle: radio("subtitle"),
      tracks: RefCell::new(Vec::new()),
    });
    let button = gtk::MenuButton::builder()
      .icon_name("media-view-subtitles-symbolic")
      .tooltip_text("Audio and subtitles")
      .menu_model(&menu)
      .direction(gtk::ArrowType::Up)
      .focus_on_click(false)
      .css_classes(["flat", "circular"])
      .build();
    button.insert_action_group(ACTIONS, Some(&inner.actions()));
    let opening = inner.clone();
    button.set_create_popup_func(move |_| opening.refresh());
    Self { button }
  }

  pub fn widget(&self) -> &gtk::MenuButton {
    &self.button
  }

  /// True while the popover is open: the control bar stays.
  pub fn open(&self) -> bool {
    self.button.is_active()
  }
}

struct Inner {
  engine: Weak<Engine>,
  osd: Rc<Osd>,
  menu: gio::Menu,
  audio: gio::SimpleAction,
  subtitle: gio::SimpleAction,
  /// The tracks the menu shows, to name the chosen one in the message.
  tracks: RefCell<Vec<Track>>,
}

fn radio(name: &str) -> gio::SimpleAction {
  gio::SimpleAction::new_stateful(name, Some(glib::VariantTy::STRING), &"".to_variant())
}

impl Inner {
  fn actions(self: &Rc<Self>) -> gio::SimpleActionGroup {
    let group = gio::SimpleActionGroup::new();
    let this = self.clone();
    self.audio.connect_activate(move |_, parameter| {
      if let Some(id) = parameter.and_then(state_of) {
        this.choose_audio(id);
      }
    });
    let this = self.clone();
    self.subtitle.connect_activate(move |_, parameter| {
      if let Some(text) = parameter.and_then(glib::Variant::str) {
        this.choose_subtitle(tracks::parse_state(text));
      }
    });
    let add = gio::SimpleAction::new("add-subtitle", None);
    let this = self.clone();
    add.connect_activate(move |_, _| this.ask_for_subtitle_file());
    group.add_action(&self.audio);
    group.add_action(&self.subtitle);
    group.add_action(&add);
    group
  }

  /// Reads the track list again and rebuilds the entries; the radio states follow the selected tracks.
  fn refresh(&self) {
    let Some(engine) = self.engine.upgrade() else {
      return;
    };
    let tracks = engine.tracks();
    fill(&self.menu, &tracks);
    let audio = tracks::selected_id(&tracks, TrackKind::Audio);
    let subtitle = tracks::selected_id(&tracks, TrackKind::Subtitle);
    self
      .audio
      .set_state(&tracks::state_text(audio).to_variant());
    self
      .subtitle
      .set_state(&tracks::state_text(subtitle).to_variant());
    *self.tracks.borrow_mut() = tracks;
  }

  fn choose_audio(&self, id: i64) {
    let Some(engine) = self.engine.upgrade() else {
      return;
    };
    if let Err(error) = engine.select_audio(id) {
      glib::g_warning!("blockbuster", "cannot select the audio track: {error}");
      return;
    }
    self
      .audio
      .set_state(&tracks::state_text(Some(id)).to_variant());
    let label = self.label_of(TrackKind::Audio, Some(id));
    self.osd.show(&tracks::audio_message(&label));
  }

  fn choose_subtitle(&self, id: Option<i64>) {
    let Some(engine) = self.engine.upgrade() else {
      return;
    };
    if let Err(error) = engine.select_subtitle(id) {
      glib::g_warning!("blockbuster", "cannot select the subtitle track: {error}");
      return;
    }
    self
      .subtitle
      .set_state(&tracks::state_text(id).to_variant());
    let label = self.label_of(TrackKind::Subtitle, id);
    self.osd.show(&tracks::subtitle_message(&label));
  }

  fn label_of(&self, kind: TrackKind, id: Option<i64>) -> String {
    let tracks = self.tracks.borrow();
    id.and_then(|id| {
      tracks
        .iter()
        .find(|track| track.kind == kind && track.id == id)
    })
    .map_or_else(|| tracks::OFF_LABEL.to_string(), Track::label)
  }

  fn ask_for_subtitle_file(self: &Rc<Self>) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Subtitles"));
    for extension in SUBTITLE_EXTENSIONS {
      filter.add_suffix(extension);
    }
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder()
      .title("Add subtitle file")
      .filters(&filters)
      .build();
    let parent = gio::Application::default()
      .and_downcast::<gtk::Application>()
      .and_then(|app| app.active_window());
    let this = self.clone();
    dialog.open(parent.as_ref(), gio::Cancellable::NONE, move |result| {
      let Some(path) = result.ok().and_then(|file| file.path()) else {
        return;
      };
      if let Some(engine) = this.engine.upgrade() {
        add_subtitle_file(&engine, &this.osd, &path);
      }
    });
  }
}

fn state_of(parameter: &glib::Variant) -> Option<i64> {
  tracks::parse_state(parameter.str()?)
}

/// Loads a subtitle file for the current video and says so (also used by the drop of a file on the window).
pub fn add_subtitle_file(engine: &Rc<Engine>, osd: &Rc<Osd>, path: &Path) {
  if !engine.has_file() {
    osd.show("Open a video first");
    return;
  }
  let name = subtitle_files::file_name(&path.to_string_lossy());
  let queued = match path.to_str() {
    Some(text) if path.is_file() => {
      let before = subtitle_count(engine);
      engine
        .add_subtitle(text)
        .map(|()| before)
        .map_err(|error| error.to_string())
    }
    _ => Err("not a readable file".to_string()),
  };
  match queued {
    Ok(before) => confirm_later(engine, osd, name, before),
    Err(reason) => report_failure(osd, &name, &reason),
  }
}

fn report_failure(osd: &Osd, name: &str, reason: &str) {
  glib::g_warning!(
    "blockbuster",
    "cannot add the subtitle file {name}: {reason}"
  );
  osd.show(&format!("Cannot add {name}"));
}

fn subtitle_count(engine: &Engine) -> usize {
  tracks::of_kind(&engine.tracks(), TrackKind::Subtitle).len()
}

/// mpv adds the file in its own time and may reject it (not a subtitle format): the message waits until the track list
/// shows whether a track came.
fn confirm_later(engine: &Rc<Engine>, osd: &Rc<Osd>, name: String, before: usize) {
  let (engine, osd) = (Rc::downgrade(engine), osd.clone());
  glib::timeout_add_local_once(CONFIRM_AFTER, move || {
    let Some(engine) = engine.upgrade() else {
      return;
    };
    if subtitle_count(&engine) > before {
      osd.show(&tracks::subtitle_message(&name));
    } else {
      report_failure(&osd, &name, "mpv did not accept the file");
    }
  });
}

/// The entries of the popover: an "Audio" and a "Subtitles" section when there is anything to choose, and the
/// button to add a subtitle file.
fn fill(menu: &gio::Menu, tracks: &[Track]) {
  menu.remove_all();
  let audio = tracks::of_kind(tracks, TrackKind::Audio);
  if !audio.is_empty() {
    menu.append_section(Some("Audio"), &entries("audio", &audio, false));
  }
  let subtitles = tracks::of_kind(tracks, TrackKind::Subtitle);
  menu.append_section(Some("Subtitles"), &entries("subtitle", &subtitles, true));
  let add = gio::Menu::new();
  add.append(Some("Add subtitle file..."), Some("tracks.add-subtitle"));
  menu.append_section(None, &add);
}

fn entries(action: &str, list: &[&Track], with_off: bool) -> gio::Menu {
  let section = gio::Menu::new();
  if with_off {
    section.append(
      Some(tracks::OFF_LABEL),
      Some(&format!("tracks.{action}::no")),
    );
  }
  for track in list {
    let target = format!("tracks.{action}::{}", track.id);
    section.append(Some(&track.label()), Some(&target));
  }
  section
}
