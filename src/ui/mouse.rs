//! Mouse controls on the picture: click pauses (delayed so a double click does not), double click toggles
//! fullscreen, the wheel changes the volume, dragging moves the window.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, glib, graphene};

use super::gestures::{self, ClickAction, ClickTracker};
use super::keys;
use super::osd::Osd;
use super::seek_math;
use crate::player::engine::Engine;
use crate::player::outcome::Outcome;

/// Called on every mouse action, so the controls show up.
pub type Activity = Rc<dyn Fn()>;

pub fn install(
  video: &impl IsA<gtk::Widget>,
  engine: &Rc<Engine>,
  osd: Rc<Osd>,
  activity: Activity,
) {
  let dragged = Rc::new(Cell::new(false));
  install_click(video, Rc::downgrade(engine), &dragged, activity.clone());
  install_drag(video, &dragged);
  install_wheel(video, Rc::downgrade(engine), osd, activity);
}

fn install_click(
  video: &impl IsA<gtk::Widget>,
  engine: Weak<Engine>,
  dragged: &Rc<Cell<bool>>,
  activity: Activity,
) {
  let click = gtk::GestureClick::builder()
    .button(gdk::BUTTON_PRIMARY)
    .build();
  let tracker = Rc::new(RefCell::new(ClickTracker::default()));
  let dragged = dragged.clone();
  click.connect_released(move |gesture, n_press, _, _| {
    activity();
    if dragged.get() {
      return;
    }
    let action = tracker.borrow_mut().released(n_press);
    run_action(action, gesture, &tracker, &engine);
  });
  video.add_controller(click);
}

fn run_action(
  action: ClickAction,
  gesture: &gtk::GestureClick,
  tracker: &Rc<RefCell<ClickTracker>>,
  engine: &Weak<Engine>,
) {
  match action {
    ClickAction::Nothing => {}
    ClickAction::ToggleFullscreen => {
      if let Some(widget) = gesture.widget() {
        if let Some(window) = widget.root().and_downcast::<gtk::Window>() {
          keys::toggle_fullscreen(&window);
        }
      }
    }
    ClickAction::PauseAfterDelay(token) => {
      let (tracker, engine) = (tracker.clone(), engine.clone());
      glib::timeout_add_local_once(double_click_time(), move || {
        if tracker.borrow_mut().fire(token) {
          toggle_pause(&engine);
        }
      });
    }
  }
}

fn double_click_time() -> Duration {
  let millis = gtk::Settings::default().map_or(400, |settings| {
    settings.property::<i32>("gtk-double-click-time")
  });
  Duration::from_millis(u64::try_from(millis).unwrap_or(400))
}

fn toggle_pause(engine: &Weak<Engine>) {
  let Some(engine) = engine.upgrade() else {
    return;
  };
  if let Err(error) = engine.toggle_pause() {
    glib::g_warning!("blockbuster", "cannot change pause: {error}");
  }
}

fn install_drag(video: &impl IsA<gtk::Widget>, dragged: &Rc<Cell<bool>>) {
  let drag = gtk::GestureDrag::builder()
    .button(gdk::BUTTON_PRIMARY)
    .build();
  let flag = dragged.clone();
  drag.connect_drag_begin(move |_, _, _| flag.set(false));
  let flag = dragged.clone();
  drag.connect_drag_update(move |gesture, dx, dy| {
    if !flag.get() && gestures::is_window_drag(dx, dy) {
      flag.set(true);
      begin_window_move(gesture);
    }
  });
  video.add_controller(drag);
}

/// Hands the drag to the compositor; does nothing in fullscreen, where the window cannot move.
fn begin_window_move(gesture: &gtk::GestureDrag) {
  let Some(widget) = gesture.widget() else {
    return;
  };
  let Some(window) = widget.root().and_downcast::<gtk::Window>() else {
    return;
  };
  if window.is_fullscreen() {
    return;
  }
  let (Some((x, y)), Some(event), Some(native)) = (
    gesture.start_point(),
    gesture.current_event(),
    widget.native(),
  ) else {
    return;
  };
  let (Some(device), Some(surface)) = (event.device(), native.surface()) else {
    return;
  };
  let Some(point) = widget.compute_point(&native, &graphene::Point::new(x as f32, y as f32)) else {
    return;
  };
  let (offset_x, offset_y) = native.surface_transform();
  if let Some(toplevel) = surface.downcast_ref::<gdk::Toplevel>() {
    toplevel.begin_move(
      &device,
      gdk::BUTTON_PRIMARY as i32,
      f64::from(point.x()) + offset_x,
      f64::from(point.y()) + offset_y,
      event.time(),
    );
  }
}

fn install_wheel(
  video: &impl IsA<gtk::Widget>,
  engine: Weak<Engine>,
  osd: Rc<Osd>,
  activity: Activity,
) {
  let wheel = gtk::EventControllerScroll::new(
    gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
  );
  wheel.connect_scroll(move |_, _, dy| {
    activity();
    if let Some(engine) = engine.upgrade() {
      let volume = seek_math::volume_after_wheel(engine.volume_percent(), dy);
      match engine.set_volume_percent(volume) {
        Ok(()) => osd.show(&Outcome::Volume(volume).message()),
        Err(error) => glib::g_warning!("blockbuster", "cannot set the volume: {error}"),
      }
    }
    glib::Propagation::Stop
  });
  video.add_controller(wheel);
}
