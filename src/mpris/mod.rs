//! MPRIS (AC-9.5): the player shows up on the session bus as `org.mpris.MediaPlayer2.<app id>`, so the media keys,
//! the GNOME media controls and `playerctl` can play, pause, skip, seek and set the volume. It uses GIO's own D-Bus
//! (no extra crate), on the GLib main loop the rest of the app runs on. The values come from `model`; this file only
//! wires them to the engine, the session and the bus.

mod interfaces;
mod model;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use gtk::glib;
use gtk::glib::variant::ObjectPath;
use gtk::prelude::*;
use gtk::{gio, glib::Variant};

use self::interfaces::{PATH, PLAYER, ROOT};
use self::model::{Changed, Snapshot, Status};
use crate::app::{APP_ID, APP_NAME};
use crate::player::engine::Engine;
use crate::player::engine_events::PlayerEvent;
use crate::ui::session;

const LOG_DOMAIN: &str = "blockbuster";
const POLL_INTERVAL: Duration = Duration::from_millis(250);
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

thread_local! {
  /// The published player lives as long as the app: the bus callbacks and timers share it, and keeping it here is
  /// also what makes a second `install` a no-op.
  static LIVE: RefCell<Option<Rc<Mpris>>> = const { RefCell::new(None) };
}

struct Mpris {
  engine: Weak<Engine>,
  connection: RefCell<Option<gio::DBusConnection>>,
  last: RefCell<Snapshot>,
}

/// Owns the bus name and publishes the player; does nothing (and logs) when there is no session bus.
pub fn install(engine: &Rc<Engine>) {
  if LIVE.with_borrow(Option::is_some) {
    return;
  }
  let mpris = Rc::new(Mpris {
    engine: Rc::downgrade(engine),
    connection: RefCell::new(None),
    last: RefCell::new(Snapshot::empty()),
  });
  let node = match gio::DBusNodeInfo::for_xml(interfaces::XML) {
    Ok(node) => node,
    Err(error) => {
      glib::g_warning!(LOG_DOMAIN, "MPRIS interface data is invalid: {error}");
      return;
    }
  };
  let acquired = mpris.clone();
  // The name stays owned until the process ends, so the id is never needed again.
  let _owner = gio::bus_own_name(
    gio::BusType::Session,
    &format!("{ROOT}.{APP_ID}"),
    gio::BusNameOwnerFlags::NONE,
    move |connection, _| acquired.register(&node, &connection),
    |_, _| {},
    |_, name| glib::g_debug!(LOG_DOMAIN, "MPRIS name {name} not available"),
  );
  watch(&mpris, engine);
  LIVE.with_borrow_mut(|live| *live = Some(mpris));
}

/// Tells the bus about changes: by polling the engine (pause and volume have no event) and on finished seeks.
fn watch(mpris: &Rc<Mpris>, engine: &Engine) {
  let poll = Rc::downgrade(mpris);
  glib::timeout_add_local(POLL_INTERVAL, move || match poll.upgrade() {
    Some(mpris) => {
      mpris.poll();
      glib::ControlFlow::Continue
    }
    None => glib::ControlFlow::Break,
  });
  let seeked = Rc::downgrade(mpris);
  engine.on_event(move |event| {
    if let (PlayerEvent::Seeked, Some(mpris)) = (event, seeked.upgrade()) {
      mpris.emit_seeked();
    }
  });
}

impl Mpris {
  fn register(self: &Rc<Self>, node: &gio::DBusNodeInfo, connection: &gio::DBusConnection) {
    for name in [ROOT, PLAYER] {
      let Some(info) = node.lookup_interface(name) else {
        continue;
      };
      let (call, get, set) = (self.clone(), self.clone(), self.clone());
      let registered = connection
        .register_object(PATH, &info)
        .method_call(move |_, _, _, interface, method, params, invocation| {
          call.method(interface.unwrap_or(ROOT), method, &params, invocation);
        })
        .property(move |_, _, _, interface, property| get.property(interface, property))
        .set_property(move |_, _, _, interface, property, value| {
          set.set(interface, property, &value)
        })
        .build();
      if let Err(error) = registered {
        glib::g_warning!(LOG_DOMAIN, "cannot publish {name}: {error}");
      }
    }
    *self.connection.borrow_mut() = Some(connection.clone());
  }

