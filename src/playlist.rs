//! The playlist model of FR-5, without any GTK or mpv type. The app loads one file at a time, so this model only
//! decides which item is current and which one follows or precedes it, for repeat and shuffle alike.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Repeat {
  #[default]
  Off,
  One,
  All,
}

impl Repeat {
  /// The order of the repeat button: off, one, all, off.
  pub fn cycle(self) -> Self {
    match self {
      Self::Off => Self::One,
      Self::One => Self::All,
      Self::All => Self::Off,
    }
  }
}

/// Items in list order plus a play order (a permutation of the item indexes). Without shuffle the play order is the
/// list order; with shuffle it is random, with the current item first, and is drawn again after each full round.
#[derive(Debug, Clone)]
pub struct Playlist {
  items: Vec<PathBuf>,
  order: Vec<usize>,
  /// Position in `order` of the current item.
  pos: Option<usize>,
  repeat: Repeat,
  shuffle: bool,
  rng: u64,
}

impl Default for Playlist {
  fn default() -> Self {
    Self::new(0x9E37_79B9_7F4A_7C15)
  }
}

impl Playlist {
  /// `seed` drives the shuffle; tests pass a fixed one, the app a time based one.
  pub fn new(seed: u64) -> Self {
    Self {
      items: Vec::new(),
      order: Vec::new(),
      pos: None,
      repeat: Repeat::Off,
      shuffle: false,
      rng: seed | 1,
    }
  }

  pub fn items(&self) -> &[PathBuf] {
    &self.items
  }

  pub fn len(&self) -> usize {
    self.items.len()
  }

  #[allow(dead_code, reason = "used by the media drop in T-28")]
  pub fn is_empty(&self) -> bool {
    self.items.is_empty()
  }

  pub fn repeat(&self) -> Repeat {
    self.repeat
  }

  pub fn set_repeat(&mut self, repeat: Repeat) {
    self.repeat = repeat;
  }

  pub fn shuffle(&self) -> bool {
    self.shuffle
  }

  /// Index in `items()` of the current item.
  pub fn current_index(&self) -> Option<usize> {
    self.pos.map(|pos| self.order[pos])
  }

  pub fn current(&self) -> Option<&Path> {
    self
      .current_index()
      .map(|index| self.items[index].as_path())
  }

  /// Replaces the list and makes the first item current (none when the list is empty).
  pub fn set_items(&mut self, items: Vec<PathBuf>) {
    self.items = items;
    self.rebuild_order(if self.items.is_empty() { None } else { Some(0) });
  }

  /// Replaces the list and makes the item at `current` the current one (the first of the play order with shuffle).
  /// Out of range keeps the first item current.
  pub fn set_items_around(&mut self, items: Vec<PathBuf>, current: usize) {
    self.items = items;
    let current = if current < self.items.len() {
      current
    } else {
      0
    };
    self.rebuild_order(if self.items.is_empty() {
      None
    } else {
      Some(current)
    });
  }

  /// Appends items; the current item stays. The first items added to an empty list become current. With shuffle the
  /// new items go to random places after the current one, so the played history stays intact.
  #[allow(dead_code, reason = "used by the media drop in T-28")]
  pub fn append(&mut self, new_items: Vec<PathBuf>) {
    let first_new = self.items.len();
    self.items.extend(new_items);
    if self.pos.is_none() {
      let first = if self.items.len() > first_new {
        Some(first_new)
      } else {
        None
      };
      self.rebuild_order(first);
      return;
    }
    for index in first_new..self.items.len() {
      self.insert_into_order(index);
    }
  }

  /// Inserts items so the first one gets the place `index` (past the end appends); the current item stays the same
  /// item. In an empty list the first new item becomes current. With shuffle the play order of the old items stays
  /// and the new ones go to random places after the current one.
  pub fn insert_at(&mut self, index: usize, new_items: Vec<PathBuf>) {
    let count = new_items.len();
    if count == 0 {
      return;
    }
    let index = index.min(self.items.len());
    let current = self.current_index();
    self.items.splice(index..index, new_items);
    let Some(current) = current else {
      self.rebuild_order(Some(index));
      return;
    };
    if !self.shuffle {
      self.rebuild_order(Some(Self::index_after_insert(current, index, count)));
      return;
    }
    for entry in &mut self.order {
      *entry = Self::index_after_insert(*entry, index, count);
    }
    for new in index..index + count {
      self.insert_into_order(new);
    }
  }

