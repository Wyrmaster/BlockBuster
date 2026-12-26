//! Window size memory (AC-8.3): the size and maximized state are restored at the start and saved when the window
//! closes. Without a stored size the window takes the size of the first video, scaled down to fit the screen. GTK 4
//! cannot read or set the window position, so that is left to the compositor.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;

use crate::player::engine::Engine;
use crate::store::window_state::{self, WindowState};

/// Share of the screen a video-sized window may cover.
const SCREEN_FRACTION: f64 = 0.9;
const POLL: Duration = Duration::from_millis(100);
const POLL_TRIES: u32 = 30;

pub fn install(window: &adw::ApplicationWindow, engine: &Rc<Engine>) {
  let stored = WindowState::load();
  match stored.and_then(|state| state.size.map(|size| (size, state.maximized))) {
    Some((size, maximized)) => restore(window, size, maximized),
    None => {
      if stored.is_some_and(|state| state.maximized) {
        window.maximize();
      }
      size_to_first_video(window, engine);
    }
  }
  let normal = track_normal_size(window);
  window.connect_close_request(move |window| {
    save(window, normal.get());
    glib::Propagation::Proceed
  });
}

fn restore(window: &adw::ApplicationWindow, size: (i32, i32), maximized: bool) {
  let (width, height) = window_state::clamp_to_screen(size, largest_monitor_size());
  window.set_default_size(width, height);
  if maximized {
    window.maximize();
  }
}

/// The size of the window while it is neither maximized nor fullscreen, updated when the surface changes its layout
/// (no per-frame callback, so an idle window costs nothing).
fn track_normal_size(window: &adw::ApplicationWindow) -> Rc<Cell<Option<(i32, i32)>>> {
  let normal = Rc::new(Cell::new(None));
  let shared = normal.clone();
  window.connect_realize(move |window| {
    let Some(surface) = window.surface() else {
      return;
    };
    let (shared, weak) = (shared.clone(), window.downgrade());
    surface.connect_layout(move |surface, _, _| {
      let Some(window) = weak.upgrade() else {
        return;
      };
      let size = (window.width(), window.height());
      if is_normal(surface) && window_state::usable(size) {
        shared.set(Some(size));
      }
    });
  });
  normal
}

fn is_normal(surface: &gtk::gdk::Surface) -> bool {
  surface
    .downcast_ref::<gtk::gdk::Toplevel>()
    .is_some_and(|toplevel| {
      !toplevel
        .state()
        .intersects(gtk::gdk::ToplevelState::MAXIMIZED | gtk::gdk::ToplevelState::FULLSCREEN)
    })
}

fn save(window: &adw::ApplicationWindow, normal: Option<(i32, i32)>) {
  let current = (window.width(), window.height());
  let state = window_state::state_to_save(
    window.is_maximized() || window.is_fullscreen(),
    current,
    normal,
    WindowState::load(),
  );
  let maximized = window.is_maximized();
  let state = WindowState { maximized, ..state };
  if let Err(error) = state.save() {
    glib::g_warning!("blockbuster", "cannot save the window size: {error}");
  }
}

/// The size of the largest monitor, so a stored size is only cut when it fits on none of them.
fn largest_monitor_size() -> Option<(i32, i32)> {
  let monitors = gtk::gdk::Display::default()?.monitors();
  (0..monitors.n_items())
    .filter_map(|index| monitors.item(index).and_downcast::<gtk::gdk::Monitor>())
    .map(|monitor| {
      let area = monitor.geometry();
      (area.width(), area.height())
    })
    .max_by_key(|(width, height)| i64::from(*width) * i64::from(*height))
}

/// On the first loaded file, once mpv knows the picture size.
fn size_to_first_video(window: &adw::ApplicationWindow, engine: &Rc<Engine>) {
  let done = Rc::new(Cell::new(false));
  let (window, weak_engine) = (window.downgrade(), Rc::downgrade(engine));
  engine.on_load(move |_| {
    if done.replace(true) {
      return;
    }
    wait_for_video_size(window.clone(), weak_engine.clone(), POLL_TRIES);
  });
}

fn wait_for_video_size(
  window: glib::WeakRef<adw::ApplicationWindow>,
  engine: std::rc::Weak<Engine>,
  tries_left: u32,
) {
  glib::timeout_add_local_once(POLL, move || {
    let (Some(window), Some(engine)) = (window.upgrade(), engine.upgrade()) else {
      return;
    };
    match engine.display_size() {
      Some(video) => apply_video_size(&window, video),
      None if tries_left > 1 => {
        wait_for_video_size(window.downgrade(), Rc::downgrade(&engine), tries_left - 1)
      }
      None => {}
    }
  });
}

fn apply_video_size(window: &adw::ApplicationWindow, video: (i64, i64)) {
  if window.is_maximized() || window.is_fullscreen() {
    return;
  }
  let Some(screen) = screen_size(window) else {
    return;
  };
  if let Some((width, height)) = window_state::fit_to_screen(video, screen, SCREEN_FRACTION) {
    window.set_default_size(width, height);
  }
}

fn screen_size(window: &adw::ApplicationWindow) -> Option<(i32, i32)> {
  let surface = window.surface()?;
  let monitor = gtk::gdk::Display::default()?.monitor_at_surface(&surface)?;
  let area = monitor.geometry();
  Some((area.width(), area.height()))
}
