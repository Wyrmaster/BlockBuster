//! "Open files" and "Open folder" (Ctrl+O, Ctrl+Shift+O): the chosen items become the playlist.

use std::path::PathBuf;

use adw::prelude::*;
use gtk::{gio, glib};

use super::session;

/// Adds `win.open-files` and `win.open-folder` with their shortcuts.
pub fn install(window: &adw::ApplicationWindow) {
  let files = gio::SimpleAction::new("open-files", None);
  let parent = window.clone();
  files.connect_activate(move |_, _| choose_files(&parent));
  window.add_action(&files);
  let folder = gio::SimpleAction::new("open-folder", None);
  let parent = window.clone();
  folder.connect_activate(move |_, _| choose_folder(&parent));
  window.add_action(&folder);
  if let Some(app) = window.application() {
    app.set_accels_for_action("win.open-files", &["<Control>o"]);
    app.set_accels_for_action("win.open-folder", &["<Control><Shift>o"]);
  }
}

fn choose_files(window: &adw::ApplicationWindow) {
  let dialog = gtk::FileDialog::builder().title("Open files").build();
  let parent = window.clone();
  glib::spawn_future_local(async move {
    if let Ok(model) = dialog.open_multiple_future(Some(&parent)).await {
      session::open(&paths_of(&model));
    }
  });
}

fn choose_folder(window: &adw::ApplicationWindow) {
  let dialog = gtk::FileDialog::builder().title("Open folder").build();
  let parent = window.clone();
  glib::spawn_future_local(async move {
    if let Some(path) = dialog
      .select_folder_future(Some(&parent))
      .await
      .ok()
      .and_then(|folder| folder.path())
    {
      session::open(&[path]);
    }
  });
}

fn paths_of(model: &gio::ListModel) -> Vec<PathBuf> {
  (0..model.n_items())
    .filter_map(|index| model.item(index).and_downcast::<gio::File>())
    .filter_map(|file| file.path())
    .collect()
}
