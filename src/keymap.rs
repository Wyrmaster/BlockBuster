//! Keys to actions, without any GTK type: the window converts its key events into `Key` and `Modifiers`.
//! The table is the default one of FR-2; the seek steps are configurable (`SeekSteps`).

use std::cell::Cell;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
  Left,
  Right,
  Up,
  Down,
  Space,
  Enter,
  Escape,
  /// A printable key, lower case.
  Char(char),
}

/// Only the modifiers that change what a key means; lock keys are not part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
  pub shift: bool,
  pub ctrl: bool,
  pub alt: bool,
  pub logo: bool,
}

impl Modifiers {
  pub const NONE: Self = Self {
    shift: false,
    ctrl: false,
    alt: false,
    logo: false,
  };
  pub const SHIFT: Self = Self {
    shift: true,
    ..Self::NONE
  };
  pub const CTRL: Self = Self {
    ctrl: true,
    ..Self::NONE
  };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
  Forward,
  Back,
}

impl Direction {
  pub fn sign(self) -> f64 {
    match self {
      Self::Forward => 1.0,
      Self::Back => -1.0,
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeekStep {
  Small,
  Medium,
  Large,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeedChange {
  Faster,
  Slower,
  Reset,
}

/// A change of the subtitle or audio delay; each step is 100 ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelayChange {
  /// Subtitles earlier or audio earlier (the delay goes down).
  Decrease,
  Increase,
  Reset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
  Seek(Direction, SeekStep),
  TogglePause,
  /// `Forward` is louder.
  Volume(Direction),
  ToggleMute,
  Speed(SpeedChange),
  /// Steps one frame and pauses.
  Frame(Direction),
  ToggleFullscreen,
  LeaveFullscreen,
  SubtitleDelay(DelayChange),
  AudioDelay(DelayChange),
  PlaylistNext,
  PlaylistPrevious,
}

impl Action {
  /// Whether holding the key repeats the action. A toggle that repeated would flicker.
  pub fn repeats(self) -> bool {
    !matches!(
      self,
      Self::TogglePause
        | Self::ToggleMute
        | Self::ToggleFullscreen
        | Self::LeaveFullscreen
        | Self::PlaylistNext
        | Self::PlaylistPrevious
        | Self::Speed(SpeedChange::Reset)
        | Self::SubtitleDelay(DelayChange::Reset)
        | Self::AudioDelay(DelayChange::Reset)
    )
  }
}

/// Default key table. A key only matches with exactly the listed modifiers.
pub fn lookup(key: Key, modifiers: Modifiers) -> Option<Action> {
  if modifiers == Modifiers::NONE {
    plain(key)
  } else if modifiers == Modifiers::SHIFT {
    shifted(key)
  } else if modifiers == Modifiers::CTRL {
    seek(key, SeekStep::Large)
  } else {
    None
  }
}

fn seek(key: Key, step: SeekStep) -> Option<Action> {
  match key {
    Key::Left => Some(Action::Seek(Direction::Back, step)),
    Key::Right => Some(Action::Seek(Direction::Forward, step)),
    _ => None,
  }
}

/// Shift+arrows seek by the medium step; Shift+G and Shift+J reset the delays (the keys are the lower case ones).
fn shifted(key: Key) -> Option<Action> {
  match key {
    Key::Char('g') => Some(Action::SubtitleDelay(DelayChange::Reset)),
    Key::Char('j') => Some(Action::AudioDelay(DelayChange::Reset)),
    other => seek(other, SeekStep::Medium),
  }
}

fn plain(key: Key) -> Option<Action> {
  use Direction::{Back, Forward};
  match key {
    Key::Left => Some(Action::Seek(Back, SeekStep::Small)),
    Key::Right => Some(Action::Seek(Forward, SeekStep::Small)),
    Key::Up => Some(Action::Volume(Forward)),
    Key::Down => Some(Action::Volume(Back)),
    Key::Space => Some(Action::TogglePause),
    Key::Enter => Some(Action::ToggleFullscreen),
    Key::Escape => Some(Action::LeaveFullscreen),
    Key::Char(character) => plain_char(character),
  }
}

fn plain_char(character: char) -> Option<Action> {
  match character {
    'm' => Some(Action::ToggleMute),
    'c' => Some(Action::Speed(SpeedChange::Faster)),
    'x' => Some(Action::Speed(SpeedChange::Slower)),
    'z' => Some(Action::Speed(SpeedChange::Reset)),
    '.' => Some(Action::Frame(Direction::Forward)),
    ',' => Some(Action::Frame(Direction::Back)),
    'f' => Some(Action::ToggleFullscreen),
    'n' => Some(Action::PlaylistNext),
    'p' => Some(Action::PlaylistPrevious),
    _ => delay_char(character),
  }
}

fn delay_char(character: char) -> Option<Action> {
  match character {
    'g' => Some(Action::SubtitleDelay(DelayChange::Decrease)),
    'h' => Some(Action::SubtitleDelay(DelayChange::Increase)),
    'j' => Some(Action::AudioDelay(DelayChange::Decrease)),
    'k' => Some(Action::AudioDelay(DelayChange::Increase)),
    _ => None,
  }
}

/// Tells a held key's repeats from fresh presses: GTK reports both as presses, a repeat has no release in between.
#[derive(Debug, Default)]
pub struct RepeatGuard {
  held: Option<u32>,
}

impl RepeatGuard {
  /// Whether this press runs its action. A repeat only does if the action repeats.
  pub fn accepts(&mut self, code: u32, action: Action) -> bool {
    let repeat = self.held.replace(code) == Some(code);
    !repeat || action.repeats()
  }

  pub fn release(&mut self, code: u32) {
    if self.held == Some(code) {
      self.held = None;
    }
  }

  /// For when the release can no longer arrive, such as the window losing focus.
  pub fn clear(&mut self) {
    self.held = None;
  }
}

/// Seek step lengths in seconds. Values are kept within 1 s to 10 min (AC-2.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeekSteps {
  small: f64,
  medium: f64,
  large: f64,
}

impl SeekSteps {
  pub const MIN: f64 = 1.0;
  pub const MAX: f64 = 600.0;

  pub fn new(small: f64, medium: f64, large: f64) -> Self {
    Self {
      small: Self::clamp(small),
      medium: Self::clamp(medium),
      large: Self::clamp(large),
    }
  }

  fn clamp(seconds: f64) -> f64 {
    if seconds.is_nan() {
      return Self::MIN;
    }
    seconds.clamp(Self::MIN, Self::MAX)
  }

  pub fn seconds(&self, step: SeekStep) -> f64 {
    match step {
      SeekStep::Small => self.small,
      SeekStep::Medium => self.medium,
      SeekStep::Large => self.large,
    }
  }
}

impl Default for SeekSteps {
  fn default() -> Self {
    Self::new(5.0, 30.0, 60.0)
  }
}

thread_local! {
  static STEPS: Cell<SeekSteps> = Cell::new(SeekSteps::default());
}

/// The seek steps in use. One source for the keys and the seek bar wheel; GTK code runs on one thread.
pub fn seek_steps() -> SeekSteps {
  STEPS.with(Cell::get)
}

/// For the preferences: takes effect with the next key press or wheel step.
pub fn set_seek_steps(steps: SeekSteps) {
  STEPS.with(|cell| cell.set(steps));
}

#[cfg(test)]
mod tests {
  use super::Direction::{Back, Forward};
  use super::*;

  fn plain_key(key: Key) -> Option<Action> {
    lookup(key, Modifiers::NONE)
  }

  #[test]
  fn arrows_seek_by_the_three_steps() {
    assert_eq!(
      lookup(Key::Left, Modifiers::NONE),
      Some(Action::Seek(Back, SeekStep::Small))
    );
    assert_eq!(
      lookup(Key::Right, Modifiers::NONE),
      Some(Action::Seek(Forward, SeekStep::Small))
    );
    assert_eq!(
      lookup(Key::Left, Modifiers::SHIFT),
      Some(Action::Seek(Back, SeekStep::Medium))
    );
    assert_eq!(
      lookup(Key::Right, Modifiers::SHIFT),
      Some(Action::Seek(Forward, SeekStep::Medium))
    );
    assert_eq!(
      lookup(Key::Left, Modifiers::CTRL),
      Some(Action::Seek(Back, SeekStep::Large))
    );
    assert_eq!(
      lookup(Key::Right, Modifiers::CTRL),
      Some(Action::Seek(Forward, SeekStep::Large))
    );
  }

  #[test]
  fn every_key_of_the_table_has_its_action() {
    assert_eq!(plain_key(Key::Up), Some(Action::Volume(Forward)));
    assert_eq!(plain_key(Key::Down), Some(Action::Volume(Back)));
    assert_eq!(plain_key(Key::Space), Some(Action::TogglePause));
    assert_eq!(plain_key(Key::Char('m')), Some(Action::ToggleMute));
    assert_eq!(
      plain_key(Key::Char('c')),
      Some(Action::Speed(SpeedChange::Faster))
    );
    assert_eq!(
      plain_key(Key::Char('x')),
      Some(Action::Speed(SpeedChange::Slower))
    );
    assert_eq!(
      plain_key(Key::Char('z')),
      Some(Action::Speed(SpeedChange::Reset))
    );
    assert_eq!(plain_key(Key::Char('.')), Some(Action::Frame(Forward)));
    assert_eq!(plain_key(Key::Char(',')), Some(Action::Frame(Back)));
    assert_eq!(plain_key(Key::Char('f')), Some(Action::ToggleFullscreen));
    assert_eq!(plain_key(Key::Enter), Some(Action::ToggleFullscreen));
    assert_eq!(plain_key(Key::Escape), Some(Action::LeaveFullscreen));
    assert_eq!(plain_key(Key::Char('n')), Some(Action::PlaylistNext));
    assert_eq!(plain_key(Key::Char('p')), Some(Action::PlaylistPrevious));
  }

  #[test]
  fn delay_keys_step_and_reset_both_delays() {
    use DelayChange::{Decrease, Increase, Reset};
    assert_eq!(
      plain_key(Key::Char('g')),
      Some(Action::SubtitleDelay(Decrease))
    );
    assert_eq!(
      plain_key(Key::Char('h')),
      Some(Action::SubtitleDelay(Increase))
    );
    assert_eq!(
      plain_key(Key::Char('j')),
      Some(Action::AudioDelay(Decrease))
    );
    assert_eq!(
      plain_key(Key::Char('k')),
      Some(Action::AudioDelay(Increase))
    );
    assert_eq!(
      lookup(Key::Char('g'), Modifiers::SHIFT),
      Some(Action::SubtitleDelay(Reset))
    );
    assert_eq!(
      lookup(Key::Char('j'), Modifiers::SHIFT),
      Some(Action::AudioDelay(Reset))
    );
    assert_eq!(lookup(Key::Char('h'), Modifiers::SHIFT), None);
    assert_eq!(lookup(Key::Char('g'), Modifiers::CTRL), None);
  }

  #[test]
  fn delay_steps_repeat_but_resets_do_not() {
    for key in ['g', 'h', 'j', 'k'] {
      assert!(plain_key(Key::Char(key)).expect("bound").repeats(), "{key}");
    }
    for key in ['g', 'j'] {
      let reset = lookup(Key::Char(key), Modifiers::SHIFT).expect("bound");
      assert!(!reset.repeats(), "shift+{key}");
    }
  }

  #[test]
  fn other_modifier_combinations_do_not_match() {
    let alt = Modifiers {
      alt: true,
      ..Modifiers::NONE
    };
    let ctrl_shift = Modifiers {
      shift: true,
      ctrl: true,
      ..Modifiers::NONE
    };
    assert_eq!(lookup(Key::Left, alt), None);
    assert_eq!(lookup(Key::Right, ctrl_shift), None);
    assert_eq!(lookup(Key::Char('c'), Modifiers::CTRL), None);
    assert_eq!(lookup(Key::Space, Modifiers::SHIFT), None);
    assert_eq!(lookup(Key::Up, Modifiers::CTRL), None);
    assert_eq!(lookup(Key::Char('q'), Modifiers::NONE), None);
  }

  #[test]
  fn holding_a_key_repeats_only_actions_that_make_sense() {
    let repeating = [
      Key::Left,
      Key::Right,
      Key::Up,
      Key::Down,
      Key::Char('c'),
      Key::Char('x'),
      Key::Char('.'),
      Key::Char(','),
    ];
    for key in repeating {
      let action = plain_key(key).expect("bound");
      assert!(action.repeats(), "{key:?} should repeat");
    }
    let single = [
      Key::Space,
      Key::Char('m'),
      Key::Char('z'),
      Key::Char('f'),
      Key::Enter,
      Key::Escape,
    ];
    for key in single {
      let action = plain_key(key).expect("bound");
      assert!(!action.repeats(), "{key:?} should not repeat");
    }
    let held_seek = lookup(Key::Right, Modifiers::CTRL).expect("bound");
    assert!(held_seek.repeats());
  }

  #[test]
  fn default_steps_are_5_30_60_seconds() {
    let steps = SeekSteps::default();
    assert_eq!(steps.seconds(SeekStep::Small), 5.0);
    assert_eq!(steps.seconds(SeekStep::Medium), 30.0);
    assert_eq!(steps.seconds(SeekStep::Large), 60.0);
  }

  #[test]
  fn steps_stay_within_one_second_and_ten_minutes() {
    let steps = SeekSteps::new(0.0, 90.0, 5000.0);
    assert_eq!(steps.seconds(SeekStep::Small), 1.0);
    assert_eq!(steps.seconds(SeekStep::Medium), 90.0);
    assert_eq!(steps.seconds(SeekStep::Large), 600.0);
    assert_eq!(
      SeekSteps::new(f64::NAN, 1.0, 1.0).seconds(SeekStep::Small),
      1.0
    );
  }

  #[test]
  fn repeat_guard_lets_repeating_actions_through() {
    let mut guard = RepeatGuard::default();
    let seek = Action::Seek(Forward, SeekStep::Small);
    assert!(guard.accepts(114, seek));
    assert!(guard.accepts(114, seek));
    guard.release(114);
    assert!(guard.accepts(114, seek));
  }

  #[test]
  fn repeat_guard_blocks_repeated_toggles_until_release() {
    let mut guard = RepeatGuard::default();
    assert!(guard.accepts(65, Action::TogglePause));
    assert!(!guard.accepts(65, Action::TogglePause));
    assert!(!guard.accepts(65, Action::TogglePause));
    guard.release(65);
    assert!(guard.accepts(65, Action::TogglePause));
  }

  #[test]
  fn repeat_guard_follows_the_last_key_and_can_be_cleared() {
    let mut guard = RepeatGuard::default();
    assert!(guard.accepts(65, Action::TogglePause));
    assert!(guard.accepts(58, Action::ToggleMute));
    assert!(guard.accepts(65, Action::TogglePause));
    guard.release(58);
    assert!(!guard.accepts(65, Action::TogglePause));
    guard.clear();
    assert!(guard.accepts(65, Action::TogglePause));
  }

  #[test]
  fn direction_signs() {
    assert_eq!(Forward.sign(), 1.0);
    assert_eq!(Back.sign(), -1.0);
  }
}
