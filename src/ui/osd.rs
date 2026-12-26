//! The short message over the video that shows what a key did. The text comes from `Outcome::message`; this only
//! shows it and lets it fade out.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;

use super::css;

const CSS: &str = "
.key-message {
  background-color: alpha(black, 0.7);
  color: white;
  border-radius: 8px;
  padding: 6px 16px;
  font-size: 150%;
  font-weight: bold;
  opacity: 0;
  transition: opacity 300ms ease-out;
}
.key-message.shown {
  opacity: 1;
  transition-duration: 0ms;
}";

/// How long a message stays fully visible before it fades.
pub const VISIBLE_FOR: Duration = Duration::from_millis(1500);

pub struct Osd {
  label: gtk::Label,
  /// Counts messages, so the timer of an older one does not hide a newer one.
  generation: Rc<Cell<u64>>,
}

impl Osd {
  pub fn new() -> Self {
    css::load_once(CSS);
    let label = gtk::Label::builder()
      .css_classes(["key-message"])
      .halign(gtk::Align::Center)
      .valign(gtk::Align::Start)
      .margin_top(64)
      .can_target(false)
      .can_focus(false)
      .build();
    Self {
      label,
      generation: Rc::new(Cell::new(0)),
    }
  }

  pub fn widget(&self) -> &gtk::Label {
    &self.label
  }

  pub fn show(&self, text: &str) {
    let generation = self.generation.get() + 1;
    self.generation.set(generation);
    self.label.set_label(text);
    self.label.add_css_class("shown");
    let label = self.label.downgrade();
    let current = self.generation.clone();
    glib::timeout_add_local_once(VISIBLE_FOR, move || {
      if current.get() != generation {
        return;
      }
      if let Some(label) = label.upgrade() {
        label.remove_css_class("shown");
      }
    });
  }
}
