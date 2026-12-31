//! Keys to actions, without any GTK type: the window converts its key events into `Key` and `Modifiers`.
//! The table `ACTIONS` holds the default keys of FR-2; the user's changes (FR-13) live in a `KeyMap`, the seek steps
//! are configurable (`SeekSteps`).

use std::cell::{Cell, RefCell};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
  Left,
  Right,
  Up,
  Down,
  Space,
  Enter,
  Escape,
  Tab,
  Backspace,
  Delete,
  Home,
  End,
  PageUp,
  PageDown,
  /// A function key, `F(1)` to `F(24)`.
  F(u8),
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
  /// The fixed step of the Back and Forward buttons (`BUTTON_SECONDS`); the seek-step settings do not change it.
  Button,
}

/// The length of a `SeekStep::Button` seek in seconds.
pub const BUTTON_SECONDS: f64 = 10.0;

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
  /// Shows or hides the playlist panel (a window action, handled by the session).
  TogglePlaylist,
  /// Shows or hides the subtitles (engine behaviour follows with T-56).
  ToggleSubtitles,
  /// Next subtitle track, then off.
  CycleSubtitle,
  /// Next audio track.
  CycleAudio,
  /// Pauses and rewinds the loaded file to position 0; file and playlist stay (handled by the session).
  Stop,
  /// A window-level action that lives as a GTK action with an accelerator (`win.open-files`, ...).
  App(AppAction),
}

/// The actions whose key is a GTK accelerator registered from the map, not handled by the key controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppAction {
  OpenFiles,
  OpenFolder,
  Preferences,
}

impl AppAction {
  /// The name of the GTK action the accelerator triggers.
  pub fn gtk_name(self) -> &'static str {
    match self {
      Self::OpenFiles => "win.open-files",
      Self::OpenFolder => "win.open-folder",
      Self::Preferences => "win.preferences",
    }
  }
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
        | Self::ToggleSubtitles
        | Self::CycleSubtitle
        | Self::CycleAudio
        | Self::PlaylistNext
        | Self::PlaylistPrevious
        | Self::TogglePlaylist
        | Self::Stop
        | Self::App(_)
        | Self::Speed(SpeedChange::Reset)
        | Self::SubtitleDelay(DelayChange::Reset)
        | Self::AudioDelay(DelayChange::Reset)
    )
  }
}

/// A key with exactly these modifiers; a combination only matches with the listed modifiers.
pub type KeyCombo = (Key, Modifiers);

/// The page of the preferences an action is listed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
  Playback,
  Seeking,
  Audio,
  Subtitles,
  Window,
  Playlist,
}

impl Group {
  pub const ALL: [Group; 6] = [
    Self::Playback,
    Self::Seeking,
    Self::Audio,
    Self::Subtitles,
    Self::Window,
    Self::Playlist,
  ];

  pub fn label(self) -> &'static str {
    match self {
      Self::Playback => "Playback",
      Self::Seeking => "Seeking",
      Self::Audio => "Audio",
      Self::Subtitles => "Subtitles",
      Self::Window => "Window",
      Self::Playlist => "Playlist",
    }
  }
}

/// One row of the action table: the stable id (stored in the config, never renamed), the label, the default keys.
#[derive(Debug)]
pub struct ActionDef {
  pub id: &'static str,
  pub label: &'static str,
  pub action: Action,
  pub group: Group,
  pub defaults: &'static [KeyCombo],
}

const fn plain(key: Key) -> KeyCombo {
  (key, Modifiers::NONE)
}

const fn shift(key: Key) -> KeyCombo {
  (key, Modifiers::SHIFT)
}

const fn ctrl(key: Key) -> KeyCombo {
  (key, Modifiers::CTRL)
}

const fn ctrl_shift(key: Key) -> KeyCombo {
  (
    key,
    Modifiers {
      ctrl: true,
      shift: true,
      ..Modifiers::NONE
    },
  )
}

const fn def(
  id: &'static str,
  label: &'static str,
  action: Action,
  group: Group,
  defaults: &'static [KeyCombo],
) -> ActionDef {
  ActionDef {
    id,
    label,
    action,
    group,
    defaults,
  }
}

use Direction::{Back, Forward};

