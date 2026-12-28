use std::rc::Rc;

use super::{about, adaptive, chrome, css, menu, open_dialogs, playlist_panel, session, transport};
use crate::app::{APP_ID, APP_NAME};
use crate::player::engine::Engine;
use crate::player::error::PlayerError;
use adw::prelude::*;
use gtk::gio;

/// The header floats over the video and over the playlist sidebar (light in the light scheme), so it brings its own
/// dark backdrop and light foreground.
const DARK_CSS: &str = ".video-area { background-color: #000000; }
headerbar.osd { background: rgba(24, 24, 28, 0.85); color: #ffffff; }";

pub fn present(app: &adw::Application) -> Result<Rc<Engine>, PlayerError> {
  let engine = Rc::new(Engine::new()?);
  let window = build(app, &engine);
  add_about_action(&window);
  open_dialogs::install(&window);
  session::save_on_close(&window);
  super::window_geometry::install(&window, &engine);
  super::preferences::install(&window, &engine);
  super::inhibit::install(&window, &engine);
  crate::mpris::install(&engine);
  window.present();
  Ok(engine)
}

fn build(app: &adw::Application, engine: &Rc<Engine>) -> adw::ApplicationWindow {
  let view = adw::ToolbarView::new();
  let split = adw::OverlaySplitView::builder()
    .sidebar_position(gtk::PackType::End)
    .show_sidebar(false)
    .min_sidebar_width(260.0)
    .max_sidebar_width(380.0)
    .content(&content_area(engine))
    .build();
  session::install(engine, &split);
  view.add_top_bar(&header_bar(&split));
  view.set_content(Some(&split));
  let window = adw::ApplicationWindow::builder()
    .application(app)
    .title(APP_NAME)
    .default_width(1100)
    .default_height(650)
    .content(&view)
    .build();
  transport::install_actions(&window, engine);
  adaptive::install(&window, &split, &view);
  window
}

fn header_bar(split: &adw::OverlaySplitView) -> adw::HeaderBar {
  let button = gtk::MenuButton::builder()
    .icon_name("open-menu-symbolic")
    .primary(true)
    .menu_model(&menu::primary_menu())
    .build();
  menu::keep_hints_current(&button);
  let header = adw::HeaderBar::new();
  header.add_css_class("osd");
  header.pack_end(&button);
  header.pack_end(&playlist_panel::toggle_button(split));
  header
}

/// The video with the control bar over it (see `chrome`).
fn content_area(engine: &Rc<Engine>) -> gtk::Overlay {
  chrome::build(engine)
}

fn add_about_action(window: &adw::ApplicationWindow) {
  let action = gio::SimpleAction::new("about", None);
  let parent = window.clone();
  action.connect_activate(move |_, _| about::show(&parent));
  window.add_action(&action);
}

/// App-wide, so it is installed once at startup, not per window.
pub fn load_css() {
  css::load_once(DARK_CSS);
}

/// Names the app icon for every window (the window icon on X11; Wayland takes it from the desktop file). Debug
/// builds also search `data/icons` in the source tree, so `cargo run` finds the icon without installing it.
pub fn register_icon() {
  #[cfg(debug_assertions)]
  if let Some(display) = gtk::gdk::Display::default() {
    gtk::IconTheme::for_display(&display)
      .add_search_path(concat!(env!("CARGO_MANIFEST_DIR"), "/data/icons"));
  }
  gtk::Window::set_default_icon_name(APP_ID);
}
