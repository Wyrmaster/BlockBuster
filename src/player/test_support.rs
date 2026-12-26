//! Headless test setup: generated clips and a real mpv driven through the production `SeekController`.
//!
//! Clips are generated with ffmpeg into `target/testmedia/`. Without ffmpeg/ffprobe the tests skip, unless
//! `BLOCKBUSTER_REQUIRE_FFMPEG=1` is set (CI), which turns that into a failure. `BLOCKBUSTER_TEST_ENCODER` forces
//! the video encoder (default: the first of libx264, libvpx-vp9 that this ffmpeg has).

use std::cell::Cell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use libmpv2::events::Event;
use libmpv2::Mpv;

use super::error::Result;
use super::options;
use super::seek::SeekCommand;
use super::seek_controller::{self, MpvSink, SeekController, SeekSink};

pub const WAIT: Duration = Duration::from_secs(60);
pub const FPS: f64 = 25.0;
/// Bump when the encode settings change, so cached clips are regenerated.
const GENERATOR_VERSION: u32 = 1;
/// mpeg4 is not a candidate: its encoder forces a keyframe about every 24 s whatever `-g` says.
/// Long enough that a slow CI runner never trips the guard; a stall then fails the test instead of passing it.
const TEST_STALL_TIMEOUT: Duration = Duration::from_secs(30);

const ENCODERS: [&str; 2] = ["libx264", "libvpx-vp9"];
/// "No keyframe after the first one" for the encoders' keyframe interval.
const NO_KEYFRAMES: u32 = 100_000;

pub struct Clip {
  pub path: PathBuf,
  pub seconds: f64,
}

pub struct Clips {
  /// 640x360, 20 s, a keyframe every 10 s. Cheap to decode, for the tests that are not about decode distance.
  pub short: Clip,
  /// 1920x1080, 60 s, one keyframe at 0 s only: a seek to 55 s has to decode 55 s of video (AC-1.6).
  pub sparse: Clip,
  /// 1920x1080, 60 s, a keyframe every 2 s, to compare against `sparse`.
  pub reference: Clip,
}

struct Spec {
  name: &'static str,
  size: &'static str,
  seconds: u32,
  /// Frames between keyframes; `None` for a single keyframe at the start.
  keyframe_every: Option<u32>,
  keyframes: usize,
}

const SHORT: Spec = Spec {
  name: "short",
  size: "640x360",
  seconds: 20,
  keyframe_every: Some(250),
  keyframes: 2,
};
const SPARSE: Spec = Spec {
  name: "sparse",
  size: "1920x1080",
  seconds: 60,
  keyframe_every: None,
  keyframes: 1,
};
const REFERENCE: Spec = Spec {
  name: "reference",
  size: "1920x1080",
  seconds: 60,
  keyframe_every: Some(50),
  keyframes: 30,
};

/// The generated clips, or `None` (with a note) when ffmpeg is not installed. Panics when generation fails.
pub fn clips() -> Option<&'static Clips> {
  static CLIPS: OnceLock<std::result::Result<Option<Clips>, String>> = OnceLock::new();
  match CLIPS.get_or_init(generate_clips) {
    Ok(clips) => clips.as_ref(),
    Err(message) => panic!("{message}"),
  }
}

fn require_ffmpeg() -> bool {
  std::env::var("BLOCKBUSTER_REQUIRE_FFMPEG").is_ok_and(|value| value == "1")
}

/// Whether ffmpeg and ffprobe can be run; a missing tool is only an error when CI demands them.
fn tools_available() -> std::result::Result<bool, String> {
  for tool in ["ffmpeg", "ffprobe"] {
    match Command::new(tool).arg("-version").output() {
      Ok(_) => {}
      Err(error) if error.kind() == ErrorKind::NotFound && !require_ffmpeg() => {
        eprintln!("note: {tool} is not installed, skipping the engine seek tests");
        return Ok(false);
      }
      Err(error) => return Err(format!("cannot run {tool}: {error}")),
    }
  }
  Ok(true)
}

fn make_clip(dir: &Path, spec: &Spec, encoder: &str) -> std::result::Result<Clip, String> {
  Ok(Clip {
    path: encode(dir, spec, encoder)?,
    seconds: f64::from(spec.seconds),
  })
}

fn generate_clips() -> std::result::Result<Option<Clips>, String> {
  if !tools_available()? {
    return Ok(None);
  }
  let encoder = pick_encoder()?;
  let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/testmedia");
  std::fs::create_dir_all(&dir)
    .map_err(|error| format!("cannot create {}: {error}", dir.display()))?;
  Ok(Some(Clips {
    short: make_clip(&dir, &SHORT, &encoder)?,
    sparse: make_clip(&dir, &SPARSE, &encoder)?,
    reference: make_clip(&dir, &REFERENCE, &encoder)?,
  }))
}