/// Every keyboard action with its default keys (FR-2). The order is the order of the preferences page.
pub static ACTIONS: [ActionDef; 35] = [
  def(
    "toggle-pause",
    "Play or pause",
    Action::TogglePause,
    Group::Playback,
    &[plain(Key::Space)],
  ),
  def(
    "speed-faster",
    "Faster",
    Action::Speed(SpeedChange::Faster),
    Group::Playback,
    &[plain(Key::Char('c'))],
  ),
  def(
    "speed-slower",
    "Slower",
    Action::Speed(SpeedChange::Slower),
    Group::Playback,
    &[plain(Key::Char('x'))],
  ),
  def(
    "speed-reset",
    "Normal speed",
    Action::Speed(SpeedChange::Reset),
    Group::Playback,
    &[plain(Key::Char('z'))],
  ),
  def(
    "frame-forward",
    "Next frame",
    Action::Frame(Forward),
    Group::Playback,
    &[plain(Key::Char('.'))],
  ),
  def(
    "frame-back",
    "Previous frame",
    Action::Frame(Back),
    Group::Playback,
    &[plain(Key::Char(','))],
  ),
  def(
    "seek-back-small",
    "Seek back, small step",
    Action::Seek(Back, SeekStep::Small),
    Group::Seeking,
    &[plain(Key::Left)],
  ),
  def(
    "seek-forward-small",
    "Seek forward, small step",
    Action::Seek(Forward, SeekStep::Small),
    Group::Seeking,
    &[plain(Key::Right)],
  ),
  def(
    "seek-back-medium",
    "Seek back, medium step",
    Action::Seek(Back, SeekStep::Medium),
    Group::Seeking,
    &[shift(Key::Left)],
  ),
  def(
    "seek-forward-medium",
    "Seek forward, medium step",
    Action::Seek(Forward, SeekStep::Medium),
    Group::Seeking,
    &[shift(Key::Right)],
  ),
  def(
    "seek-back-large",
    "Seek back, large step",
    Action::Seek(Back, SeekStep::Large),
    Group::Seeking,
    &[ctrl(Key::Left)],
  ),
  def(
    "seek-forward-large",
    "Seek forward, large step",
    Action::Seek(Forward, SeekStep::Large),
    Group::Seeking,
    &[ctrl(Key::Right)],
  ),
  def(
    "seek-back-button",
    "Back 10 s (button step)",
    Action::Seek(Back, SeekStep::Button),
    Group::Seeking,
    &[ctrl_shift(Key::Left)],
  ),
  def(
    "seek-forward-button",
    "Forward 10 s (button step)",
    Action::Seek(Forward, SeekStep::Button),
    Group::Seeking,
    &[ctrl_shift(Key::Right)],
  ),
  def(
    "volume-up",
    "Volume up",
    Action::Volume(Forward),
    Group::Audio,
    &[plain(Key::Up)],
  ),
  def(
    "volume-down",
    "Volume down",
    Action::Volume(Back),
    Group::Audio,
    &[plain(Key::Down)],
  ),
  def(
    "toggle-mute",
    "Mute or unmute",
    Action::ToggleMute,
    Group::Audio,
    &[plain(Key::Char('m'))],
  ),
  def(
    "audio-delay-decrease",
    "Audio earlier (100 ms)",
    Action::AudioDelay(DelayChange::Decrease),
    Group::Audio,
    &[plain(Key::Char('j'))],
  ),
  def(
    "audio-delay-increase",
    "Audio later (100 ms)",
    Action::AudioDelay(DelayChange::Increase),
    Group::Audio,
    &[plain(Key::Char('k'))],
  ),
  def(
    "audio-delay-reset",
    "Reset audio delay",
    Action::AudioDelay(DelayChange::Reset),
    Group::Audio,
    &[shift(Key::Char('j'))],
  ),
  def(
    "subtitle-delay-decrease",
    "Subtitles earlier (100 ms)",
    Action::SubtitleDelay(DelayChange::Decrease),
    Group::Subtitles,
    &[plain(Key::Char('g'))],
  ),
  def(
    "subtitle-delay-increase",
    "Subtitles later (100 ms)",
    Action::SubtitleDelay(DelayChange::Increase),
    Group::Subtitles,
    &[plain(Key::Char('h'))],
  ),
  def(
    "subtitle-delay-reset",
    "Reset subtitle delay",
    Action::SubtitleDelay(DelayChange::Reset),
    Group::Subtitles,
    &[shift(Key::Char('g'))],
  ),
  def(
    "cycle-audio",
    "Next audio track",
    Action::CycleAudio,
    Group::Audio,
    &[shift(Key::Char('a'))],
  ),
  def(
    "toggle-subtitles",
    "Show or hide subtitles",
    Action::ToggleSubtitles,
    Group::Subtitles,
    &[plain(Key::Char('v'))],
  ),
  def(
    "cycle-subtitle",
    "Next subtitle track",
    Action::CycleSubtitle,
    Group::Subtitles,
    &[shift(Key::Char('s'))],
  ),
  def(
    "toggle-fullscreen",
    "Fullscreen",
    Action::ToggleFullscreen,
    Group::Window,
    &[plain(Key::Char('f')), plain(Key::Enter)],
  ),
  def(
    "leave-fullscreen",
    "Leave fullscreen",
    Action::LeaveFullscreen,
    Group::Window,
    &[plain(Key::Escape)],
  ),
  def(
    "open-files",
    "Open files",
    Action::App(AppAction::OpenFiles),
    Group::Window,
    &[ctrl(Key::Char('o'))],
  ),
  def(
    "open-folder",
    "Open folder",
    Action::App(AppAction::OpenFolder),
    Group::Window,
    &[ctrl_shift(Key::Char('o'))],
  ),
  def(
    "preferences",
    "Preferences",
    Action::App(AppAction::Preferences),
    Group::Window,
    &[ctrl(Key::Char(','))],
  ),
  def(
    "playlist-next",
    "Next in playlist",
    Action::PlaylistNext,
    Group::Playlist,
    &[plain(Key::Char('n'))],
  ),
  def(
    "playlist-previous",
    "Previous in playlist",
    Action::PlaylistPrevious,
    Group::Playlist,
    &[plain(Key::Char('p'))],
  ),
  def(
    "toggle-playlist",
    "Show or hide playlist",
    Action::TogglePlaylist,
    Group::Playlist,
    &[plain(Key::F(6))],
  ),
  def(
    "stop",
    "Stop",
    Action::Stop,
    Group::Playback,
    &[shift(Key::Space)],
  ),
];

