//! The playlist side panel (AC-5.2): the list with the current item marked, per row move up, move down and remove,
//! and a header with previous, next, repeat and shuffle. The panel owns no playlist state: it shows what `set_state`
//! gives it and reports what the user asks for as a `Request`; `session` carries them out.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::playlist::Repeat;

/// Height of the window's header bar, which covers the top of the content.
const HEADER_BAR_HEIGHT: i32 = 47;

/// What the user asked of the playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
  Play(usize),
  Remove(usize),
  Move { from: usize, to: usize },
  Next,
  Previous,
  CycleRepeat,
  ToggleShuffle,
}

/// Everything the panel shows.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelState {
  pub items: Vec<PathBuf>,
  pub current: Option<usize>,
  pub repeat: Repeat,
  pub shuffle: bool,
}

pub type Sink = Rc<dyn Fn(Request)>;

pub struct PlaylistPanel {
  root: gtk::Box,
  list: gtk::ListBox,
  repeat: gtk::Button,
  shuffle: gtk::ToggleButton,
  sink: Sink,
  /// Set while `set_state` changes the shuffle toggle, so that does not count as a click.
  updating: Cell<bool>,
}

impl PlaylistPanel {
  pub fn new(sink: Sink) -> Rc<Self> {
    let list = gtk::ListBox::builder()
      .selection_mode(gtk::SelectionMode::None)
      .activate_on_single_click(false)
      .css_classes(["navigation-sidebar"])
      .build();
    let scroller = gtk::ScrolledWindow::builder()
      .child(&list)
      .vexpand(true)
      .hscrollbar_policy(gtk::PolicyType::Never)
      .build();
    let repeat = icon_button("media-playlist-repeat-symbolic", "Repeat: off");
    let shuffle = gtk::ToggleButton::builder()
      .icon_name("media-playlist-shuffle-symbolic")
      .tooltip_text("Shuffle")
      .css_classes(["flat"])
      .build();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    // The header bar floats over the content (see `chrome`); keep the panel's own header clear of its buttons.
    root.set_margin_top(HEADER_BAR_HEIGHT);
    let panel = Rc::new(Self {
      root,
      list,
      repeat,
      shuffle,
      sink,
      updating: Cell::new(false),
    });
    panel.root.append(&panel.header());
    panel
      .root
      .append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    panel.root.append(&scroller);
    panel.connect_list();
    panel
  }

  pub fn widget(&self) -> &gtk::Box {
    &self.root
  }

  fn header(self: &Rc<Self>) -> gtk::Box {
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    header.set_margin_start(8);
    header.set_margin_end(8);
    header.set_margin_top(6);
    header.set_margin_bottom(6);
    let title = gtk::Label::builder()
      .label("Playlist")
      .css_classes(["heading"])
      .xalign(0.0)
      .hexpand(true)
      .build();
    let previous = icon_button("media-skip-backward-symbolic", "Previous (P)");
    let next = icon_button("media-skip-forward-symbolic", "Next (N)");
    self.connect_request(&previous, Request::Previous);
    self.connect_request(&next, Request::Next);
    self.connect_request(&self.repeat, Request::CycleRepeat);
    let panel = Rc::downgrade(self);
    self.shuffle.connect_toggled(move |_| {
      if let Some(panel) = panel.upgrade() {
        if !panel.updating.get() {
          (panel.sink)(Request::ToggleShuffle);
        }
      }
    });
    for widget in [&previous, &next, &self.repeat] {
      header.append(widget);
    }
    header.append(&self.shuffle);
    header.prepend(&title);
    header
  }

  fn connect_request(&self, button: &gtk::Button, request: Request) {
    let sink = self.sink.clone();
    button.connect_clicked(move |_| sink(request));
  }

  fn connect_list(self: &Rc<Self>) {
    let sink = self.sink.clone();
    self.list.connect_row_activated(move |_, row| {
      if let Ok(index) = usize::try_from(row.index()) {
        sink(Request::Play(index));
      }
    });
  }

  /// Shows `state` once the handler that asked for it has returned: the rows (and the buttons that were just clicked)
  /// are not replaced from inside their own signal handlers.
  pub fn set_state(self: &Rc<Self>, state: PanelState) {
    let panel = self.clone();
    glib::idle_add_local_once(move || panel.apply(&state));
  }

