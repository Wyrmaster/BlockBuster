//! Puts the video, the control bar and the header together and decides when they show: the controls (and the
//! header bar) hide after 3 s without pointer movement, and in fullscreen the pointer hides with them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::glib;

use super::adaptive;
use super::autohide::{self, AutohideState};
use super::controls::Controls;
use super::css;
use super::drop;
use super::mouse::Activity;
use super::osd::Osd;
use super::preview::Preview;
use super::{keys, mouse, window_actions};
use crate::player::engine::Engine;
use crate::player::render;

const CSS: &str = "
.controls-bar { border-radius: 12px; padding: 6px 12px; }
.controls-bar scale:focus-visible slider { outline: 2px solid @accent_color; outline-offset: 2px; }
.controls-bar button:focus-visible { outline: 2px solid @accent_color; outline-offset: 2px; }";
const POLL: Duration = Duration::from_millis(250);

struct Chrome {
  engine: std::rc::Weak<Engine>,
  overlay: glib::WeakRef<gtk::Overlay>,
  revealer: gtk::Revealer,
  controls: Controls,
  preview: Rc<Preview>,
  state: RefCell<AutohideState>,
  last_pointer: Cell<(f64, f64)>,
  attached: Cell<bool>,
  /// Runs only while the controls are visible.
  timer: RefCell<Option<glib::SourceId>>,
}

/// The widget for the window content: the video with the control bar over it.
pub fn build(engine: &Rc<Engine>) -> gtk::Overlay {
  css::load_once(CSS);
  let video = render::video_area(engine.handle());
  video.add_css_class("video-area");
  let preview = Preview::new(engine);
  let osd = Rc::new(Osd::new());
  super::session::set_osd(osd.clone());
  let controls = Controls::new(engine, &preview, &osd);
  let revealer = gtk::Revealer::builder()
    .transition_type(gtk::RevealerTransitionType::Crossfade)
    .transition_duration(200)
    .reveal_child(true)
    .valign(gtk::Align::End)
    .halign(gtk::Align::Fill)
    .margin_start(12)
    .margin_end(12)
    .margin_bottom(12)
    .child(controls.widget())
    .css_classes([adaptive::CONTROLS_REVEALER])
    .build();
  let overlay = gtk::Overlay::new();
  overlay.set_child(Some(&video));
  overlay.add_overlay(&revealer);
  overlay.add_overlay(preview.widget());
  let chrome = Rc::new(Chrome {
    engine: Rc::downgrade(engine),
    overlay: overlay.downgrade(),
    revealer,
    controls,
    preview,
    state: RefCell::new(AutohideState::new(Instant::now())),
    last_pointer: Cell::new((-1.0, -1.0)),
    attached: Cell::new(false),
    timer: RefCell::new(None),
  });
  let activity = chrome.clone();
  overlay.add_overlay(osd.widget());
  drop::install(&overlay, engine, osd.clone());
  let activity: Activity = Rc::new(move || activity.poke());
  mouse::install(&video, engine, osd.clone(), activity.clone());
  window_actions::install(&overlay, &video, engine, osd.clone(), activity.clone());
  keys::install(&overlay, engine, osd, activity.clone());
  connect_scroll(&overlay, activity);
  connect_realize(&overlay, &chrome);
  chrome.start_timer();
  overlay
}

/// On the whole toolbar view (video, header and playlist sidebar), so that a sidebar covering the video in a narrow
/// window, or the header itself, keeps the controls alive and brings them back.
fn connect_motion(widget: &impl IsA<gtk::Widget>, chrome: &Rc<Chrome>) {
  let motion = gtk::EventControllerMotion::new();
  motion.set_propagation_phase(gtk::PropagationPhase::Capture);
  let entered = chrome.clone();
  let chrome = chrome.clone();
  motion.connect_motion(move |_, x, y| {
    // Showing or hiding widgets under a still pointer makes GTK send a motion event; it is not activity.
    if chrome.last_pointer.replace((x, y)) != (x, y) {
      chrome.poke();
    }
  });
  motion.connect_enter(move |_, x, y| {
    entered.last_pointer.set((x, y));
    entered.poke();
  });
  widget.add_controller(motion);
}