  fn index_after_insert(entry: usize, at: usize, count: usize) -> usize {
    if entry >= at {
      entry + count
    } else {
      entry
    }
  }

  /// Makes the item at `index` current; false when out of range. The play order stays as it is.
  pub fn select(&mut self, index: usize) -> bool {
    match self.order.iter().position(|&entry| entry == index) {
      Some(pos) => {
        self.pos = Some(pos);
        true
      }
      None => false,
    }
  }

  /// Removes an item. Removing the current item makes the item that followed it in the play order current; false when
  /// out of range. The play order of the other items stays as it is.
  pub fn remove(&mut self, index: usize) -> bool {
    let Some(removed) = self.order.iter().position(|&entry| entry == index) else {
      return false;
    };
    self.items.remove(index);
    self.order.remove(removed);
    for entry in &mut self.order {
      if *entry > index {
        *entry -= 1;
      }
    }
    self.pos = match self.pos {
      _ if self.order.is_empty() => None,
      Some(pos) if pos > removed => Some(pos - 1),
      Some(pos) => Some(pos.min(self.order.len() - 1)),
      None => None,
    };
    true
  }

  /// Moves an item to a new place in the list; the current item stays the same item. With shuffle the play order stays
  /// as it is (it only follows the moved indexes).
  pub fn move_item(&mut self, from: usize, to: usize) -> bool {
    if from >= self.items.len() || to >= self.items.len() {
      return false;
    }
    let item = self.items.remove(from);
    self.items.insert(to, item);
    if self.shuffle {
      for entry in &mut self.order {
        *entry = Self::index_after_move(*entry, from, to);
      }
    } else {
      let current = self
        .current_index()
        .map(|cur| Self::index_after_move(cur, from, to));
      self.rebuild_order(current);
    }
    true
  }

  pub fn set_shuffle(&mut self, shuffle: bool) {
    self.shuffle = shuffle;
    self.rebuild_order(self.current_index());
  }

  /// The item to play after the current one ended on its own: repeat one stays on it. The caller has to load the file
  /// again even when the returned item is the current one (a replay). Without a current item (`pos == None`, an empty
  /// list) there is nothing to play, whatever the repeat mode.
  pub fn next_on_end(&mut self) -> Option<&Path> {
    if self.repeat == Repeat::One && self.pos.is_some() {
      return self.current();
    }
    self.next()
  }

  /// The item after the current one (the next button). Past the last item it wraps with repeat all, otherwise there is
  /// none and the current item stays.
  pub fn next(&mut self) -> Option<&Path> {
    let pos = self.pos?;
    if pos + 1 < self.order.len() {
      self.pos = Some(pos + 1);
    } else if self.repeat == Repeat::All {
      self.wrap_around();
    } else {
      return None;
    }
    self.current()
  }

  /// The item before the current one. Before the first item it wraps with repeat all, otherwise there is none and the
  /// current item stays (the caller then restarts it).
  pub fn previous(&mut self) -> Option<&Path> {
    let pos = self.pos?;
    if pos > 0 {
      self.pos = Some(pos - 1);
    } else if self.repeat == Repeat::All {
      self.pos = Some(self.order.len() - 1);
    } else {
      return None;
    }
    self.current()
  }

  /// Whether the next button has an item to go to: one follows the current item in the play order, or repeat all
  /// wraps around. Exactly when `next` returns an item. False without a current item.
  pub fn has_next(&self) -> bool {
    self
      .pos
      .is_some_and(|pos| pos + 1 < self.order.len() || self.repeat == Repeat::All)
  }

  /// Whether the previous button has an item to go to: one precedes the current item in the play order, or repeat all
  /// wraps around. Exactly when `previous` returns an item. False without a current item.
  pub fn has_previous(&self) -> bool {
    self
      .pos
      .is_some_and(|pos| pos > 0 || self.repeat == Repeat::All)
  }

  fn wrap_around(&mut self) {
    if self.shuffle && self.order.len() > 1 {
      // A new round must not start with the item that just ended it.
      let last = self.order[self.order.len() - 1];
      self.order = (0..self.items.len()).collect();
      self.shuffle_order();
      if self.order[0] == last {
        let other = 1 + self.random_below(self.order.len() - 1);
        self.order.swap(0, other);
      }
    }
    self.pos = Some(0);
  }