/// The row of an action. Every `Action` has exactly one (a unit test checks it).
fn slot_of(action: Action) -> usize {
  ACTIONS
    .iter()
    .position(|def| def.action == action)
    .expect("every action is in ACTIONS")
}

fn slot_of_id(id: &str) -> Option<usize> {
  ACTIONS.iter().position(|def| def.id == id)
}

/// Why a key cannot be given to an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignError {
  /// The window system or a text field needs the key.
  Reserved,
  /// Another action uses it.
  Conflict(Action),
}

/// The keys of every action: the defaults of `ACTIONS` with the user's changes. A key belongs to one action at most.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyMap {
  /// Parallel to `ACTIONS`.
  keys: Vec<Vec<KeyCombo>>,
}

impl Default for KeyMap {
  fn default() -> Self {
    Self::with_overrides(&[])
  }
}

impl KeyMap {
  /// Defaults plus the stored overrides (action id and its keys; an empty list means cleared). Unknown ids and reserved
  /// keys are ignored; a key claimed twice stays with the first action in table order of the overrides, and an
  /// overridden action wins over the default of another one.
  pub fn with_overrides(overrides: &[(&str, Vec<KeyCombo>)]) -> Self {
    let mut map = Self {
      keys: vec![Vec::new(); ACTIONS.len()],
    };
    let overridden = map.apply_overrides(overrides);
    for (slot, def) in ACTIONS.iter().enumerate() {
      if !overridden[slot] {
        map.add_free(slot, def.defaults);
      }
    }
    map
  }

  fn apply_overrides(&mut self, overrides: &[(&str, Vec<KeyCombo>)]) -> Vec<bool> {
    let mut overridden = vec![false; ACTIONS.len()];
    for (id, combos) in overrides {
      if let Some(slot) = slot_of_id(id) {
        overridden[slot] = true;
        self.keys[slot].clear();
        self.add_free(slot, combos);
      }
    }
    overridden
  }

  fn add_free(&mut self, slot: usize, combos: &[KeyCombo]) {
    for &combo in combos {
      let typed = matches!(ACTIONS[slot].action, Action::App(_)) && types_text(combo);
      if !Self::reserved(combo) && !typed && self.owner(combo).is_none() {
        self.keys[slot].push(combo);
      }
    }
  }

  fn owner(&self, combo: KeyCombo) -> Option<usize> {
    self.keys.iter().position(|keys| keys.contains(&combo))
  }

  /// Keys the window system or a text field needs: Alt and Super combinations, F1 (help), F10 (menu), Ctrl+Q,
  /// Ctrl+W, Tab and Shift+Tab. (A bare modifier key cannot be a `Key`, so it never gets here.)
  pub fn reserved(combo: KeyCombo) -> bool {
    let (key, modifiers) = combo;
    if modifiers.alt || modifiers.logo {
      return true;
    }
    if matches!(key, Key::F(1) | Key::F(10)) {
      return true;
    }
    // Tab and Shift+Tab move the focus, in the window and in text fields.
    if key == Key::Tab && !modifiers.ctrl {
      return true;
    }
    modifiers == Modifiers::CTRL && matches!(key, Key::Char('q') | Key::Char('w'))
  }

  /// The keys of an action, in the order they were added.
  pub fn keys(&self, action: Action) -> &[KeyCombo] {
    &self.keys[slot_of(action)]
  }

  /// The action a key runs.
  pub fn lookup(&self, key: Key, modifiers: Modifiers) -> Option<Action> {
    self.conflict((key, modifiers))
  }

  /// The action that already uses this key.
  pub fn conflict(&self, combo: KeyCombo) -> Option<Action> {
    self.owner(combo).map(|slot| ACTIONS[slot].action)
  }

  /// Adds a key to an action (an action can have several). Refuses reserved keys and keys of other actions.
  pub fn assign(&mut self, action: Action, combo: KeyCombo) -> Result<(), AssignError> {
    if Self::reserved(combo) {
      return Err(AssignError::Reserved);
    }
    match self.conflict(combo) {
      Some(other) if other != action => Err(AssignError::Conflict(other)),
      Some(_) => Ok(()),
      None => {
        self.keys[slot_of(action)].push(combo);
        Ok(())
      }
    }
  }

