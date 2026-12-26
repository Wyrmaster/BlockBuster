//! App-wide style sheets. Each sheet is installed once per process, however many windows ask for it.

use std::cell::RefCell;

use gtk::gdk;

thread_local! {
  static LOADED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

pub fn load_once(css: &'static str) {
  let Some(display) = gdk::Display::default() else {
    return;
  };
  let fresh = LOADED.with_borrow_mut(|loaded| {
    let fresh = !loaded.contains(&css);
    if fresh {
      loaded.push(css);
    }
    fresh
  });
  if fresh {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(css);
    gtk::style_context_add_provider_for_display(
      &display,
      &provider,
      gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
  }
}