  fn engine(&self) -> Option<Rc<Engine>> {
    self.engine.upgrade()
  }

  fn snapshot(&self) -> Snapshot {
    let Some(engine) = self.engine() else {
      return Snapshot::empty();
    };
    let mpv = engine.handle();
    let (can_go_previous, can_go_next) = session::neighbours();
    Snapshot {
      status: Status::of(engine.has_file(), engine.is_paused()),
      path: mpv.get_property::<String>("path").unwrap_or_default(),
      title: mpv
        .get_property::<String>("media-title")
        .unwrap_or_default(),
      duration: engine.duration(),
      volume: engine.volume_percent() / 100.0,
      can_go_previous,
      can_go_next,
    }
  }

  fn poll(&self) {
    let now = self.snapshot();
    let changed = model::changes(&self.last.borrow(), &now);
    *self.last.borrow_mut() = now.clone();
    if !changed.is_empty() {
      self.emit_changed(&changed, &now);
    }
  }

  fn emit_changed(&self, changed: &[Changed], now: &Snapshot) {
    self.emit(
      PROPERTIES,
      "PropertiesChanged",
      &changed_params(changed, now),
    );
  }

  fn emit_seeked(&self) {
    let position = self
      .engine()
      .and_then(|engine| engine.position())
      .unwrap_or(0.0);
    self.emit(PLAYER, "Seeked", &(model::micros(position),).to_variant());
  }

  fn emit(&self, interface: &str, signal: &str, parameters: &Variant) {
    let Some(connection) = self.connection.borrow().clone() else {
      return;
    };
    if let Err(error) = connection.emit_signal(None, PATH, interface, signal, Some(parameters)) {
      glib::g_warning!(LOG_DOMAIN, "cannot send {signal}: {error}");
    }
  }

  fn method(
    &self,
    interface: &str,
    method: &str,
    params: &Variant,
    invocation: gio::DBusMethodInvocation,
  ) {
    let result = if interface == PLAYER {
      self.player_method(method, params)
    } else {
      root_method(method)
    };
    match result {
      Ok(()) => invocation.return_value(None),
      Err(failure) => invocation.return_dbus_error(failure.name(), failure.message()),
    }
  }

  fn player_method(&self, method: &str, params: &Variant) -> Result<(), Failure> {
    let engine = self.engine().ok_or(Failure::NoPlayer)?;
    if let Some(transport) = Transport::named(method) {
      transport.run(&engine);
      return Ok(());
    }
    match method {
      "Seek" => seek(&engine, params),
      "SetPosition" => set_position(&engine, params),
      "OpenUri" => open_uri(params),
      _ => Err(Failure::UnknownMethod),
    }
  }

  fn property(&self, interface: &str, property: &str) -> Variant {
    if interface == ROOT {
      return root_property(property);
    }
    let snapshot = self.snapshot();
    match property {
      "PlaybackStatus" => snapshot.status.as_str().to_variant(),
      "Metadata" => model::metadata(&snapshot),
      "Volume" => snapshot.volume.to_variant(),
      "CanGoPrevious" => snapshot.can_go_previous.to_variant(),
      "CanGoNext" => snapshot.can_go_next.to_variant(),
      "Position" => self
        .engine()
        .and_then(|engine| engine.position())
        .map_or(0, model::micros)
        .to_variant(),
      _ => player_flag(property),
    }
  }

  fn set(&self, interface: &str, property: &str, value: &Variant) -> bool {
    let (true, "Volume", Some(volume), Some(engine)) = (
      interface == PLAYER,
      property,
      value.get::<f64>(),
      self.engine(),
    ) else {
      return false;
    };
    model::volume_to_percent(volume)
      .is_some_and(|percent| engine.set_volume_percent(percent).is_ok())
  }
}