  /// Gives `combo` to `action` although another action has it. That action loses the key and, when `replacing` is
  /// the key `action` gives up (changing a key instead of adding one), takes it over, so the two trade places.
  pub fn swap(
    &mut self,
    action: Action,
    combo: KeyCombo,
    replacing: Option<KeyCombo>,
  ) -> Result<(), AssignError> {
    if Self::reserved(combo) {
      return Err(AssignError::Reserved);
    }
    let own = slot_of(action);
    let held = replacing.filter(|old| self.keys[own].contains(old));
    if let Some(other) = self.owner(combo).filter(|&slot| slot != own) {
      self.keys[other].retain(|&key| key != combo);
      let typed = matches!(ACTIONS[other].action, Action::App(_));
      self.keys[other].extend(held.filter(|&key| !(typed && types_text(key))));
    }
    self.keys[own].retain(|&key| Some(key) != held);
    if !self.keys[own].contains(&combo) {
      self.keys[own].push(combo);
    }
    Ok(())
  }

  /// Removes one key of an action.
  pub fn remove(&mut self, action: Action, combo: KeyCombo) {
    self.keys[slot_of(action)].retain(|&key| key != combo);
  }

  /// Leaves the action without keys.
  pub fn clear(&mut self, action: Action) {
    self.keys[slot_of(action)].clear();
  }

  /// Back to the default keys of one action. A default key that another action took meanwhile is taken from it; the
  /// result lists those actions so the page can say so.
  pub fn reset(&mut self, action: Action) -> Vec<Action> {
    let slot = slot_of(action);
    let mut affected = Vec::new();
    self.keys[slot].clear();
    for &combo in ACTIONS[slot].defaults {
      if let Some(other) = self.owner(combo) {
        self.keys[other].retain(|&key| key != combo);
        affected.push(ACTIONS[other].action);
      }
      self.keys[slot].push(combo);
    }
    affected
  }

  pub fn reset_all(&mut self) {
    *self = Self::default();
  }

  /// Whether an action has exactly its default keys.
  pub fn is_default(&self, action: Action) -> bool {
    let slot = slot_of(action);
    same_keys(&self.keys[slot], ACTIONS[slot].defaults)
  }

  /// The actions that differ from the defaults, with their keys: what the config file stores.
  pub fn overrides(&self) -> Vec<(&'static str, Vec<KeyCombo>)> {
    ACTIONS
      .iter()
      .zip(&self.keys)
      .filter(|(def, keys)| !same_keys(keys, def.defaults))
      .map(|(def, keys)| (def.id, keys.clone()))
      .collect()
  }
}

/// The same keys, whatever their order: taking a default key away and adding it again changes nothing.
fn same_keys(left: &[KeyCombo], right: &[KeyCombo]) -> bool {
  left.len() == right.len() && left.iter().all(|combo| right.contains(combo))
}

/// Whether a text field uses this key to type or edit (a key without Ctrl, except function keys, Enter and Escape).
/// An accelerator on such a key would take it away from the field.
pub fn types_text(combo: KeyCombo) -> bool {
  let (key, modifiers) = combo;
  !modifiers.ctrl
    && !modifiers.alt
    && !modifiers.logo
    && !matches!(key, Key::F(_) | Key::Enter | Key::Escape)
}

/// Whether the key survives the config file: its text form reads back as the same key. A key such as a no-break
/// space or a control character does not.
pub fn storable(combo: KeyCombo) -> bool {
  parse_combo(&format_combo(combo)) == Some(combo)
}

/// Names of the keys that are not a single character or a function key.
const KEY_NAMES: [(&str, Key); 14] = [
  ("left", Key::Left),
  ("right", Key::Right),
  ("up", Key::Up),
  ("down", Key::Down),
  ("space", Key::Space),
  ("enter", Key::Enter),
  ("escape", Key::Escape),
  ("tab", Key::Tab),
  ("backspace", Key::Backspace),
  ("delete", Key::Delete),
  ("home", Key::Home),
  ("end", Key::End),
  ("pageup", Key::PageUp),
  ("pagedown", Key::PageDown),
];

fn key_name(key: Key) -> String {
  match key {
    Key::Char('+') => "plus".to_string(),
    Key::Char(character) => character.to_string(),
    Key::F(number) => format!("f{number}"),
    other => KEY_NAMES
      .iter()
      .find(|(_, candidate)| *candidate == other)
      .map_or_else(String::new, |(name, _)| (*name).to_string()),
  }
}

fn parse_key(name: &str) -> Option<Key> {
  let mut characters = name.chars();
  if let (Some(only), None) = (characters.next(), characters.next()) {
    return (!only.is_whitespace() && !only.is_control() && only != '+').then_some(Key::Char(only));
  }
  if name == "plus" {
    return Some(Key::Char('+'));
  }
  if let Some(number) = name
    .strip_prefix('f')
    .and_then(|digits| digits.parse::<u8>().ok())
  {
    return (1..=24).contains(&number).then_some(Key::F(number));
  }
  KEY_NAMES
    .iter()
    .find(|(candidate, _)| *candidate == name)
    .map(|(_, key)| *key)
}

/// The canonical text of a key: modifiers in the order ctrl, shift, alt, super, then the key, all lower case and
/// joined by `+` (`ctrl+shift+left`; a plus key is `plus`).
pub fn format_combo(combo: KeyCombo) -> String {
  let (key, modifiers) = combo;
  let flags = [
    (modifiers.ctrl, "ctrl"),
    (modifiers.shift, "shift"),
    (modifiers.alt, "alt"),
    (modifiers.logo, "super"),
  ];
  let mut parts: Vec<String> = flags
    .iter()
    .filter(|(held, _)| *held)
    .map(|(_, name)| (*name).to_string())
    .collect();
  parts.push(key_name(key));
  parts.join("+")
}