pub(super) fn run(program: &str, args: &[&str]) -> std::result::Result<Output, String> {
  let output = Command::new(program)
    .args(args)
    .output()
    .map_err(|error| format!("cannot run {program}: {error}"))?;
  if output.status.success() {
    return Ok(output);
  }
  let stderr = String::from_utf8_lossy(&output.stderr);
  Err(format!(
    "{program} {args:?} failed ({}): {stderr}",
    output.status
  ))
}

pub(super) fn pick_encoder() -> std::result::Result<String, String> {
  if let Ok(forced) = std::env::var("BLOCKBUSTER_TEST_ENCODER") {
    return Ok(forced);
  }
  let output = run("ffmpeg", &["-hide_banner", "-encoders"])?;
  let listing = String::from_utf8_lossy(&output.stdout);
  let has = |name: &str| {
    listing
      .lines()
      .any(|line| line.split_whitespace().nth(1) == Some(name))
  };
  ENCODERS
    .iter()
    .find(|name| has(name))
    .map(|name| (*name).to_string())
    .ok_or_else(|| format!("this ffmpeg has none of the video encoders {ENCODERS:?}"))
}

pub(super) fn encoder_args(encoder: &str, gop: u32) -> Vec<String> {
  let gop_text = gop.to_string();
  let mut args = vec![
    "-c:v".to_string(),
    encoder.to_string(),
    "-pix_fmt".into(),
    "yuv420p".into(),
  ];
  let extra: &[&str] = match encoder {
    "libx264" => &["-preset", "ultrafast", "-crf", "35", "-sc_threshold", "0"],
    "libvpx-vp9" => &[
      "-deadline",
      "realtime",
      "-cpu-used",
      "8",
      "-row-mt",
      "1",
      "-b:v",
      "0",
      "-crf",
      "45",
    ],
    _ => &[],
  };
  args.extend(extra.iter().map(|arg| (*arg).to_string()));
  args.extend([
    "-g".into(),
    gop_text.clone(),
    "-keyint_min".into(),
    gop_text,
  ]);
  args
}

fn file_name(spec: &Spec, encoder: &str) -> String {
  let mut hasher = DefaultHasher::new();
  (
    GENERATOR_VERSION,
    encoder,
    spec.size,
    spec.seconds,
    spec.keyframe_every,
  )
    .hash(&mut hasher);
  format!("{}-{:016x}.mkv", spec.name, hasher.finish())
}

/// Returns the cached clip, or encodes it to a unique partial file and renames it into place.
fn encode(dir: &Path, spec: &Spec, encoder: &str) -> std::result::Result<PathBuf, String> {
  let target = dir.join(file_name(spec, encoder));
  if target.exists() {
    check_keyframes(&target, spec)?;
    return Ok(target);
  }
  let partial = dir.join(format!(
    "partial-{}-{}",
    std::process::id(),
    file_name(spec, encoder)
  ));
  let result = encode_to(&partial, spec, encoder).and_then(|()| check_keyframes(&partial, spec));
  if let Err(error) = result {
    let _ = std::fs::remove_file(&partial);
    return Err(error);
  }
  std::fs::rename(&partial, &target)
    .map_err(|error| format!("cannot move the clip into place: {error}"))?;
  Ok(target)
}

fn encode_to(partial: &Path, spec: &Spec, encoder: &str) -> std::result::Result<(), String> {
  let source = format!(
    "testsrc2=size={}:rate={FPS}:duration={}",
    spec.size, spec.seconds
  );
  let gop = spec.keyframe_every.unwrap_or(NO_KEYFRAMES);
  let mut args: Vec<String> = ["-y", "-loglevel", "error", "-f", "lavfi", "-i"]
    .map(String::from)
    .to_vec();
  args.push(source);
  args.extend(encoder_args(encoder, gop));
  args.extend([
    "-an".into(),
    "-f".into(),
    "matroska".into(),
    partial.display().to_string(),
  ]);
  let args: Vec<&str> = args.iter().map(String::as_str).collect();
  let started = Instant::now();
  run("ffmpeg", &args)?;
  eprintln!(
    "note: generated {} with {encoder} in {:?}",
    spec.name,
    started.elapsed()
  );
  Ok(())
}

/// Fails loudly when the clip does not have the keyframe structure the tests rely on. Counts keyframe packets
/// (not decoded frames), which works for every codec.
fn check_keyframes(path: &Path, spec: &Spec) -> std::result::Result<(), String> {
  let file = path.display().to_string();
  let args = [
    "-v",
    "error",
    "-select_streams",
    "v:0",
    "-show_entries",
    "packet=flags",
    "-of",
    "csv=p=0",
    &file,
  ];
  let output = run("ffprobe", &args)?;
  let found = String::from_utf8_lossy(&output.stdout)
    .lines()
    .filter(|flags| flags.starts_with('K'))
    .count();
  if found == spec.keyframes {
    return Ok(());
  }
  Err(format!(
    "{} has {found} keyframes, expected {}",
    spec.name, spec.keyframes
  ))
}

