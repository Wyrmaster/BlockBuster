//! The playlist side panel (AC-5.2): the list with the current item marked, per row move up, move down and remove,
//! and a header with previous, next, repeat and shuffle. The panel owns no playlist state: it shows what `set_state`
//! gives it and reports what the user asks for as a `Request`; `session` carries them out.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib};

use super::shortcut_label::with_shortcut;
use super::{css, drop, playlist_math};
use crate::keymap::Action;
use crate::playlist::Repeat;

/// The line that shows where a dragged entry or a dropped file lands.
const CSS: &str = "
row.drop-above { box-shadow: inset 0 2px 0 0 @accent_bg_color; }
row.drop-below { box-shadow: inset 0 -2px 0 0 @accent_bg_color; }";
/// A drag this close to the top or bottom edge of the list scrolls it.
const SCROLL_EDGE: f64 = 36.0;
const SCROLL_STEP: f64 = 24.0;

/// Height of the window's header bar, which covers the top of the content.
const HEADER_BAR_HEIGHT: i32 = 47;

/// What the user asked of the playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
  Play(usize),
  Remove(usize),
  Move {
    from: usize,
    to: usize,
  },
  /// Files or folders dropped on the list; they go in before the entry at `at`.
  Insert {
    at: usize,
    paths: Vec<PathBuf>,
  },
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
  scroller: gtk::ScrolledWindow,
  repeat: gtk::Button,
  shuffle: gtk::ToggleButton,
  sink: Sink,
  /// Set while `set_state` changes the shuffle toggle, so that does not count as a click.
  updating: Cell<bool>,
  /// The entries the rows show, and the label of each row (the current one is marked through it).
  shown: RefCell<Vec<PathBuf>>,
  labels: RefCell<Vec<gtk::Label>>,
  current: Cell<Option<usize>>,
  /// The row that carries the drop line.
  line: RefCell<Option<gtk::ListBoxRow>>,
  /// The slot the drop line shows, so a motion within the same slot changes nothing.
  line_slot: Cell<Option<usize>>,
}

