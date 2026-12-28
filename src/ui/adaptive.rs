//! Adaptive layout (AC-8.4): below two widths the window drops what a phone-narrow screen has no room for. Narrow
//! (up to `NARROW_MAX`) puts the playlist sidebar over the video instead of beside it and hides the volume slider and
//! shrinks the margin of the control bar; compact (up to `COMPACT_MAX`) also hides the total time. The widgets to hide
//! carry the style classes `hide-narrow` and `hide-compact` (set in `controls`), so this file needs no handle on them.

use adw::prelude::*;

use super::transport;

/// The narrowest width the window can be resized to (a phone in portrait).
pub const MIN_WIDTH: i32 = 360;
pub const MIN_HEIGHT: i32 = 300;
/// Widths in `sp` (scaled by the system font size) up to which the layout is narrow or compact.
pub const NARROW_MAX: u32 = 600;
pub const COMPACT_MAX: u32 = 420;

pub const HIDE_NARROW: &str = "hide-narrow";
pub const HIDE_COMPACT: &str = "hide-compact";
/// Set on the revealer around the control bar (in `chrome`).
pub const CONTROLS_REVEALER: &str = "controls-revealer";
const BAR_MARGIN_NARROW: i32 = 6;
const SIDEBAR_MAX_NARROW: f64 = 300.0;

/// The breakpoint condition text for a window up to `max_width` sp wide.
pub fn condition(max_width: u32) -> String {
  format!("max-width: {max_width}sp")
}

/// Installs both breakpoints on the window. `split` is the playlist sidebar, `content` the video with the control bar.
/// Only the last matching breakpoint applies, so the compact one repeats everything the narrow one does.
pub fn install(
  window: &adw::ApplicationWindow,
  split: &adw::OverlaySplitView,
  content: &impl IsA<gtk::Widget>,
) {
  window.set_size_request(MIN_WIDTH, MIN_HEIGHT);
  let root = content.upcast_ref();
  let narrow = breakpoint(NARROW_MAX);
  set_narrow(&narrow, split, root);
  window.add_breakpoint(narrow);
  let compact = breakpoint(COMPACT_MAX);
  set_narrow(&compact, split, root);
  for widget in marked(root, HIDE_COMPACT) {
    compact.add_setter(&widget, "visible", Some(&false.to_value()));
  }
  window.add_breakpoint(compact);
  follow_layout(window);
}

/// Back, Forward and Stop leave the control bar in both narrow layouts (they carry `hide-narrow`); their menu entries
/// are enabled, and so shown, exactly then.
fn follow_layout(window: &adw::ApplicationWindow) {
  window.connect_current_breakpoint_notify(|window| {
    transport::set_menu_entries_enabled(window, window.current_breakpoint().is_some());
  });
}

/// What both narrow layouts have: the sidebar over the video, no volume, and a smaller margin around the control bar.
fn set_narrow(bp: &adw::Breakpoint, split: &adw::OverlaySplitView, root: &gtk::Widget) {
  bp.add_setter(split, "collapsed", Some(&true.to_value()));
  // Leaves a strip of the video beside the sidebar to tap (closes it) instead of covering the whole window.
  bp.add_setter(
    split,
    "max-sidebar-width",
    Some(&SIDEBAR_MAX_NARROW.to_value()),
  );
  bp.add_setter(split, "sidebar-width-fraction", Some(&1.0f64.to_value()));
  for widget in marked(root, HIDE_NARROW) {
    bp.add_setter(&widget, "visible", Some(&false.to_value()));
  }
  let margin = BAR_MARGIN_NARROW.to_value();
  for revealer in marked(root, CONTROLS_REVEALER) {
    for property in ["margin-start", "margin-end", "margin-bottom"] {
      bp.add_setter(&revealer, property, Some(&margin));
    }
  }
}

fn breakpoint(max_width: u32) -> adw::Breakpoint {
  let parsed = adw::BreakpointCondition::parse(&condition(max_width));
  adw::Breakpoint::new(parsed.expect("the breakpoint condition is well formed"))
}

/// All descendants of `root` (and `root` itself) that have the style class.
fn marked(root: &gtk::Widget, class: &str) -> Vec<gtk::Widget> {
  let mut found = Vec::new();
  collect(root, class, &mut found);
  found
}

fn collect(widget: &gtk::Widget, class: &str, found: &mut Vec<gtk::Widget>) {
  if widget.has_css_class(class) {
    found.push(widget.clone());
  }
  let mut child = widget.first_child();
  while let Some(current) = child {
    collect(&current, class, found);
    child = current.next_sibling();
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Which layout a width gets; the same thresholds as the breakpoints, for tests and documentation.
  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  enum Layout {
    Wide,
    Narrow,
    Compact,
  }

  fn layout_for(width_sp: u32) -> Layout {
    if width_sp <= COMPACT_MAX {
      Layout::Compact
    } else if width_sp <= NARROW_MAX {
      Layout::Narrow
    } else {
      Layout::Wide
    }
  }

  #[test]
  fn phone_width_is_compact() {
    assert_eq!(layout_for(360), Layout::Compact);
    assert_eq!(layout_for(MIN_WIDTH as u32), Layout::Compact);
  }

  #[test]
  fn thresholds_are_inclusive() {
    assert_eq!(layout_for(COMPACT_MAX), Layout::Compact);
    assert_eq!(layout_for(COMPACT_MAX + 1), Layout::Narrow);
    assert_eq!(layout_for(NARROW_MAX), Layout::Narrow);
    assert_eq!(layout_for(NARROW_MAX + 1), Layout::Wide);
  }

  #[test]
  fn desktop_default_is_wide() {
    assert_eq!(layout_for(1100), Layout::Wide);
  }

  #[test]
  fn condition_text_uses_sp() {
    assert_eq!(condition(600), "max-width: 600sp");
  }

  #[test]
  fn the_minimum_window_is_not_wider_than_the_compact_limit() {
    assert!(MIN_WIDTH as u32 <= COMPACT_MAX);
  }
}
