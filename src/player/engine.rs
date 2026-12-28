use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use gtk::glib;
use libmpv2::events::Event;
use libmpv2::Mpv;

use super::engine_events::{self, PlayerEvent};
use super::engine_keys;
use super::engine_props::VOLUME_DEFAULT;
use super::engine_tracks;
use super::error::Result;
use super::ffi;
use super::hwdec::{self, HwDecoding};
use super::options;
use super::seek_controller::{self, MpvSink, SeekController};
use crate::store::config::Config;

const LOG_DOMAIN: &str = "blockbuster";

type LoadHook = Box<dyn Fn(&str)>;
type LoadHooks = Rc<RefCell<Vec<LoadHook>>>;
type EventHook = Box<dyn Fn(PlayerEvent)>;
type EventHooks = Rc<RefCell<Vec<EventHook>>>;
type SharedController = Rc<RefCell<SeekController<MpvSink>>>;

pub struct Engine {
  /// Only `None` while `Drop` takes the handle apart.
  mpv: Option<Rc<Mpv>>,
  seeks: SharedController,
  /// The speed last asked for; repeated key presses must not wait for mpv to report the previous one.
  pub(super) speed: Cell<f64>,
  /// Likewise for the volume: every change goes through `set_volume_percent`, so this is what mpv will have.
  pub(super) volume: Cell<f64>,
  /// The delays last asked for, in milliseconds (see `volume`).
  pub(super) sub_delay_ms: Cell<i32>,
  pub(super) audio_delay_ms: Cell<i32>,
  /// The subtitle track that showed last, for the key that turns subtitles back on after they were turned off.
  pub(super) last_subtitle: Rc<Cell<Option<i64>>>,
  /// The track last asked for (`Some(None)` is off) until the track list shows it: quick key presses must not read the
  /// state from before the previous press. Cleared with `last_subtitle` when a file loads.
  pub(super) pending_audio: Rc<Cell<Option<Option<i64>>>>,
  pub(super) pending_subtitle: Rc<Cell<Option<Option<i64>>>>,
  /// Called with the `path` of every file mpv has finished loading, whatever started the load, for parts of the UI
  /// that follow the file (the seek bar previews).
  load_hooks: LoadHooks,
  /// Called with every end of file, pause and finished seek (see `engine_events`).
  event_hooks: EventHooks,
}

impl Engine {
  pub fn new() -> Result<Self> {
    Self::with_hwdec(Config::load().effective_hwdec())
  }

  pub fn with_hwdec(hwdec: HwDecoding) -> Result<Self> {
    let mut mpv = Mpv::with_initializer(|init| options::apply(&init, hwdec))?;
    engine_keys::configure(&mpv)?;
    engine_tracks::configure(&mpv)?;
    seek_controller::observe(&mpv)?;
    hwdec::observe(&mpv)?;
    engine_events::observe(&mpv)?;
    let (sender, receiver) = async_channel::bounded::<()>(1);
    mpv.set_wakeup_callback(move || {
      let _ = sender.try_send(());
    });
    let mpv = Rc::new(mpv);
    let seeks = Rc::new(RefCell::new(SeekController::new(MpvSink::new(
      Rc::downgrade(&mpv),
    ))));
    let load_hooks = LoadHooks::default();
    let last_subtitle = Rc::new(Cell::new(None));
    let pending_audio = Rc::new(Cell::new(None));
    let pending_subtitle = Rc::new(Cell::new(None));
    // First in the list, so it runs before the hooks that restore the tracks of a file.
    let (last, audio, subtitle) = (
      last_subtitle.clone(),
      pending_audio.clone(),
      pending_subtitle.clone(),
    );
    load_hooks.borrow_mut().push(Box::new(move |_| {
      last.set(None);
      audio.set(None);
      subtitle.set(None);
    }));
    let event_hooks = EventHooks::default();
    spawn_event_task(
      receiver,
      Rc::downgrade(&mpv),
      seeks.clone(),
      Hooks {
        load: load_hooks.clone(),
        events: event_hooks.clone(),
        probe_video: Cell::new(false),
      },
    );
    Ok(Self {
      mpv: Some(mpv),
      seeks,
      speed: Cell::new(1.0),
      volume: Cell::new(VOLUME_DEFAULT),
      sub_delay_ms: Cell::new(0),
      audio_delay_ms: Cell::new(0),
      last_subtitle,
      pending_audio,
      pending_subtitle,
      load_hooks,
      event_hooks,
    })
  }