impl PlaylistPanel {
  pub fn new(sink: Sink) -> Rc<Self> {
    css::load_once(CSS);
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
      scroller,
      repeat,
      shuffle,
      sink,
      updating: Cell::new(false),
      shown: RefCell::new(Vec::new()),
      labels: RefCell::new(Vec::new()),
      current: Cell::new(None),
      line: RefCell::new(None),
      line_slot: Cell::new(None),
    });
    panel.root.append(&panel.header());
    panel
      .root
      .append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    panel.root.append(&panel.scroller);
    panel.connect_list();
    panel.connect_drops();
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
    let request = request.clone();
    button.connect_clicked(move |_| sink(request.clone()));
  }

  /// The list takes dragged entries (reorder) and dropped files and folders (add).
  fn connect_drops(self: &Rc<Self>) {
    let target = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY);
    // Files first: GTK takes the first type the source offers, and a file manager also offers its files as text, which
    // would then win and never reach the file branch. The text type is only our own reorder payload.
    target.set_types(&[
      gdk::FileList::static_type(),
      gio::File::static_type(),
      String::static_type(),
    ]);
    let panel = Rc::downgrade(self);
    target.connect_motion(move |_, _, y| {
      panel
        .upgrade()
        .map_or(gdk::DragAction::empty(), |panel| panel.dragged_over(y))
    });
    let panel = Rc::downgrade(self);
    target.connect_leave(move |_| {
      if let Some(panel) = panel.upgrade() {
        panel.clear_drop_line();
      }
    });
    let panel = Rc::downgrade(self);
    target.connect_drop(move |_, value, _, y| {
      panel.upgrade().is_some_and(|panel| panel.dropped(value, y))
    });
    self.list.add_controller(target);
  }

  /// The place a drop at height `y` lands; asks only the row under the pointer, not every row.
  fn slot_at(&self, y: f64) -> usize {
    let row = self.list.row_at_y(y as i32).and_then(|row| {
      let index = usize::try_from(row.index()).ok()?;
      let (top, height) = span_of(&row, &self.list)?;
      Some((index, top, height))
    });
    playlist_math::drop_slot(y, row, self.shown.borrow().len())
  }

  fn dragged_over(&self, y: f64) -> gdk::DragAction {
    self.scroll_for_drag(y);
    let slot = self.slot_at(y);
    if self.line_slot.replace(Some(slot)) != Some(slot) {
      self.show_drop_line(slot);
    }
    gdk::DragAction::COPY
  }

  fn scroll_for_drag(&self, y: f64) {
    let adjustment = self.scroller.vadjustment();
    let view_y = y - adjustment.value();
    let step = playlist_math::edge_scroll(view_y, adjustment.page_size(), SCROLL_EDGE, SCROLL_STEP);
    if step != 0.0 {
      adjustment.set_value(adjustment.value() + step);
    }
  }

  fn show_drop_line(&self, slot: usize) {
    self.clear_drop_line();
    let count = self.shown.borrow().len();
    let (index, class) = if slot < count {
      (slot, "drop-above")
    } else {
      (count.saturating_sub(1), "drop-below")
    };
    let row = i32::try_from(index)
      .ok()
      .and_then(|index| self.list.row_at_index(index));
    if let Some(row) = row {
      row.add_css_class(class);
      *self.line.borrow_mut() = Some(row);
    }
  }

  fn clear_drop_line(&self) {
    self.line_slot.set(None);
    if let Some(row) = self.line.borrow_mut().take() {
      row.remove_css_class("drop-above");
      row.remove_css_class("drop-below");
    }
  }

  /// A dragged entry (its index) or dropped files at height `y`; true when something was taken.
  fn dropped(&self, value: &glib::Value, y: f64) -> bool {
    let slot = self.slot_at(y);
    self.clear_drop_line();
    if let Ok(text) = value.get::<String>() {
      return self.reorder(&text, slot);
    }
    let paths = drop::paths_of(value);
    if paths.is_empty() {
      return false;
    }
    (self.sink)(Request::Insert { at: slot, paths });
    true
  }

  /// A dragged row dropped at `slot`; a drop whose entry is no longer where it was (the list changed during the drag)
  /// is taken and ignored.
  fn reorder(&self, text: &str, slot: usize) -> bool {
    let Some((from, path)) = playlist_math::decode_drag(text) else {
      return false;
    };
    let shown: Vec<String> = self
      .shown
      .borrow()
      .iter()
      .map(|item| item.to_string_lossy().into_owned())
      .collect();
    if playlist_math::drag_is_current(&shown, from, path) {
      if let Some(to) = playlist_math::dragged_to(from, slot) {
        (self.sink)(Request::Move { from, to });
      }
    }
    true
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
    self.show_items(state);
  }

  /// Rows are only replaced when the entries changed. Marking another entry as current leaves them (and so the scroll
  /// position) alone; after a replacement the scroll position is put back (FR-21).
  fn show_items(&self, state: &PanelState) {
    let changed = *self.shown.borrow() != state.items;
    let before = self.current.replace(state.current);
    // Captured BEFORE the rebuild: removing the rows shrinks the list and GTK clamps the value to 0.
    let scrolled = self.scroller.vadjustment().value();
    if changed {
      self.rebuild(state);
    } else {
      self.mark_current(state.current);
    }
    let reveal = changed || before != state.current;
    let (scroller, list, current) = (self.scroller.clone(), self.list.clone(), state.current);
    glib::idle_add_local_once(move || {
      if changed {
        scroller.vadjustment().set_value(scrolled);
      }
      if reveal {
        reveal_current(&scroller, &list, current);
      }
    });
  }

  fn rebuild(&self, state: &PanelState) {
    self.list.remove_all();
    self.clear_drop_line();
    let count = state.items.len();
    let mut labels = Vec::with_capacity(count);
    for (index, path) in state.items.iter().enumerate() {
      let (row, label) = self.row(index, count, path);
      self.list.append(&row);
      labels.push(label);
    }
    *self.labels.borrow_mut() = labels;
    self.shown.replace(state.items.clone());
    self.mark_current(state.current);
  }

  fn mark_current(&self, current: Option<usize>) {
    for (index, label) in self.labels.borrow().iter().enumerate() {
      for class in ["accent", "heading"] {
        if current == Some(index) {
          label.add_css_class(class);
        } else {
          label.remove_css_class(class);
        }
      }
    }
  }

  fn row(&self, index: usize, count: usize, path: &Path) -> (gtk::ListBoxRow, gtk::Label) {
    let name = display_name(path);
    let name = name.as_str();
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let label = gtk::Label::builder()
      .label(name)
      .xalign(0.0)
      .hexpand(true)
      .ellipsize(gtk::pango::EllipsizeMode::Middle)
      .tooltip_text(name)
      .build();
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
    let row = gtk::ListBoxRow::builder().child(&line).build();
    drag_source(&row, index, path);
    (row, label)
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

/// Lets the row be dragged within the list; the payload is its index.
fn drag_source(row: &gtk::ListBoxRow, index: usize, path: &Path) {
  let source = gtk::DragSource::builder()
    .actions(gdk::DragAction::COPY)
    .build();
  let payload = playlist_math::encode_drag(index, &path.to_string_lossy());
  source.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&payload.to_value())));
  let dragged = row.downgrade();
  source.connect_drag_begin(move |source, _| {
    if let Some(row) = dragged.upgrade() {
      source.set_icon(Some(&gtk::WidgetPaintable::new(Some(&row))), 0, 0);
    }
  });
  row.add_controller(source);
}

/// The top and height of a row in list coordinates, which are also the scroll coordinates.
fn span_of(row: &gtk::ListBoxRow, list: &gtk::ListBox) -> Option<(f64, f64)> {
  let bounds = row.compute_bounds(list)?;
  Some((f64::from(bounds.y()), f64::from(bounds.height())))
}

/// Scrolls the list just far enough to show the current entry, when it is out of view.
fn reveal_current(scroller: &gtk::ScrolledWindow, list: &gtk::ListBox, current: Option<usize>) {
  let row = current
    .and_then(|index| i32::try_from(index).ok())
    .and_then(|index| list.row_at_index(index));
  let Some(row) = row else {
    return;
  };
  let Some((top, height)) = span_of(&row, list) else {
    return;
  };
  let adjustment = scroller.vadjustment();
  let target =
    playlist_math::scroll_target(top, height, adjustment.value(), adjustment.page_size());
  if let Some(value) = target {
    adjustment.set_value(value);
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
    .has_tooltip(true)
    .focus_on_click(false)
    .build();
  // Asked each time it shows, so the key is the current one (AC-13.9).
  button.connect_query_tooltip(|_, _, _, _, tooltip| {
    tooltip.set_text(Some(&with_shortcut("Playlist", Action::TogglePlaylist)));
    true
  });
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
