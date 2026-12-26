//! The control bar: play/pause, elapsed time, seek bar, total time and volume in one floating pill.

use std::rc::{Rc, Weak};

use gtk::glib;
use gtk::prelude::*;

use super::adaptive;
use super::osd::Osd;
use super::press_guard::PressGuard;
use super::preview::Preview;
use super::seek_math;
use super::seekbar::SeekBar;
use super::tracks_menu::TracksMenu;
use crate::player::engine::Engine;
use crate::player::engine_props::VOLUME_MAX;
use crate::player::timefmt::format_time;

const ICON_PLAY: &str = "media-playback-start-symbolic";
const ICON_PAUSE: &str = "media-playback-pause-symbolic";

pub struct Controls {
  root: gtk::Box,
  play: gtk::Button,
  elapsed: gtk::Label,
  total: gtk::Label,
  seek: SeekBar,
  tracks: TracksMenu,
  volume: gtk::Scale,
  volume_guard: Rc<PressGuard>,
}

impl Controls {
  pub fn new(engine: &Rc<Engine>, preview: &Rc<Preview>, osd: &Rc<Osd>) -> Self {
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    root.add_css_class("osd");
    root.add_css_class("controls-bar");
    let play = play_button(Rc::downgrade(engine));
    let elapsed = time_label();
    let total = time_label();
    let seek = SeekBar::new(engine, preview);
    let tracks = TracksMenu::new(engine, osd);
    let volume_guard = Rc::new(PressGuard::default());
    let volume = volume_scale(Rc::downgrade(engine), &volume_guard);
    mark(&total, adaptive::HIDE_COMPACT);
    mark(&volume, adaptive::HIDE_NARROW);
    let speaker = gtk::Image::from_icon_name("audio-volume-high-symbolic");
    mark(&speaker, adaptive::HIDE_NARROW);
    root.append(&play);
    root.append(&elapsed);
    root.append(seek.widget());
    root.append(&total);
    root.append(tracks.widget());
    root.append(&speaker);
    root.append(&volume);
    Self {
      root,
      play,
      elapsed,
      total,
      seek,
      tracks,
      volume,
      volume_guard,
    }
  }

  pub fn widget(&self) -> &gtk::Box {
    &self.root
  }

  /// True while the user holds the seek bar or the volume slider, or the track menu is open.
  pub fn interacting(&self) -> bool {
    self.seek.held() || self.volume_guard.pressed() || self.tracks.open()
  }

  pub fn refresh(&self, engine: &Engine) {
    let position = engine.position().unwrap_or(0.0);
    let duration = engine.duration();
    self.elapsed.set_text(&format_time(position));
    self.total.set_text(&format_time(duration.unwrap_or(0.0)));
    self.seek.update(position, duration);
    self.play.set_icon_name(if engine.is_paused() {
      ICON_PLAY
    } else {
      ICON_PAUSE
    });
    if !self.volume_guard.active() {
      self.volume.set_value(engine.volume_percent());
    }
  }
}

/// Marks a widget that the adaptive layout hides when the window is narrow.
fn mark(widget: &impl IsA<gtk::Widget>, class: &str) {
  widget.add_css_class(class);
}

fn play_button(engine: Weak<Engine>) -> gtk::Button {
  let button = gtk::Button::from_icon_name(ICON_PAUSE);
  button.add_css_class("flat");
  button.add_css_class("circular");
  button.set_focus_on_click(false);
  button.connect_clicked(move |button| {
    let Some(engine) = engine.upgrade() else {
      return;
    };
    match engine.toggle_pause() {
      Ok(paused) => button.set_icon_name(if paused { ICON_PLAY } else { ICON_PAUSE }),
      Err(error) => glib::g_warning!("blockbuster", "cannot change pause: {error}"),
    }
  });
  button
}

fn time_label() -> gtk::Label {
  let label = gtk::Label::new(Some("0:00"));
  label.add_css_class("numeric");
  label.add_css_class("caption");
  label.set_width_chars(5);
  label
}

fn volume_scale(engine: Weak<Engine>, guard: &Rc<PressGuard>) -> gtk::Scale {
  let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, VOLUME_MAX, 5.0);
  scale.set_draw_value(false);
  scale.set_size_request(90, -1);
  scale.set_focus_on_click(false);
  guard.attach(&scale);
  connect_volume_wheel(&scale, engine.clone());
  scale.connect_change_value(move |_, _, value| {
    if let Some(Err(error)) = engine
      .upgrade()
      .map(|engine| engine.set_volume_percent(value))
    {
      glib::g_warning!("blockbuster", "cannot set the volume: {error}");
    }
    glib::Propagation::Proceed
  });
  scale
}

/// One wheel notch is one volume step; the scale's own handling would move it by a page.
fn connect_volume_wheel(scale: &gtk::Scale, engine: Weak<Engine>) {
  let wheel = gtk::EventControllerScroll::new(
    gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
  );
  wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
  wheel.connect_scroll(move |_, _, dy| {
    if let Some(engine) = engine.upgrade() {
      let volume = seek_math::volume_after_wheel(engine.volume_percent(), dy);
      if let Err(error) = engine.set_volume_percent(volume) {
        glib::g_warning!("blockbuster", "cannot set the volume: {error}");
      }
    }
    glib::Propagation::Stop
  });
  scale.add_controller(wheel);
}