  pub fn handle(&self) -> &Rc<Mpv> {
    self.mpv()
  }

  fn mpv(&self) -> &Rc<Mpv> {
    self.mpv.as_ref().expect("the handle is only taken in drop")
  }

  /// `target` is a file path or a URL, whatever mpv can open.
  pub fn load(&self, target: &str) -> Result<()> {
    self.load_path(Path::new(target))
  }

  /// Like `load` for a path as the file system has it: the bytes go to mpv as they are, UTF-8 or not.
  pub fn load_path(&self, target: &Path) -> Result<()> {
    self.seeks.borrow_mut().reset();
    ffi::command_os(self.mpv(), "loadfile", &[target.as_os_str()])
  }

  /// `hook` runs on the main context when mpv reports a loaded file (`FileLoaded`), with its `path` property.
  /// It must not call `on_load` itself.
  pub fn on_load(&self, hook: impl Fn(&str) + 'static) {
    self.load_hooks.borrow_mut().push(Box::new(hook));
  }

  /// `hook` runs on the main context for every `PlayerEvent`. It must not call `on_event` itself.
  pub fn on_event(&self, hook: impl Fn(PlayerEvent) + 'static) {
    self.event_hooks.borrow_mut().push(Box::new(hook));
  }

  /// Seeks are exact, asynchronous and coalesced: the latest request wins, one seek is in flight at a time.
  pub fn seek_absolute(&self, seconds: f64) {
    let result = self
      .seeks
      .borrow_mut()
      .seek_absolute(seconds, Instant::now());
    after_send(&self.seeks, result);
  }

  pub fn seek_relative(&self, delta: f64) {
    let result = self.seeks.borrow_mut().seek_relative(delta, Instant::now());
    after_send(&self.seeks, result);
  }
}

impl Drop for Engine {
  /// libmpv2 frees the wakeup callback box before `mpv_destroy`, so mpv could still call it in between.
  /// Replacing it with a no-op first makes mpv wait for a running callback; that needs `&mut Mpv`, which is
  /// only available when this is the last strong handle (the render context is gone by then).
  fn drop(&mut self) {
    let Some(mpv) = self.mpv.take() else {
      return;
    };
    match Rc::try_unwrap(mpv) {
      Ok(mut mpv) => mpv.set_wakeup_callback(|| {}),
      Err(_) => glib::g_debug!(LOG_DOMAIN, "mpv handle still shared at shutdown"),
    }
  }
}

/// Arms the stall guard for a seek that just went out and reports a failed send.
fn after_send(seeks: &SharedController, result: Result<bool>) {
  match result {
    Ok(true) => arm_stall_guard(seeks),
    Ok(false) => {}
    Err(error) => glib::g_warning!(LOG_DOMAIN, "seek failed: {error}"),
  }
}

fn arm_stall_guard(seeks: &SharedController) {
  let weak = Rc::downgrade(seeks);
  let delay = seeks.borrow().stall_timeout() + Duration::from_millis(10);
  glib::timeout_add_local_once(delay, move || {
    let Some(seeks) = weak.upgrade() else {
      return;
    };
    let result = seeks.borrow_mut().check_stall(Instant::now());
    after_send(&seeks, result);
  });
}

/// What the event task calls back into.
struct Hooks {
  load: LoadHooks,
  events: EventHooks,
  /// Set when a file has loaded and its first playback start has not been checked for a video decoder yet.
  probe_video: Cell<bool>,
}