/// The parameters of `PropertiesChanged`: interface, changed values (`a{sv}`), invalidated names (`as`).
fn changed_params(changed: &[Changed], now: &Snapshot) -> Variant {
  let values: HashMap<String, Variant> = changed
    .iter()
    .map(|change| match change {
      Changed::PlaybackStatus => ("PlaybackStatus", now.status.as_str().to_variant()),
      Changed::Metadata => ("Metadata", model::metadata(now)),
      Changed::Volume => ("Volume", now.volume.to_variant()),
      Changed::CanGoPrevious => ("CanGoPrevious", now.can_go_previous.to_variant()),
      Changed::CanGoNext => ("CanGoNext", now.can_go_next.to_variant()),
    })
    .map(|(name, value)| (name.to_string(), value))
    .collect();
  let invalidated: Vec<String> = Vec::new();
  (PLAYER, values, invalidated).to_variant()
}

/// The play state commands of the Player interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Transport {
  Play,
  Pause,
  PlayPause,
  /// Like the Stop button: pauses and rewinds the loaded file to position 0; the file and the playlist stay.
  Stop,
  Next,
  Previous,
}

impl Transport {
  const NAMES: [(&'static str, Transport); 6] = [
    ("Play", Transport::Play),
    ("Pause", Transport::Pause),
    ("PlayPause", Transport::PlayPause),
    ("Stop", Transport::Stop),
    ("Next", Transport::Next),
    ("Previous", Transport::Previous),
  ];

  fn named(method: &str) -> Option<Self> {
    Self::NAMES
      .iter()
      .find(|(name, _)| *name == method)
      .map(|(_, transport)| *transport)
  }

  /// Whether this command leaves the player paused (`Some(true)`), playing (`Some(false)`) or just flips it (`None`)
  /// when the player is `paused` now. `None` for commands that do not touch pause.
  fn pause_after(self, paused: bool) -> Option<bool> {
    match self {
      Self::Play => Some(false),
      Self::Pause => Some(true),
      Self::PlayPause => Some(!paused),
      Self::Next | Self::Previous | Self::Stop => None,
    }
  }

  fn run(self, engine: &Engine) {
    match self {
      Self::Next => session::next(),
      Self::Previous => session::previous(),
      Self::Stop => session::stop(),
      _ => {
        if let Some(pause) = self.pause_after(engine.is_paused()) {
          set_pause(engine, pause);
        }
      }
    }
  }
}

fn set_pause(engine: &Engine, pause: bool) {
  if !engine.has_file() {
    return;
  }
  if let Err(error) = engine.handle().set_property("pause", pause) {
    glib::g_warning!(LOG_DOMAIN, "cannot change pause: {error}");
  }
}

/// Why a call is answered with a D-Bus error instead of an empty reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
  InvalidArgs,
  NoPlayer,
  UnknownMethod,
}

impl Failure {
  fn name(self) -> &'static str {
    match self {
      Self::InvalidArgs => "org.freedesktop.DBus.Error.InvalidArgs",
      Self::NoPlayer => "org.freedesktop.DBus.Error.Failed",
      Self::UnknownMethod => "org.freedesktop.DBus.Error.UnknownMethod",
    }
  }

  fn message(self) -> &'static str {
    match self {
      Self::InvalidArgs => "the arguments do not fit the method",
      Self::NoPlayer => "the player is gone",
      Self::UnknownMethod => "no such method",
    }
  }
}

/// A `Seek` past the end lands on the end of the file (mpv then reports the end, and the playlist moves on as it
/// does for any file that ends).
fn seek(engine: &Engine, params: &Variant) -> Result<(), Failure> {
  let (offset,) = params.get::<(i64,)>().ok_or(Failure::InvalidArgs)?;
  let position = engine.position().unwrap_or(0.0);
  let target = model::seek_target(position, model::seconds(offset), engine.duration());
  engine.seek_absolute(target);
  Ok(())
}

/// A position for a track other than the current one is ignored, as the spec asks.
fn set_position(engine: &Engine, params: &Variant) -> Result<(), Failure> {
  let (track, position) = params
    .get::<(ObjectPath, i64)>()
    .ok_or(Failure::InvalidArgs)?;
  if track.as_str() == model::TRACK {
    engine.seek_absolute(model::seconds(position).max(0.0));
  }
  Ok(())
}