/// Fullscreen changes belong to the window, which only exists once the overlay is realized.
fn connect_realize(overlay: &gtk::Overlay, chrome: &Rc<Chrome>) {
  let chrome = chrome.clone();
  overlay.connect_realize(move |overlay| {
    if chrome.attached.replace(true) {
      return;
    }
    let Some(window) = overlay.root().and_downcast::<gtk::Window>() else {
      return;
    };
    if let Some(view) = toolbar_view(overlay) {
      view.set_extend_content_to_top_edge(true);
      connect_motion(&view, &chrome);
    } else {
      connect_motion(overlay, &chrome);
    }
    let on_fullscreen = chrome.clone();
    window.connect_fullscreened_notify(move |_| {
      on_fullscreen.poke();
      let visible = on_fullscreen.state.borrow().visible();
      on_fullscreen.apply(visible);
    });
  });
}

fn toolbar_view(overlay: &gtk::Overlay) -> Option<adw::ToolbarView> {
  overlay
    .ancestor(adw::ToolbarView::static_type())
    .and_downcast::<adw::ToolbarView>()
}

/// The wheel counts as activity wherever it turns (the seek bar handles its own wheel and stops it later).
fn connect_scroll(overlay: &gtk::Overlay, activity: Activity) {
  let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
  scroll.set_propagation_phase(gtk::PropagationPhase::Capture);
  scroll.connect_scroll(move |_, _, _| {
    activity();
    glib::Propagation::Proceed
  });
  overlay.add_controller(scroll);
}

impl Chrome {
  fn fullscreen(&self) -> bool {
    self
      .overlay
      .upgrade()
      .and_then(|overlay| overlay.root().and_downcast::<gtk::Window>())
      .is_some_and(|window| window.is_fullscreen())
  }

  fn start_timer(self: &Rc<Self>) {
    if self.timer.borrow().is_some() {
      return;
    }
    let chrome = self.clone();
    let id = glib::timeout_add_local(POLL, move || chrome.tick());
    *self.timer.borrow_mut() = Some(id);
  }

  /// Pointer movement, a key press, a click or the wheel.
  fn poke(self: &Rc<Self>) {
    let shown = self.state.borrow_mut().poke(Instant::now());
    if shown {
      self.apply(true);
      if let Some(engine) = self.engine.upgrade() {
        self.controls.refresh(&engine);
      }
      self.start_timer();
    }
  }

  /// Ends the timer (by returning `Break`) once the controls are hidden or the window is gone.
  fn tick(&self) -> glib::ControlFlow {
    let (Some(overlay), Some(engine)) = (self.overlay.upgrade(), self.engine.upgrade()) else {
      return self.stop_timer();
    };
    if !self.state.borrow().visible() {
      return self.stop_timer();
    }
    if !overlay.is_mapped() {
      return glib::ControlFlow::Continue;
    }
    self.controls.refresh(&engine);
    let allowed = autohide::may_hide(
      engine.is_paused(),
      self.fullscreen(),
      self.controls.interacting(),
    );
    if self.state.borrow_mut().tick(Instant::now(), allowed) {
      self.apply(false);
      return self.stop_timer();
    }
    glib::ControlFlow::Continue
  }

  fn stop_timer(&self) -> glib::ControlFlow {
    self.timer.borrow_mut().take();
    glib::ControlFlow::Break
  }

  /// Hiding the bar also hides the control that has the keyboard focus, so focus is lost then. Accepted: any key or
  /// pointer movement shows the bar again, and the keys of the player work without a focus.
  ///
  /// Shows or hides the control bar and the header; in fullscreen the header stays away and the pointer hides.
  fn apply(&self, visible: bool) {
    let Some(overlay) = self.overlay.upgrade() else {
      return;
    };
    let fullscreen = self.fullscreen();
    self.revealer.set_reveal_child(visible);
    if !visible {
      self.preview.leave();
    }
    if let Some(view) = toolbar_view(&overlay) {
      view.set_reveal_top_bars(visible && !fullscreen);
    }
    overlay.set_cursor_from_name(if !visible && fullscreen {
      Some("none")
    } else {
      None
    });
  }
}