  fn apply(&self, state: &PanelState) {
    self.updating.set(true);
    self.shuffle.set_active(state.shuffle);
    self.updating.set(false);
    self.repeat.set_icon_name(repeat_icon(state.repeat));
    self
      .repeat
      .set_tooltip_text(Some(repeat_tooltip(state.repeat)));
    self.rebuild(state);
  }

  fn rebuild(&self, state: &PanelState) {
    self.list.remove_all();
    let count = state.items.len();
    for (index, path) in state.items.iter().enumerate() {
      let current = state.current == Some(index);
      self
        .list
        .append(&self.row(index, count, &display_name(path), current));
    }
  }

  fn row(&self, index: usize, count: usize, name: &str, current: bool) -> gtk::ListBoxRow {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let label = gtk::Label::builder()
      .label(name)
      .xalign(0.0)
      .hexpand(true)
      .ellipsize(gtk::pango::EllipsizeMode::Middle)
      .tooltip_text(name)
      .build();
    if current {
      label.add_css_class("accent");
      label.add_css_class("heading");
    }
    line.append(&label);
    let up = move_target(index, count, true);
    let down = move_target(index, count, false);
    self.row_button(
      &line,
      "go-up-symbolic",
      "Move up",
      up.map(|to| Request::Move { from: index, to }),
    );
    self.row_button(
      &line,
      "go-down-symbolic",
      "Move down",
      down.map(|to| Request::Move { from: index, to }),
    );
    self.row_button(
      &line,
      "edit-delete-symbolic",
      "Remove",
      Some(Request::Remove(index)),
    );
    gtk::ListBoxRow::builder().child(&line).build()
  }

  fn row_button(&self, line: &gtk::Box, icon: &str, tooltip: &str, request: Option<Request>) {
    let button = icon_button(icon, tooltip);
    match request {
      Some(request) => self.connect_request(&button, request),
      None => button.set_sensitive(false),
    }
    line.append(&button);
  }
}

fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
  gtk::Button::builder()
    .icon_name(icon)
    .tooltip_text(tooltip)
    .css_classes(["flat"])
    .focus_on_click(false)
    .build()
}

/// The toggle for the header bar; it follows the panel's visibility both ways.
pub fn toggle_button(split: &adw::OverlaySplitView) -> gtk::ToggleButton {
  let button = gtk::ToggleButton::builder()
    .icon_name("view-list-symbolic")
    .tooltip_text("Playlist")
    .build();
  split
    .bind_property("show-sidebar", &button, "active")
    .bidirectional()
    .sync_create()
    .build();
  button
}

fn repeat_icon(repeat: Repeat) -> &'static str {
  match repeat {
    Repeat::Off => "media-playlist-repeat-symbolic",
    Repeat::One => "media-playlist-repeat-song-symbolic",
    Repeat::All => "media-playlist-repeat-symbolic",
  }
}

pub fn repeat_tooltip(repeat: Repeat) -> &'static str {
  match repeat {
    Repeat::Off => "Repeat: off",
    Repeat::One => "Repeat: one",
    Repeat::All => "Repeat: all",
  }
}

/// The file name of an item, or the whole text for a path without one (a URL).
fn display_name(path: &std::path::Path) -> String {
  path
    .file_name()
    .map_or_else(|| path.to_string_lossy(), |name| name.to_string_lossy())
    .into_owned()
}

/// Where the item at `index` goes when moved one place up or down; `None` at the ends of the list.
pub fn move_target(index: usize, count: usize, up: bool) -> Option<usize> {
  if up {
    index.checked_sub(1)
  } else {
    (index + 1 < count).then_some(index + 1)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::path::Path;

  #[test]
  fn moves_stop_at_the_ends() {
    assert_eq!(move_target(0, 3, true), None);
    assert_eq!(move_target(1, 3, true), Some(0));
    assert_eq!(move_target(1, 3, false), Some(2));
    assert_eq!(move_target(2, 3, false), None);
    assert_eq!(move_target(0, 0, false), None);
  }

  #[test]
  fn rows_show_the_file_name_or_the_whole_url() {
    assert_eq!(display_name(Path::new("/media/film.mkv")), "film.mkv");
    assert_eq!(
      display_name(Path::new("https://example.org/a.mkv")),
      "a.mkv"
    );
  }

  #[test]
  fn repeat_modes_have_tooltips() {
    assert_eq!(repeat_tooltip(Repeat::All), "Repeat: all");
    assert_eq!(repeat_tooltip(Repeat::One), "Repeat: one");
  }
}