fn open_uri(params: &Variant) -> Result<(), Failure> {
  let (uri,) = params.get::<(String,)>().ok_or(Failure::InvalidArgs)?;
  let target = gio::File::for_uri(&uri)
    .path()
    .unwrap_or_else(|| std::path::PathBuf::from(uri));
  session::open(&[target]);
  Ok(())
}

fn root_method(method: &str) -> Result<(), Failure> {
  let app = gio::Application::default().ok_or(Failure::NoPlayer)?;
  match method {
    "Quit" => app.quit(),
    "Raise" => raise(&app),
    _ => return Err(Failure::UnknownMethod),
  }
  Ok(())
}

fn raise(app: &gio::Application) {
  if let Some(window) = app
    .downcast_ref::<gtk::Application>()
    .and_then(|app| app.active_window())
  {
    window.present();
  }
}

fn root_property(property: &str) -> Variant {
  match property {
    "Identity" => APP_NAME.to_variant(),
    "DesktopEntry" => APP_ID.to_variant(),
    "SupportedUriSchemes" => ["file", "http", "https"].to_variant(),
    "SupportedMimeTypes" => ["video/*", "audio/*"].to_variant(),
    "CanQuit" | "CanRaise" => true.to_variant(),
    _ => false.to_variant(),
  }
}

/// The Player interface's constant parts. `CanGoNext` and `CanGoPrevious` are not among them (they come from the
/// playlist, see `Snapshot`); play, pause and seek work whenever a file is loaded (and are harmless without one).
fn player_flag(property: &str) -> Variant {
  match property {
    "Rate" | "MinimumRate" | "MaximumRate" => 1.0_f64.to_variant(),
    _ => true.to_variant(),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn properties_changed_has_the_a_sv_shape() {
    let mut now = Snapshot::empty();
    now.status = Status::Playing;
    let params = changed_params(&[Changed::PlaybackStatus, Changed::Volume], &now);
    assert_eq!(params.type_().as_str(), "(sa{sv}as)");
    let (interface, values, invalidated) = params
      .get::<(String, HashMap<String, Variant>, Vec<String>)>()
      .unwrap();
    assert_eq!(interface, PLAYER);
    assert_eq!(
      values["PlaybackStatus"].get::<String>().as_deref(),
      Some("Playing")
    );
    assert_eq!(values["Volume"].get::<f64>(), Some(1.0));
    assert!(invalidated.is_empty());
  }

  #[test]
  fn root_properties_name_the_app() {
    assert_eq!(
      root_property("Identity").get::<String>().as_deref(),
      Some(APP_NAME)
    );
    assert_eq!(
      root_property("DesktopEntry").get::<String>().as_deref(),
      Some(APP_ID)
    );
    assert_eq!(root_property("CanQuit").get::<bool>(), Some(true));
    assert_eq!(root_property("HasTrackList").get::<bool>(), Some(false));
    assert_eq!(root_property("SupportedUriSchemes").type_().as_str(), "as");
  }

  #[test]
  fn player_flags_and_rates() {
    assert_eq!(player_flag("Rate").get::<f64>(), Some(1.0));
    assert_eq!(player_flag("CanSeek").get::<bool>(), Some(true));
  }

  #[test]
  fn failures_name_dbus_errors() {
    assert!(Failure::InvalidArgs.name().ends_with("InvalidArgs"));
    assert!(Failure::UnknownMethod.name().ends_with("UnknownMethod"));
  }

  #[test]
  fn every_transport_name_is_found() {
    for (name, transport) in Transport::NAMES {
      assert_eq!(Transport::named(name), Some(transport));
    }
    assert_eq!(Transport::named("Seek"), None);
  }

  #[test]
  fn transport_commands_set_pause() {
    assert_eq!(Transport::Play.pause_after(true), Some(false));
    assert_eq!(Transport::Pause.pause_after(false), Some(true));
    assert_eq!(Transport::Stop.pause_after(false), None);
    assert_eq!(Transport::PlayPause.pause_after(true), Some(false));
    assert_eq!(Transport::PlayPause.pause_after(false), Some(true));
    assert_eq!(Transport::Next.pause_after(false), None);
  }
}
