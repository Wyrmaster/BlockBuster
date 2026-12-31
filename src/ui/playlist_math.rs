//! The arithmetic of the playlist panel that needs no display: where a drop lands, where a dragged entry ends up, and
//! how far the list scrolls to show an entry. Unit tested.

/// The place a drop at height `y` (in list coordinates) lands, from the row under the pointer: before that row when
/// the pointer is in its upper half, after it otherwise. `row` is its index with its top and height; without a row
/// (past the end or above the start) the drop goes to the end or the start.
pub fn drop_slot(y: f64, row: Option<(usize, f64, f64)>, count: usize) -> usize {
  match row {
    Some((index, top, height)) => index + usize::from(top + height / 2.0 < y),
    None if y < 0.0 => 0,
    None => count,
  }
}

const DRAG_PREFIX: &str = "blockbuster-entry:";

/// The payload of a dragged row: its index and its path, so a drop can tell the list changed during the drag.
pub fn encode_drag(index: usize, path: &str) -> String {
  format!("{DRAG_PREFIX}{index}:{path}")
}

/// The index and path of a dragged row, `None` for any other text.
pub fn decode_drag(text: &str) -> Option<(usize, &str)> {
  let (index, path) = text.strip_prefix(DRAG_PREFIX)?.split_once(':')?;
  Some((index.parse().ok()?, path))
}

/// Whether the entry that was dragged is still at its place; when not, the list changed and the drop is ignored.
pub fn drag_is_current(shown: &[String], index: usize, path: &str) -> bool {
  shown.get(index).is_some_and(|entry| entry == path)
}

/// The index the entry `from` has after it is dropped at `slot` (the place before the row that is now at `slot`);
/// `None` when it would stay where it is.
pub fn dragged_to(from: usize, slot: usize) -> Option<usize> {
  let to = if slot > from { slot - 1 } else { slot };
  (to != from).then_some(to)
}

/// The scroll value that shows a row, as little change as possible: `None` when the row is fully visible already.
/// A row taller than the view lines up with the top.
pub fn scroll_target(
  row_top: f64,
  row_height: f64,
  view_top: f64,
  view_height: f64,
) -> Option<f64> {
  if row_top < view_top || row_height > view_height {
    Some(row_top)
  } else if row_top + row_height > view_top + view_height {
    Some(row_top + row_height - view_height)
  } else {
    None
  }
}

/// How far a drag near the top or bottom edge of the view scrolls the list (negative: up). `view_y` is the pointer
/// height inside the view.
pub fn edge_scroll(view_y: f64, view_height: f64, edge: f64, step: f64) -> f64 {
  if view_y < edge {
    -step
  } else if view_y > view_height - edge {
    step
  } else {
    0.0
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_drop_lands_before_the_row_whose_upper_half_it_is_in() {
    assert_eq!(drop_slot(10.0, Some((0, 0.0, 30.0)), 3), 0);
    assert_eq!(drop_slot(20.0, Some((0, 0.0, 30.0)), 3), 1);
    assert_eq!(drop_slot(40.0, Some((1, 30.0, 30.0)), 3), 1);
    assert_eq!(drop_slot(50.0, Some((1, 30.0, 30.0)), 3), 2);
    assert_eq!(drop_slot(89.0, Some((2, 60.0, 30.0)), 3), 3);
    assert_eq!(drop_slot(-5.0, None, 3), 0);
    assert_eq!(drop_slot(500.0, None, 3), 3);
    assert_eq!(drop_slot(10.0, None, 0), 0);
  }

  #[test]
  fn the_drag_payload_round_trips_and_detects_a_changed_list() {
    let text = encode_drag(7, "/m/a:b.mkv");
    assert_eq!(decode_drag(&text), Some((7, "/m/a:b.mkv")));
    assert_eq!(decode_drag("file:///x"), None);
    assert_eq!(decode_drag("blockbuster-entry:x:/a"), None);
    let shown = vec!["/m/a.mkv".to_string(), "/m/b.mkv".to_string()];
    assert!(drag_is_current(&shown, 1, "/m/b.mkv"));
    assert!(!drag_is_current(&shown, 0, "/m/b.mkv"));
    assert!(!drag_is_current(&shown, 5, "/m/b.mkv"));
  }

  #[test]
  fn a_dragged_entry_ends_where_the_slot_says() {
    assert_eq!(dragged_to(0, 3), Some(2));
    assert_eq!(dragged_to(2, 0), Some(0));
    assert_eq!(dragged_to(1, 1), None);
    assert_eq!(dragged_to(1, 2), None);
    assert_eq!(dragged_to(1, 3), Some(2));
    assert_eq!(dragged_to(3, 1), Some(1));
  }

  #[test]
  fn the_list_scrolls_only_as_far_as_needed() {
    assert_eq!(scroll_target(100.0, 30.0, 50.0, 200.0), None);
    assert_eq!(scroll_target(20.0, 30.0, 50.0, 200.0), Some(20.0));
    assert_eq!(scroll_target(240.0, 30.0, 50.0, 200.0), Some(70.0));
    assert_eq!(scroll_target(220.0, 30.0, 50.0, 200.0), None);
    assert_eq!(scroll_target(10.0, 300.0, 50.0, 200.0), Some(10.0));
  }

  #[test]
  fn a_drag_near_an_edge_scrolls_that_way() {
    assert_eq!(edge_scroll(5.0, 400.0, 30.0, 20.0), -20.0);
    assert_eq!(edge_scroll(395.0, 400.0, 30.0, 20.0), 20.0);
    assert_eq!(edge_scroll(200.0, 400.0, 30.0, 20.0), 0.0);
  }
}
