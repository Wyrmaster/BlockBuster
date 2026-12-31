//! Files dropped on the window. Subtitle files are added to the playing video; media files and folders become the
//! playlist, as if they had been given to the Open dialog.

use std::path::PathBuf;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use super::osd::Osd;
use super::session;
use super::tracks_menu;
use crate::media_files;
use crate::player::engine::Engine;
use crate::player::subtitle_files::{self, DropPlan};

/// Puts the drop target on the overlay, which covers the video and the controls.
pub fn install(overlay: &gtk::Overlay, engine: &Rc<Engine>, osd: Rc<Osd>) {
  let target = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY);
  target.set_types(&[gdk::FileList::static_type(), gio::File::static_type()]);
  let engine = Rc::downgrade(engine);
  target.connect_drop(move |_, value, _, _| {
    let Some(engine) = engine.upgrade() else {
      return false;
    };
    handle(&engine, &osd, &paths_of(value))
  });
  overlay.add_controller(target);
}

/// True when something in the drop was taken.
fn handle(engine: &Rc<Engine>, osd: &Rc<Osd>, paths: &[PathBuf]) -> bool {
  let DropPlan { subtitles, other } = subtitle_files::plan_drop(paths);
  for path in &subtitles {
    tracks_menu::add_subtitle_file(engine, osd, path);
  }
  handle_media(&other) || !subtitles.is_empty()
}

/// Opens the dropped media files and folders as a playlist. Returns true when it took something.
fn handle_media(paths: &[PathBuf]) -> bool {
  if media_files::expand(paths).is_empty() {
    return false;
  }
  session::open(paths);
  true
}

/// The dropped files as local paths (a URI as text for files without one), whether the source sent one or several.
pub fn paths_of(value: &glib::Value) -> Vec<PathBuf> {
  let files = match value.get::<gdk::FileList>() {
    Ok(list) => list.files(),
    Err(_) => value.get::<gio::File>().into_iter().collect(),
  };
  files.iter().map(target_of).collect()
}

fn target_of(file: &gio::File) -> PathBuf {
  file
    .path()
    .unwrap_or_else(|| PathBuf::from(file.uri().as_str()))
}