  /// Puts a new item into the play order: at its list place without shuffle, at a random place after the current item
  /// with shuffle.
  #[allow(dead_code, reason = "used by the media drop in T-28")]
  fn insert_into_order(&mut self, index: usize) {
    if self.shuffle {
      let after = self.pos.map_or(0, |pos| pos + 1);
      let place = after + self.random_below(self.order.len() - after + 1);
      self.order.insert(place, index);
    } else {
      self.order.push(index);
    }
  }

  fn index_after_move(cur: usize, from: usize, to: usize) -> usize {
    if cur == from {
      to
    } else if from < cur && cur <= to {
      cur - 1
    } else if to <= cur && cur < from {
      cur + 1
    } else {
      cur
    }
  }

  /// Rebuilds the play order with `current` (an index into `items`) as the first entry when shuffled.
  fn rebuild_order(&mut self, current: Option<usize>) {
    self.order = (0..self.items.len()).collect();
    match current {
      None => self.pos = None,
      Some(index) if self.shuffle => {
        self.order.swap_remove(index);
        self.shuffle_order();
        self.order.insert(0, index);
        self.pos = Some(0);
      }
      Some(index) => self.pos = Some(index),
    }
  }

  fn shuffle_order(&mut self) {
    for i in (1..self.order.len()).rev() {
      let j = self.random_below(i + 1);
      self.order.swap(i, j);
    }
  }

  fn random_below(&mut self, bound: usize) -> usize {
    (self.next_random() % bound as u64) as usize
  }