/// Reads the canonical text (upper case and spaces around the parts are tolerated). `None` for anything else.
pub fn parse_combo(text: &str) -> Option<KeyCombo> {
  let lower = text.trim().to_lowercase();
  let mut parts: Vec<&str> = lower.split('+').map(str::trim).collect();
  let key = parse_key(parts.pop()?)?;
  let mut modifiers = Modifiers::NONE;
  for name in parts {
    let flag = match name {
      "ctrl" => &mut modifiers.ctrl,
      "shift" => &mut modifiers.shift,
      "alt" => &mut modifiers.alt,
      "super" => &mut modifiers.logo,
      _ => return None,
    };
    if std::mem::replace(flag, true) {
      return None;
    }
  }
  Some((key, modifiers))
}

/// The text for people: `Ctrl+Shift+Left`.
pub fn display_combo(combo: KeyCombo) -> String {
  format_combo(combo)
    .split('+')
    .map(|part| {
      let mut letters = part.chars();
      letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect::<String>())
        .unwrap_or_default()
    })
    .collect::<Vec<_>>()
    .join("+")
}

/// The default table as Markdown, for the README (a test keeps the two in step).
#[cfg(test)]
pub fn default_table_markdown() -> String {
  let mut table = String::from("| Group | Action | Default keys |\n| --- | --- | --- |\n");
  for def in &ACTIONS {
    let keys: Vec<String> = def
      .defaults
      .iter()
      .map(|&combo| format!("`{}`", display_combo(combo)))
      .collect();
    table.push_str(&format!(
      "| {} | {} | {} |\n",
      def.group.label(),
      def.label,
      keys.join(", ")
    ));
  }
  table
}

thread_local! {
  static ACTIVE: RefCell<KeyMap> = RefCell::new(KeyMap::default());
  static GENERATION: Cell<u64> = const { Cell::new(0) };
}

/// The map in use; the defaults until `set_active` is called. GTK code runs on one thread.
pub fn active() -> KeyMap {
  ACTIVE.with(|map| map.borrow().clone())
}

/// For the preferences and the config load: takes effect with the next key press.
pub fn set_active(map: KeyMap) {
  ACTIVE.with(|cell| *cell.borrow_mut() = map);
  GENERATION.with(|count| count.set(count.get() + 1));
}

/// Changes with every `set_active`, so a widget can refresh what it shows (tooltips) only when the keys changed.
pub fn generation() -> u64 {
  GENERATION.with(Cell::get)
}

/// Reads the active map without cloning it.
pub fn with_active<R>(read: impl FnOnce(&KeyMap) -> R) -> R {
  ACTIVE.with(|map| read(&map.borrow()))
}