/// mpv's wakeup callback runs on an mpv thread; events are drained here on the GLib main context.
/// The task holds only a weak handle so it never keeps mpv alive.
fn spawn_event_task(
  receiver: async_channel::Receiver<()>,
  mpv: Weak<Mpv>,
  seeks: SharedController,
  hooks: Hooks,
) {
  glib::spawn_future_local(async move {
    while receiver.recv().await.is_ok() {
      let Some(mpv) = mpv.upgrade() else {
        break;
      };
      drain_events(&mpv, &seeks, &hooks);
    }
  });
}

fn drain_events(mpv: &Mpv, seeks: &SharedController, hooks: &Hooks) {
  while let Some(polled) = mpv.wait_event(0.0) {
    match &polled {
      Ok(event) => {
        log_event(event);
        log_decoder(event);
        notify_bench(event);
        notify_loaded(mpv, event, &hooks.load);
        check_video_decoder(mpv, event, hooks);
      }
      Err(error) => log_event_error(error),
    }
    notify_player_event(&polled, &hooks.events);
    let result = seeks.borrow_mut().handle_polled(&polled, Instant::now());
    after_send(seeks, result);
  }
}

fn log_decoder(event: &Event) {
  if let Event::PropertyChange { name, change, .. } = event {
    hwdec::on_property(name, change);
  }
}

fn notify_loaded(mpv: &Mpv, event: &Event, hooks: &LoadHooks) {
  if !matches!(event, Event::FileLoaded) {
    return;
  }
  // Not `get_property::<String>`: that fails for a file name that is not UTF-8.
  if let Some(bytes) = ffi::property_bytes(mpv, "path") {
    let path = String::from_utf8_lossy(&bytes);
    for hook in hooks.borrow().iter() {
      hook(&path);
    }
  }
}

/// After a file loads, the first playback start tells whether the video decoder works; if not, say so once.
fn check_video_decoder(mpv: &Mpv, event: &Event, hooks: &Hooks) {
  match event {
    Event::FileLoaded => hooks.probe_video.set(true),
    Event::PlaybackRestart if hooks.probe_video.replace(false) => {
      report_missing_decoder(mpv, hooks)
    }
    _ => {}
  }
}

fn report_missing_decoder(mpv: &Mpv, hooks: &Hooks) {
  if !engine_events::video_decoder_missing(mpv) {
    return;
  }
  for hook in hooks.events.borrow().iter() {
    hook(PlayerEvent::NoVideoDecoder);
  }
}

fn notify_player_event(polled: &libmpv2::Result<Event>, hooks: &EventHooks) {
  let player_event = match polled {
    Ok(Event::PropertyChange { name, change, .. }) => engine_events::from_property(name, change),
    Err(error) => engine_events::from_error(error),
    _ => None,
  };
  if let Some(player_event) = player_event {
    for hook in hooks.borrow().iter() {
      hook(player_event);
    }
  }
}

fn notify_bench(event: &Event) {
  if matches!(event, Event::PlaybackRestart) {
    crate::bench::probe::on_restart();
  }
}

/// mpv's `MPV_ERROR_VO_INIT_FAILED`: reported when the render context goes away while closing.
const VO_INIT_FAILED: i32 = -15;

fn log_event_error(error: &libmpv2::Error) {
  if matches!(error, libmpv2::Error::Raw(code) if *code == VO_INIT_FAILED) {
    glib::g_debug!(LOG_DOMAIN, "mpv event error: {error:?}");
  } else {
    glib::g_warning!(LOG_DOMAIN, "mpv event error: {error:?}");
  }
}

fn log_event(event: &Event) {
  match event {
    Event::FileLoaded | Event::VideoReconfig | Event::PlaybackRestart | Event::EndFile(_) => {
      glib::g_debug!(LOG_DOMAIN, "mpv event: {event:?}");
    }
    _ => {}
  }
}