  /// xorshift64: good enough for a play order and keeps the module free of a dependency.
  fn next_random(&mut self) -> u64 {
    let mut x = self.rng;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    self.rng = x;
    x
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const SEEDS: [u64; 6] = [0, 1, 42, 7, 1234, u64::MAX];

  fn list(count: usize) -> Playlist {
    list_seeded(count, 42)
  }

  fn list_seeded(count: usize, seed: u64) -> Playlist {
    let mut playlist = Playlist::new(seed);
    playlist.set_items(
      (0..count)
        .map(|i| PathBuf::from(format!("{i}.mkv")))
        .collect(),
    );
    playlist
  }

  impl Playlist {
    /// The indexes in play order, from the current item on, until the round ends.
    fn play_order(&mut self) -> Vec<usize> {
      let mut order = vec![self.current_index().unwrap()];
      while self.next().is_some() {
        order.push(self.current_index().unwrap());
      }
      order
    }
  }

  fn is_permutation(playlist: &Playlist) -> bool {
    let mut order = playlist.order.clone();
    order.sort_unstable();
    order == (0..playlist.len()).collect::<Vec<_>>()
  }

  #[test]
  fn replacing_around_a_current_item_keeps_it_current() {
    for shuffle in [false, true] {
      let mut playlist = list(1);
      playlist.set_shuffle(shuffle);
      playlist.set_items_around(
        (0..5).map(|i| PathBuf::from(format!("{i}.mkv"))).collect(),
        3,
      );
      assert_eq!(playlist.current_index(), Some(3));
      assert!(is_permutation(&playlist));
      if !shuffle {
        assert_eq!(name(playlist.next()), Some("4.mkv".to_string()));
        assert_eq!(name(playlist.previous()), Some("3.mkv".to_string()));
        assert_eq!(name(playlist.previous()), Some("2.mkv".to_string()));
      }
    }
    let mut playlist = list(2);
    playlist.set_items_around(vec![PathBuf::from("a.mkv")], 9);
    assert_eq!(playlist.current_index(), Some(0));
  }

  fn name(path: Option<&Path>) -> Option<String> {
    path.map(|p| p.to_string_lossy().into_owned())
  }

  #[test]
  fn empty_list_has_no_current_and_no_neighbors() {
    let mut playlist = Playlist::default();
    assert!(playlist.is_empty());
    assert_eq!(playlist.current(), None);
    assert_eq!(playlist.next(), None);
    assert_eq!(playlist.previous(), None);
    assert_eq!(playlist.next_on_end(), None);
  }

  fn assert_queries_match_moves(playlist: &Playlist) {
    for index in 0..playlist.len() {
      let mut at = playlist.clone();
      at.select(index);
      let (next, previous) = (at.has_next(), at.has_previous());
      assert_eq!(at.clone().next().is_some(), next);
      assert_eq!(at.clone().previous().is_some(), previous);
    }
  }

  #[test]
  fn neighbour_queries_agree_with_next_and_previous() {
    for seed in SEEDS {
      for repeat in [Repeat::Off, Repeat::One, Repeat::All] {
        for shuffle in [false, true] {
          for count in 0..4 {
            let mut playlist = list_seeded(count, seed);
            playlist.set_repeat(repeat);
            playlist.set_shuffle(shuffle);
            assert_queries_match_moves(&playlist);
          }
        }
      }
    }
  }

  #[test]
  fn neighbours_at_the_edges_follow_repeat() {
    let mut playlist = list(3);
    assert!(!playlist.has_previous());
    assert!(playlist.has_next());
    playlist.select(2);
    assert!(playlist.has_previous());
    assert!(!playlist.has_next());
    playlist.set_repeat(Repeat::One);
    assert!(!playlist.has_next());
    playlist.set_repeat(Repeat::All);
    assert!(playlist.has_next());
    playlist.select(0);
    assert!(playlist.has_previous());
    let mut single = list(1);
    assert!(!single.has_next() && !single.has_previous());
    single.set_repeat(Repeat::All);
    assert!(single.has_next() && single.has_previous());
  }

  #[test]
  fn set_items_starts_at_the_first_item() {
    let playlist = list(3);
    assert_eq!(playlist.current_index(), Some(0));
    assert_eq!(playlist.len(), 3);
  }

  #[test]
  fn next_walks_forward_and_stops_at_the_end_with_repeat_off() {
    let mut playlist = list(3);
    assert_eq!(name(playlist.next()).as_deref(), Some("1.mkv"));
    assert_eq!(name(playlist.next()).as_deref(), Some("2.mkv"));
    assert_eq!(playlist.next(), None);
    assert_eq!(playlist.current_index(), Some(2));
  }

  #[test]
  fn previous_walks_back_and_stops_at_the_start_with_repeat_off() {
    let mut playlist = list(3);
    playlist.select(2);
    assert_eq!(name(playlist.previous()).as_deref(), Some("1.mkv"));
    assert_eq!(name(playlist.previous()).as_deref(), Some("0.mkv"));
    assert_eq!(playlist.previous(), None);
    assert_eq!(playlist.current_index(), Some(0));
  }

  #[test]
  fn repeat_all_wraps_in_both_directions() {
    let mut playlist = list(3);
    playlist.set_repeat(Repeat::All);
    assert_eq!(name(playlist.previous()).as_deref(), Some("2.mkv"));
    assert_eq!(name(playlist.next()).as_deref(), Some("0.mkv"));
  }

  #[test]
  fn repeat_one_replays_on_end_but_the_next_button_moves_on() {
    let mut playlist = list(3);
    playlist.set_repeat(Repeat::One);
    assert_eq!(name(playlist.next_on_end()).as_deref(), Some("0.mkv"));
    assert_eq!(name(playlist.next()).as_deref(), Some("1.mkv"));
  }

  #[test]
  fn end_of_last_item_with_repeat_off_finishes_the_list() {
    let mut playlist = list(2);
    assert_eq!(name(playlist.next_on_end()).as_deref(), Some("1.mkv"));
    assert_eq!(playlist.next_on_end(), None);
  }

  #[test]
  fn repeat_cycles_off_one_all() {
    assert_eq!(Repeat::Off.cycle(), Repeat::One);
    assert_eq!(Repeat::One.cycle(), Repeat::All);
    assert_eq!(Repeat::All.cycle(), Repeat::Off);
  }

  #[test]
  fn shuffle_plays_every_item_once_per_round() {
    for seed in SEEDS {
      let mut playlist = list_seeded(8, seed);
      playlist.set_shuffle(true);
      let mut seen = playlist.play_order();
      assert_eq!(seen[0], 0);
      seen.sort_unstable();
      assert_eq!(seen, (0..8).collect::<Vec<_>>());
    }
  }

  #[test]
  fn shuffle_actually_changes_the_order_for_most_seeds() {
    let changed = SEEDS
      .iter()
      .filter(|&&seed| {
        let mut playlist = list_seeded(12, seed);
        playlist.set_shuffle(true);
        playlist.play_order() != (0..12).collect::<Vec<_>>()
      })
      .count();
    assert!(changed >= SEEDS.len() - 1);
  }

  #[test]
  fn shuffle_with_repeat_all_starts_a_new_round_with_another_item() {
    for seed in SEEDS {
      let mut playlist = list_seeded(5, seed);
      playlist.set_shuffle(true);
      playlist.set_repeat(Repeat::All);
      for _ in 0..40 {
        let before = playlist.current_index();
        playlist.next();
        assert_ne!(playlist.current_index(), before);
        assert!(is_permutation(&playlist));
      }
    }
  }

  #[test]
  fn previous_in_shuffle_goes_back_through_the_played_order() {
    for seed in SEEDS {
      let mut playlist = list_seeded(6, seed);
      playlist.set_shuffle(true);
      let first = playlist.current_index();
      playlist.next();
      let second = playlist.current_index();
      playlist.next();
      playlist.previous();
      assert_eq!(playlist.current_index(), second);
      playlist.previous();
      assert_eq!(playlist.current_index(), first);
    }
  }

  #[test]
  fn turning_shuffle_on_or_off_keeps_the_current_item() {
    let mut playlist = list(6);
    playlist.select(3);
    playlist.set_shuffle(true);
    assert_eq!(playlist.current_index(), Some(3));
    playlist.set_shuffle(false);
    assert_eq!(playlist.current_index(), Some(3));
    assert_eq!(name(playlist.next()).as_deref(), Some("4.mkv"));
  }

  #[test]
  fn single_item_shuffle_repeat_all_stays_on_it() {
    let mut playlist = list(1);
    playlist.set_shuffle(true);
    playlist.set_repeat(Repeat::All);
    assert_eq!(name(playlist.next()).as_deref(), Some("0.mkv"));
  }

  #[test]
  fn select_rejects_out_of_range() {
    let mut playlist = list(2);
    assert!(!playlist.select(2));
    assert!(playlist.select(1));
    assert_eq!(playlist.current_index(), Some(1));
  }

  #[test]
  fn append_keeps_current_and_fills_an_empty_list() {
    let mut playlist = Playlist::new(1);
    playlist.append(vec![PathBuf::from("a"), PathBuf::from("b")]);
    assert_eq!(playlist.current_index(), Some(0));
    playlist.select(1);
    playlist.append(vec![PathBuf::from("c")]);
    assert_eq!(playlist.current_index(), Some(1));
    assert_eq!(playlist.len(), 3);
  }

  #[test]
  fn remove_before_current_keeps_the_same_item() {
    let mut playlist = list(4);
    playlist.select(2);
    assert!(playlist.remove(0));
    assert_eq!(name(playlist.current()).as_deref(), Some("2.mkv"));
  }

  #[test]
  fn remove_current_selects_the_following_item_or_the_last() {
    let mut playlist = list(3);
    playlist.select(1);
    playlist.remove(1);
    assert_eq!(name(playlist.current()).as_deref(), Some("2.mkv"));
    playlist.remove(1);
    assert_eq!(name(playlist.current()).as_deref(), Some("0.mkv"));
    playlist.remove(0);
    assert_eq!(playlist.current(), None);
    assert!(!playlist.remove(0));
  }

  fn names(playlist: &Playlist) -> Vec<String> {
    playlist
      .items()
      .iter()
      .map(|path| path.to_string_lossy().into_owned())
      .collect()
  }

  fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
  }