/// What the key does in the active map.
pub fn lookup(key: Key, modifiers: Modifiers) -> Option<Action> {
  ACTIVE.with(|map| map.borrow().lookup(key, modifiers))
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
      SeekStep::Button => BUTTON_SECONDS,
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
    assert_eq!(lookup(Key::Up, ctrl_shift), None);
    assert_eq!(lookup(Key::Char('c'), Modifiers::CTRL), None);
    assert_eq!(lookup(Key::Space, Modifiers::CTRL), None);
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

  fn combo(text: &str) -> KeyCombo {
    parse_combo(text).expect("valid combo")
  }

  #[test]
  fn every_action_has_one_row_and_a_unique_id() {
    let all = [
      Action::TogglePause,
      Action::ToggleMute,
      Action::ToggleFullscreen,
      Action::LeaveFullscreen,
      Action::PlaylistNext,
      Action::PlaylistPrevious,
      Action::TogglePlaylist,
      Action::Stop,
      Action::Seek(Back, SeekStep::Button),
      Action::Seek(Forward, SeekStep::Button),
    ];
    for action in all {
      assert_eq!(ACTIONS.iter().filter(|def| def.action == action).count(), 1);
    }
    for (index, def) in ACTIONS.iter().enumerate() {
      assert_eq!(slot_of(def.action), index, "{}", def.id);
      assert_eq!(slot_of_id(def.id), Some(index));
      assert!(!def.label.is_empty());
    }
    assert_eq!(ACTIONS.len(), 35);
  }

  #[test]
  fn default_table_has_no_reserved_or_shared_key() {
    let mut seen = Vec::new();
    for def in &ACTIONS {
      assert!(!def.defaults.is_empty(), "{}", def.id);
      for &key in def.defaults {
        assert!(!KeyMap::reserved(key), "{}", def.id);
        assert!(!seen.contains(&key), "{} shares a key", def.id);
        seen.push(key);
      }
    }
    for group in Group::ALL {
      assert!(ACTIONS.iter().any(|def| def.group == group), "{group:?}");
    }
  }

  #[test]
  fn defaults_reach_every_action_through_its_keys() {
    let map = KeyMap::default();
    for def in &ACTIONS {
      for &(key, modifiers) in def.defaults {
        assert_eq!(map.lookup(key, modifiers), Some(def.action), "{}", def.id);
      }
      assert!(map.is_default(def.action));
    }
    assert!(map.overrides().is_empty());
    assert_eq!(map.keys(Action::ToggleFullscreen).len(), 2);
  }

  #[test]
  fn combo_text_round_trips() {
    let samples = [
      (Key::Left, Modifiers::NONE),
      (Key::Right, Modifiers::CTRL),
      (Key::Char('g'), Modifiers::SHIFT),
      (Key::F(5), Modifiers::NONE),
      (Key::Char('+'), Modifiers::CTRL),
      (Key::PageDown, Modifiers::NONE),
      (
        Key::Left,
        Modifiers {
          shift: true,
          ctrl: true,
          alt: true,
          logo: true,
        },
      ),
    ];
    for sample in samples {
      assert_eq!(parse_combo(&format_combo(sample)), Some(sample));
    }
    for def in &ACTIONS {
      for &sample in def.defaults {
        assert_eq!(parse_combo(&format_combo(sample)), Some(sample));
      }
    }
    assert_eq!(
      format_combo((
        Key::Left,
        Modifiers {
          ctrl: true,
          shift: true,
          ..Modifiers::NONE
        }
      )),
      "ctrl+shift+left"
    );
    assert_eq!(format_combo((Key::Char('+'), Modifiers::NONE)), "plus");
  }

  #[test]
  fn combo_text_is_read_tolerantly_and_garbage_is_refused() {
    assert_eq!(combo("Ctrl + Shift + LEFT"), combo("ctrl+shift+left"));
    assert_eq!(combo("shift+left"), (Key::Left, Modifiers::SHIFT));
    assert_eq!(combo("f"), (Key::Char('f'), Modifiers::NONE));
    assert_eq!(combo("f12"), (Key::F(12), Modifiers::NONE));
    for bad in [
      "",
      "+",
      "ctrl+",
      "ctrl+ctrl+a",
      "hyper+a",
      "ab",
      "f0",
      "f25",
      "f1x",
      "ctrl+shift",
      "a+b",
      " ",
      "ctrl++",
    ] {
      assert_eq!(parse_combo(bad), None, "{bad:?}");
    }
  }

  #[test]
  fn display_text_is_for_people() {
    assert_eq!(display_combo(combo("ctrl+shift+left")), "Ctrl+Shift+Left");
    assert_eq!(display_combo(combo("g")), "G");
    assert_eq!(display_combo(combo("f11")), "F11");
  }

  #[test]
  fn reserved_keys_stay_with_the_window_system() {
    for text in [
      "alt+left",
      "super+f",
      "alt+f4",
      "f1",
      "f10",
      "shift+f10",
      "ctrl+q",
      "ctrl+w",
      "alt+shift+a",
    ] {
      assert!(KeyMap::reserved(combo(text)), "{text}");
    }
    for text in ["tab", "shift+tab"] {
      assert!(KeyMap::reserved(combo(text)), "{text}");
    }
    for text in [
      "ctrl+tab",
      "q",
      "w",
      "ctrl+left",
      "f11",
      "shift+q",
      "ctrl+shift+q",
      "space",
    ] {
      assert!(!KeyMap::reserved(combo(text)), "{text}");
    }
    let mut map = KeyMap::default();
    assert_eq!(
      map.assign(Action::TogglePause, combo("ctrl+q")),
      Err(AssignError::Reserved)
    );
    assert_eq!(
      map.swap(Action::TogglePause, combo("alt+a"), None),
      Err(AssignError::Reserved)
    );
    assert!(map.is_default(Action::TogglePause));
  }

  #[test]
  fn assign_adds_keys_and_reports_conflicts() {
    let mut map = KeyMap::default();
    assert_eq!(map.assign(Action::TogglePause, combo("d")), Ok(()));
    assert_eq!(map.assign(Action::TogglePause, combo("d")), Ok(()));
    assert_eq!(map.keys(Action::TogglePause), [combo("space"), combo("d")]);
    assert_eq!(
      map.lookup(Key::Char('d'), Modifiers::NONE),
      Some(Action::TogglePause)
    );
    assert_eq!(map.conflict(combo("m")), Some(Action::ToggleMute));
    assert_eq!(map.conflict(combo("d")), Some(Action::TogglePause));
    assert_eq!(map.conflict(combo("y")), None);
    assert_eq!(
      map.assign(Action::TogglePause, combo("m")),
      Err(AssignError::Conflict(Action::ToggleMute))
    );
    assert_eq!(map.keys(Action::ToggleMute), [combo("m")]);
    assert!(!map.is_default(Action::TogglePause));
  }

  #[test]
  fn swap_trades_the_keys_of_two_actions() {
    let mut map = KeyMap::default();
    assert_eq!(
      map.swap(Action::TogglePause, combo("m"), Some(combo("space"))),
      Ok(())
    );
    assert_eq!(map.keys(Action::TogglePause), [combo("m")]);
    assert_eq!(map.keys(Action::ToggleMute), [combo("space")]);
  }

  #[test]
  fn text_typing_keys_never_reach_an_app_action() {
    let open = Action::App(AppAction::OpenFiles);
    let map = KeyMap::with_overrides(&[("open-files", vec![combo("y"), combo("ctrl+x")])]);
    assert_eq!(map.keys(open), [combo("ctrl+x")]);
    let mut map = KeyMap::default();
    let old = map.keys(open)[0];
    map.assign(Action::TogglePause, combo("y")).unwrap();
    assert_eq!(map.swap(Action::TogglePause, old, Some(combo("y"))), Ok(()));
    assert!(
      map.keys(open).is_empty(),
      "the plain key y is not handed over"
    );
  }

  #[test]
  fn swap_without_a_replaced_key_only_takes_the_key() {
    let mut map = KeyMap::default();
    assert_eq!(map.swap(Action::TogglePause, combo("m"), None), Ok(()));
    assert_eq!(map.keys(Action::TogglePause), [combo("space"), combo("m")]);
    assert!(map.keys(Action::ToggleMute).is_empty());
    assert_eq!(
      map.swap(Action::TogglePause, combo("y"), Some(combo("space"))),
      Ok(())
    );
    assert_eq!(map.keys(Action::TogglePause), [combo("m"), combo("y")]);
  }

  #[test]
  fn remove_clear_and_reset_per_action() {
    let mut map = KeyMap::default();
    map.remove(Action::ToggleFullscreen, combo("enter"));
    assert_eq!(map.keys(Action::ToggleFullscreen), [combo("f")]);
    map.clear(Action::ToggleFullscreen);
    assert!(map.keys(Action::ToggleFullscreen).is_empty());
    assert_eq!(map.lookup(Key::Char('f'), Modifiers::NONE), None);
    assert_eq!(map.overrides(), vec![("toggle-fullscreen", Vec::new())]);
    assert!(map.reset(Action::ToggleFullscreen).is_empty());
    assert!(map.is_default(Action::ToggleFullscreen));
    assert!(map.overrides().is_empty());
  }

  #[test]
  fn reset_takes_default_keys_back_from_other_actions() {
    let mut map = KeyMap::default();
    map.clear(Action::ToggleMute);
    assert_eq!(map.assign(Action::TogglePause, combo("m")), Ok(()));
    assert_eq!(map.reset(Action::ToggleMute), vec![Action::TogglePause]);
    assert_eq!(map.keys(Action::ToggleMute), [combo("m")]);
    assert_eq!(map.keys(Action::TogglePause), [combo("space")]);
  }

  #[test]
  fn reset_all_restores_every_default() {
    let mut map = KeyMap::default();
    map.clear(Action::TogglePause);
    map.assign(Action::ToggleMute, combo("d")).expect("free");
    map.reset_all();
    assert_eq!(map, KeyMap::default());
  }

  #[test]
  fn binding_f6_to_another_action_leaves_the_playlist_toggle_without_a_key() {
    let map = KeyMap::with_overrides(&[("toggle-pause", vec![combo("f6")])]);
    assert_eq!(
      map.lookup(Key::F(6), Modifiers::NONE),
      Some(Action::TogglePause)
    );
    assert!(map.keys(Action::TogglePlaylist).is_empty());
  }

  #[test]
  fn overrides_without_the_playlist_toggle_give_it_the_default_f6() {
    let map = KeyMap::with_overrides(&[("toggle-pause", vec![combo("p")])]);
    assert_eq!(map.keys(Action::TogglePlaylist), [combo("f6")]);
    assert_eq!(
      map.lookup(Key::F(6), Modifiers::NONE),
      Some(Action::TogglePlaylist)
    );
  }

  #[test]
  fn overrides_round_trip_through_with_overrides() {
    let mut map = KeyMap::default();
    map.assign(Action::TogglePause, combo("d")).expect("free");
    map.clear(Action::PlaylistNext);
    let stored = map.overrides();
    assert_eq!(stored.len(), 2);
    let borrowed: Vec<(&str, Vec<KeyCombo>)> = stored.clone();
    assert_eq!(KeyMap::with_overrides(&borrowed), map);
  }

  #[test]
  fn damaged_overrides_fall_back_to_the_defaults() {
    let overrides = vec![
      ("no-such-action", vec![combo("a")]),
      ("toggle-mute", vec![combo("ctrl+q"), combo("alt+m")]),
      ("speed-faster", vec![combo("space")]),
    ];
    let map = KeyMap::with_overrides(&overrides);
    assert!(map.keys(Action::ToggleMute).is_empty());
    assert_eq!(
      map.keys(Action::Speed(SpeedChange::Faster)),
      [combo("space")]
    );
    assert!(
      map.keys(Action::TogglePause).is_empty(),
      "the overridden action wins the key"
    );
    assert_eq!(map.lookup(Key::Char('a'), Modifiers::NONE), None);
    assert!(map.is_default(Action::PlaylistNext));
  }

  #[test]
  fn a_key_claimed_twice_stays_with_the_first_override() {
    let overrides = vec![
      ("toggle-mute", vec![combo("d")]),
      ("playlist-next", vec![combo("d"), combo("e")]),
    ];
    let map = KeyMap::with_overrides(&overrides);
    assert_eq!(map.keys(Action::ToggleMute), [combo("d")]);
    assert_eq!(map.keys(Action::PlaylistNext), [combo("e")]);
  }

  #[test]
  fn lookup_follows_the_active_map() {
    assert_eq!(lookup(Key::Char('d'), Modifiers::NONE), None);
    let mut map = KeyMap::default();
    map.assign(Action::TogglePause, combo("d")).expect("free");
    map.clear(Action::ToggleMute);
    set_active(map.clone());
    assert_eq!(active(), map);
    assert_eq!(
      lookup(Key::Char('d'), Modifiers::NONE),
      Some(Action::TogglePause)
    );
    assert_eq!(lookup(Key::Char('m'), Modifiers::NONE), None);
    set_active(KeyMap::default());
    assert_eq!(
      lookup(Key::Char('m'), Modifiers::NONE),
      Some(Action::ToggleMute)
    );
  }

  #[test]
  fn markdown_table_lists_every_action_with_its_keys() {
    let table = default_table_markdown();
    assert!(table.starts_with("| Group | Action | Default keys |"));
    assert_eq!(table.lines().count(), ACTIONS.len() + 2);
    assert!(table.contains("| Seeking | Seek forward, large step | `Ctrl+Right` |"));
    assert!(table.contains("| Window | Fullscreen | `F`, `Enter` |"));
  }

  #[test]
  fn the_button_step_is_fixed_and_has_its_own_keys() {
    assert_eq!(SeekSteps::default().seconds(SeekStep::Button), 10.0);
    assert_eq!(
      SeekSteps::new(1.0, 600.0, 600.0).seconds(SeekStep::Button),
      10.0
    );
    let map = KeyMap::default();
    let back = Action::Seek(Back, SeekStep::Button);
    assert_eq!(map.keys(back), [combo("ctrl+shift+left")]);
    assert_eq!(map.lookup(Key::Space, Modifiers::SHIFT), Some(Action::Stop));
    assert!(!Action::Stop.repeats());
    assert!(back.repeats());
  }

  #[test]
  fn no_default_key_is_reserved() {
    for def in &ACTIONS {
      for &key in def.defaults {
        assert!(!KeyMap::reserved(key), "{}", def.id);
      }
    }
    for text in ["ctrl+shift+left", "ctrl+shift+right", "shift+space"] {
      assert!(
        ACTIONS
          .iter()
          .any(|def| def.defaults.contains(&combo(text))),
        "{text}"
      );
    }
  }

  #[test]
  fn taking_a_default_key_away_and_back_is_not_a_change() {
    let mut map = KeyMap::default();
    let fullscreen = Action::ToggleFullscreen;
    map.remove(fullscreen, combo("f"));
    assert!(!map.is_default(fullscreen));
    map.assign(fullscreen, combo("f")).unwrap();
    assert_eq!(map.keys(fullscreen), [combo("enter"), combo("f")]);
    assert!(map.is_default(fullscreen));
    assert!(map.overrides().is_empty());
  }

  #[test]
  fn keys_a_text_field_types_are_told_apart() {
    assert!(types_text(combo("a")));
    assert!(types_text(combo("shift+a")));
    assert!(types_text(combo("left")));
    assert!(types_text(combo("backspace")));
    assert!(!types_text(combo("ctrl+o")));
    assert!(!types_text(combo("f5")));
    assert!(!types_text(combo("enter")));
  }

  #[test]
  fn only_keys_that_read_back_are_storable() {
    assert!(storable(combo("ctrl+shift+left")));
    assert!(storable((Key::Char('+'), Modifiers::NONE)));
    assert!(!storable((Key::Char('\u{a0}'), Modifiers::NONE)));
    assert!(!storable((Key::Char('\u{7}'), Modifiers::NONE)));
    assert!(!storable((Key::Char(' '), Modifiers::NONE)));
  }

  #[test]
  fn changing_the_active_map_bumps_the_generation() {
    let before = generation();
    set_active(KeyMap::default());
    assert_eq!(generation(), before + 1);
    assert_eq!(with_active(|map| map.keys(Action::TogglePause).len()), 1);
  }

  /// The table between the markers of the README is the default table. `BLOCKBUSTER_UPDATE_README=1` rewrites it.
  #[test]
  fn readme_key_table_is_current() {
    const START: &str = "<!-- keys:start -->\n";
    const END: &str = "<!-- keys:end -->";
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/README.md");
    let readme = std::fs::read_to_string(path).expect("README.md can be read");
    let (before, rest) = readme
      .split_once(START)
      .expect("README has the keys:start marker");
    let (current, after) = rest
      .split_once(END)
      .expect("README has the keys:end marker");
    let table = default_table_markdown();
    if current == table {
      return;
    }
    if std::env::var_os("BLOCKBUSTER_UPDATE_README").is_some() {
      std::fs::write(path, format!("{before}{START}{table}{END}{after}"))
        .expect("README.md can be written");
      return;
    }
    panic!(
      "the key table in README.md is out of date; \
       run: BLOCKBUSTER_UPDATE_README=1 cargo test readme_key_table_is_current"
    );
  }

  #[test]
  fn direction_signs() {
    assert_eq!(Forward.sign(), 1.0);
    assert_eq!(Back.sign(), -1.0);
  }
}