/// Wraps the real sink and counts the commands that actually reach mpv.
pub struct CountingSink {
  inner: MpvSink,
  count: Rc<Cell<usize>>,
}

impl SeekSink for CountingSink {
  fn send(&self, seq: u64, command: SeekCommand) -> Result<()> {
    self.count.set(self.count.get() + 1);
    self.inner.send(seq, command)
  }
}

pub struct Harness {
  mpv: Rc<Mpv>,
  seeks: SeekController<CountingSink>,
  sent: Rc<Cell<usize>>,
  errors: Vec<String>,
}

impl Harness {
  /// Starts loading `clip` (paused) like `Engine::load` does, without waiting for it.
  pub fn load(clip: &Clip) -> Self {
    let mpv = Mpv::with_initializer(|init| options::apply_headless(&init)).expect("mpv starts");
    seek_controller::observe(&mpv).expect("observe properties");
    let mpv = Rc::new(mpv);
    let sent = Rc::new(Cell::new(0));
    let sink = CountingSink {
      inner: MpvSink::new(Rc::downgrade(&mpv)),
      count: sent.clone(),
    };
    let mut harness = Self {
      mpv,
      seeks: SeekController::new(sink).with_stall_timeout(TEST_STALL_TIMEOUT),
      sent,
      errors: Vec::new(),
    };
    harness.seeks.reset();
    let path = clip.path.to_str().expect("utf-8 path");
    harness.mpv.command("loadfile", &[path]).expect("loadfile");
    harness
  }

  /// Loads `clip` and returns once playback has restarted and the duration is known.
  pub fn open(clip: &Clip) -> Self {
    let mut harness = Self::load(clip);
    harness.pump_until(|restarted| *restarted);
    harness.drain();
    harness
  }

  pub fn seek_absolute(&mut self, seconds: f64) {
    self
      .seeks
      .seek_absolute(seconds, Instant::now())
      .expect("seek");
  }

  pub fn seek_relative(&mut self, delta: f64) {
    self
      .seeks
      .seek_relative(delta, Instant::now())
      .expect("seek");
  }

  pub fn commands_sent(&self) -> usize {
    self.sent.get()
  }

  pub fn time_pos(&self) -> f64 {
    self.mpv.get_property::<f64>("time-pos").expect("time-pos")
  }

  /// Handles one event if one is ready, without waiting.
  pub fn pump_ready(&mut self) {
    self.pump(0.0);
  }

  /// Runs the event loop until no seek is running, held or pending.
  pub fn settle(&mut self) {
    let deadline = Instant::now() + WAIT;
    while self.seeks.busy() {
      assert!(
        Instant::now() < deadline,
        "seeks did not settle in {WAIT:?}"
      );
      self.pump(0.05);
    }
    assert!(
      self.errors.is_empty(),
      "mpv reported errors: {:?}",
      self.errors
    );
  }

  /// Time from the seek command until mpv reports the playback restart.
  pub fn time_to_restart(&mut self, seconds: f64) -> Duration {
    let started = Instant::now();
    self.seek_absolute(seconds);
    self.settle();
    started.elapsed()
  }

  fn pump_until(&mut self, done: impl Fn(&bool) -> bool) {
    let deadline = Instant::now() + WAIT;
    loop {
      assert!(Instant::now() < deadline, "no event within {WAIT:?}");
      if self.pump(0.05).is_some_and(|restart| done(&restart)) {
        return;
      }
    }
  }

  fn drain(&mut self) {
    while self.pump(0.0).is_some() {}
  }

  /// Handles at most one event exactly like the app does; returns whether it was a playback restart.
  fn pump(&mut self, timeout: f64) -> Option<bool> {
    let mpv = self.mpv.clone();
    let polled = mpv.wait_event(timeout);
    let restart = polled
      .as_ref()
      .map(|polled| matches!(polled, Ok(Event::PlaybackRestart)));
    if let Some(polled) = &polled {
      if let Err(error) = polled {
        self.errors.push(format!("{error:?}"));
      }
      self
        .seeks
        .handle_polled(polled, Instant::now())
        .expect("handle event");
    }
    self.seeks.check_stall(Instant::now()).expect("stall check");
    assert_eq!(
      self.seeks.stalls(),
      0,
      "a seek only finished through the stall guard, not through mpv"
    );
    restart
  }
}