  #[test]
  fn insert_at_puts_the_items_at_the_place_and_keeps_the_current_item() {
    for shuffle in [false, true] {
      for at in [0, 1, 2, 3, 99] {
        let mut playlist = list(3);
        playlist.set_shuffle(shuffle);
        playlist.select(2);
        playlist.insert_at(at, paths(&["a.mkv", "b.mkv"]));
        let place = at.min(3);
        let all = names(&playlist);
        assert_eq!(all.len(), 5);
        assert_eq!(all[place], "a.mkv");
        assert_eq!(all[place + 1], "b.mkv");
        let current = playlist.current_index().expect("current");
        assert_eq!(all[current], "2.mkv", "shuffle {shuffle} at {at}");
        assert!(is_permutation(&playlist), "shuffle {shuffle} at {at}");
      }
    }
  }

  #[test]
  fn insert_at_in_an_empty_list_makes_the_first_new_item_current() {
    let mut playlist = Playlist::new(1);
    playlist.insert_at(5, paths(&["a.mkv", "b.mkv"]));
    assert_eq!(playlist.current_index(), Some(0));
    assert_eq!(names(&playlist), ["a.mkv", "b.mkv"]);
    playlist.insert_at(0, Vec::new());
    assert_eq!(playlist.len(), 2);
  }

  #[test]
  fn insert_at_in_a_shuffled_list_still_plays_every_item_once() {
    for seed in SEEDS {
      let mut playlist = list_seeded(6, seed);
      playlist.set_shuffle(true);
      playlist.insert_at(2, paths(&["a.mkv", "b.mkv", "c.mkv"]));
      let played = playlist.play_order();
      let mut sorted = played.clone();
      sorted.sort_unstable();
      sorted.dedup();
      assert_eq!(sorted.len(), played.len(), "seed {seed}");
      assert!(is_permutation(&playlist), "seed {seed}");
    }
  }

  #[test]
  fn move_item_keeps_the_current_item() {
    let mut playlist = list(4);
    playlist.select(1);
    assert!(playlist.move_item(3, 0));
    assert_eq!(name(playlist.current()).as_deref(), Some("1.mkv"));
    assert!(playlist.move_item(1, 3));
    assert_eq!(name(playlist.current()).as_deref(), Some("1.mkv"));
    assert!(playlist.move_item(0, 1));
    assert_eq!(name(playlist.current()).as_deref(), Some("1.mkv"));
    assert!(!playlist.move_item(0, 9));
  }

  #[test]
  fn defaults_are_repeat_off_and_no_shuffle() {
    let playlist = Playlist::default();
    assert_eq!(playlist.repeat(), Repeat::Off);
    assert!(!playlist.shuffle());
  }

  #[test]
  fn seed_zero_still_shuffles() {
    let mut playlist = list_seeded(10, 0);
    playlist.set_shuffle(true);
    assert_ne!(playlist.play_order(), (0..10).collect::<Vec<_>>());
  }

  #[test]
  fn previous_with_repeat_all_in_shuffle_wraps_to_the_last_of_the_round() {
    for seed in SEEDS {
      let mut playlist = list_seeded(5, seed);
      playlist.set_shuffle(true);
      playlist.set_repeat(Repeat::All);
      let last = *playlist.order.last().unwrap();
      playlist.previous();
      assert_eq!(playlist.current_index(), Some(last));
    }
  }

  #[test]
  fn next_on_end_with_repeat_one_on_an_empty_list_is_none() {
    let mut playlist = Playlist::default();
    playlist.set_repeat(Repeat::One);
    assert_eq!(playlist.next_on_end(), None);
  }

  #[test]
  fn shuffle_edits_keep_the_current_item_and_a_permutation() {
    for seed in SEEDS {
      let mut playlist = list_seeded(8, seed);
      playlist.set_shuffle(true);
      playlist.next();
      playlist.next();
      let current = name(playlist.current());
      playlist.remove(0);
      assert_eq!(name(playlist.current()), current);
      assert!(is_permutation(&playlist));
      playlist.append(vec![PathBuf::from("x"), PathBuf::from("y")]);
      assert_eq!(name(playlist.current()), current);
      assert!(is_permutation(&playlist));
      playlist.move_item(5, 1);
      assert_eq!(name(playlist.current()), current);
      assert!(is_permutation(&playlist));
      playlist.select(3);
      assert_eq!(playlist.current_index(), Some(3));
      assert!(is_permutation(&playlist));
    }
  }

  #[test]
  fn shuffle_edits_keep_the_played_history() {
    for seed in SEEDS {
      let mut playlist = list_seeded(8, seed);
      playlist.set_shuffle(true);
      playlist.next();
      let before = name(playlist.current());
      playlist.next();
      playlist.append(vec![PathBuf::from("x")]);
      playlist.move_item(7, 0);
      playlist.previous();
      assert_eq!(name(playlist.current()), before);
    }
  }

  #[test]
  fn appended_items_in_shuffle_come_after_the_current_one() {
    for seed in SEEDS {
      let mut playlist = list_seeded(4, seed);
      playlist.set_shuffle(true);
      playlist.next();
      playlist.append(vec![PathBuf::from("x")]);
      let pos = playlist.pos.unwrap();
      assert!(playlist.order[pos + 1..].contains(&4));
    }
  }

  #[test]
  fn remove_current_in_shuffle_plays_the_next_of_the_order() {
    for seed in SEEDS {
      let mut playlist = list_seeded(5, seed);
      playlist.set_shuffle(true);
      let following = name(Some(&playlist.items[playlist.order[1]]));
      assert!(playlist.remove(playlist.current_index().unwrap()));
      assert_eq!(name(playlist.current()), following);
      assert!(is_permutation(&playlist));
    }
  }
}
