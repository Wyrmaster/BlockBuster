use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::glib;
use libmpv2::Mpv;

use super::audio::{self, AudioOutcome, Sample};
use super::report::{self, Record, Results};
use super::scenario::{self, Step};
use super::{probe, BenchConfig};
use crate::player::engine::Engine;

const STABLE_AFTER: f64 = 2.0;
const SEEK_TIMEOUT: Duration = Duration::from_secs(3);
const SETTLE: Duration = Duration::from_millis(700);
const AFTER_RESTART: Duration = Duration::from_millis(300);
const AUDIO_TICK: Duration = Duration::from_millis(5);
const LOOP_TICK: Duration = Duration::from_millis(10);
const RAPID_PERIOD: Duration = Duration::from_millis(100);
const RAPID_COUNT: usize = 20;
const RAPID_DELTA: f64 = 5.0;
/// Playback goes on while the seeks run, so the end may lie this far past the sum of the jumps.
const RAPID_PLAYED_MAX: f64 = 3.0;

struct Measured {
  latency_ms: f64,
  position: Option<f64>,
  audio: AudioOutcome,
}

struct Context {
  engine: Rc<Engine>,
  frame: f64,
  has_audio: bool,
}

impl Context {
  fn mpv(&self) -> &Rc<Mpv> {
    self.engine.handle()
  }

  fn number(&self, name: &str) -> Option<f64> {
    self.mpv().get_property::<f64>(name).ok()
  }
}

/// Returns whether every median stayed within the limit and the other checks held.
pub async fn run(engine: Rc<Engine>, config: &BenchConfig) -> bool {
  let Some(context) = start(engine, config).await else {
    return false;
  };
  let duration = context.number("duration").unwrap_or(0.0);
  let keyframes = read_keyframes(&config.file);
  let sparse = scenario::is_sparse(&keyframes);
  let steps = if sparse {
    scenario::sparse_steps(&keyframes, duration, &scenario::SIZES, scenario::REPS)
  } else {
    scenario::steps(duration, &scenario::SIZES, scenario::REPS)
  };
  let results = latency_pass(&context, &steps, &keyframes).await;
  let exact = exactness_pass(&context, &steps, &keyframes).await;
  let rapid = rapid_fire(&context).await;
  set_pause(&context, true).await;
  let limit_ms = config
    .limit_ms
    .unwrap_or_else(|| scenario::default_limit_ms(context.number("height").unwrap_or(0.0)));
  let judged = Judged {
    limit_ms,
    sparse,
    interval: scenario::keyframe_interval(&keyframes),
  };
  finish(&context, &results, &judged, exact, rapid)
}

async fn start(engine: Rc<Engine>, config: &BenchConfig) -> Option<Context> {
  let target = config.file.to_str()?;
  if let Err(error) = engine.load(target) {
    eprintln!("bench: cannot load {target}: {error}");
    return None;
  }
  let mut context = Context {
    engine,
    frame: 1.0 / 30.0,
    has_audio: false,
  };
  if !wait_until_stable(&context).await {
    eprintln!("bench: playback did not reach {STABLE_AFTER} s");
    return None;
  }
  if let Some(fps) = context.number("container-fps").filter(|fps| *fps > 0.0) {
    context.frame = 1.0 / fps;
  }
  context.has_audio = !text_of(&context, "audio-codec-name").is_empty();
  print_setup(&context, config);
  Some(context)
}

async fn wait_until_stable(context: &Context) -> bool {
  for _ in 0..300 {
    if context
      .number("time-pos")
      .is_some_and(|pos| pos >= STABLE_AFTER)
    {
      return true;
    }
    glib::timeout_future(Duration::from_millis(50)).await;
  }
  false
}

fn text_of(context: &Context, name: &str) -> String {
  context
    .mpv()
    .get_property::<String>(name)
    .unwrap_or_default()
}

fn print_setup(context: &Context, config: &BenchConfig) {
  let text = |name: &str| text_of(context, name);
  println!("file: {}", config.file.display());
  println!(
    "video: {} {}x{} {:.3} fps, duration {:.1} s",
    text("video-codec"),
    context.number("width").unwrap_or(0.0),
    context.number("height").unwrap_or(0.0),
    1.0 / context.frame,
    context.number("duration").unwrap_or(0.0)
  );
  println!(
    "hwdec-current: {:?}, hwdec option: {:?}",
    text("hwdec-current"),
    text("hwdec")
  );
  println!(
    "audio codec: {:?}, af: {:?}",
    text("audio-codec-name"),
    text("af")
  );
}

fn spawn_audio_sampler(mpv: Rc<Mpv>, t0: Instant) -> (Rc<RefCell<Vec<Sample>>>, glib::SourceId) {
  let samples = Rc::new(RefCell::new(Vec::new()));
  let sink = samples.clone();
  let source = glib::timeout_add_local(AUDIO_TICK, move || {
    if let Ok(pts) = mpv.get_property::<f64>("audio-pts") {
      let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
      sink.borrow_mut().push(Sample { elapsed_ms, pts });
    }
    glib::ControlFlow::Continue
  });
  (samples, source)
}

/// Measures one seek: `issue` sends it, `target` is where audio and picture are expected.
async fn timed_seek(
  context: &Context,
  target: f64,
  issue: impl FnOnce(&Engine),
) -> Option<Measured> {
  let receiver = probe::arm();
  let t0 = Instant::now();
  let (samples, source) = spawn_audio_sampler(context.mpv().clone(), t0);
  issue(&context.engine);
  let rendered = glib::future_with_timeout(SEEK_TIMEOUT, receiver.recv()).await;
  glib::timeout_future(AFTER_RESTART).await;
  source.remove();
  probe::disarm();
  let rendered = rendered.ok()?.ok()?;
  let audio = audio::analyze(&samples.borrow(), target);
  Some(Measured {
    latency_ms: rendered.at.duration_since(t0).as_secs_f64() * 1000.0,
    position: rendered.position,
    audio,
  })
}

async fn jump_to(context: &Context, seconds: f64) -> Option<Measured> {
  timed_seek(context, seconds, |engine| engine.seek_absolute(seconds)).await
}

async fn latency_pass(context: &Context, steps: &[Step], keyframes: &[f64]) -> Results {
  let mut results = Results::default();
  for step in steps {
    jump_to(context, step.start).await;
    glib::timeout_future(SETTLE).await;
    let base = context.number("time-pos").unwrap_or(step.start);
    let target = base + step.delta;
    let measured = timed_seek(context, target, |engine| engine.seek_relative(step.delta)).await;
    match measured {
      Some(measured) => {
        print_sample(step, (base, target), &measured, keyframes);
        let depth = scenario::since_keyframe(keyframes, target);
        results.records.push(record(step, target, &measured, depth));
      }
      None => results.timeouts += 1,
    }
  }
  results
}

/// One line per seek: where it started and ended, how far each lies behind its keyframe, and how long it took.
fn print_sample(step: &Step, (base, target): (f64, f64), measured: &Measured, keyframes: &[f64]) {
  let behind = |time: f64| scenario::since_keyframe(keyframes, time).unwrap_or(f64::NAN);
  println!(
    "sample {:+4.0} s: from {base:7.3} (+{:5.2} after keyframe) to {target:7.3} (+{:5.2} after keyframe): {:6.1} ms",
    step.delta,
    behind(base),
    behind(target),
    measured.latency_ms
  );
}

fn record(step: &Step, target: f64, measured: &Measured, depth: Option<f64>) -> Record {
  Record {
    delta: step.delta,
    latency_ms: measured.latency_ms,
    drift: measured.position.map(|position| position - target),
    depth,
    audio: measured.audio,
  }
}

struct Exactness {
  checked: usize,
  /// Keyframes found in the file; without them the keyframe-adjacent targets are missing and the check is void.
  keyframes: usize,
  violations: Vec<(f64, f64)>,
  timeouts: usize,
}

/// Absolute seeks to targets that fall between frames, while paused so the clock does not move on; the shown frame
/// must be within one frame duration.
async fn exactness_pass(context: &Context, steps: &[Step], keyframes: &[f64]) -> Exactness {
  set_pause(context, true).await;
  let exact = check_exactness(context, steps, keyframes).await;
  set_pause(context, false).await;
  exact
}

async fn set_pause(context: &Context, pause: bool) {
  let _ = context.mpv().set_property("pause", pause);
  glib::timeout_future(AFTER_RESTART).await;
}

impl Exactness {
  /// Something was checked, keyframes were known, and nothing was wrong or timed out.
  fn is_sound(&self) -> bool {
    self.checked > 0 && self.keyframes > 0 && self.violations.is_empty() && self.timeouts == 0
  }
}

/// Keyframe pts of the first video stream, via ffprobe; empty when ffprobe is missing or fails.
fn read_keyframes(file: &std::path::Path) -> Vec<f64> {
  let output = std::process::Command::new("ffprobe")
    .args(["-v", "error", "-select_streams", "v:0"])
    .args(["-show_entries", "packet=pts_time,flags", "-of", "csv=p=0"])
    .arg(file)
    .output();
  match output {
    Ok(output) if output.status.success() => {
      scenario::parse_keyframes(&String::from_utf8_lossy(&output.stdout))
    }
    _ => Vec::new(),
  }
}

/// Targets between frames spread over the file, then the ones around keyframes.
fn exactness_targets(context: &Context, steps: &[Step], keyframes: &[f64]) -> Vec<f64> {
  let duration = context.number("duration").unwrap_or(0.0);
  let spread = steps
    .iter()
    .enumerate()
    .map(|(index, step)| step.target() + 0.0113 * index as f64);
  spread
    .chain(scenario::keyframe_targets(
      keyframes,
      context.frame,
      duration,
    ))
    .collect()
}

async fn check_exactness(context: &Context, steps: &[Step], keyframes: &[f64]) -> Exactness {
  let mut exact = Exactness {
    checked: 0,
    keyframes: keyframes.len(),
    violations: Vec::new(),
    timeouts: 0,
  };
  for target in exactness_targets(context, steps, keyframes) {
    let Some(measured) = jump_to(context, target).await else {
      exact.timeouts += 1;
      continue;
    };
    exact.checked += 1;
    let error = measured.position.map(|position| position - target);
    if error.is_none_or(|error| !within_a_frame(error, context.frame)) {
      exact.violations.push((target, error.unwrap_or(f64::NAN)));
    }
  }
  exact
}

/// AC-1.3 made directional: mpv's exact seek shows the first frame at or after the target, so `error` (time-pos
/// minus target) lies between 0 and just under one frame. Up to 10 ms below the target is timestamp rounding. One
/// frame late, a keyframe landed on late, or a frame clearly before the target is a violation.
fn within_a_frame(error: f64, frame: f64) -> bool {
  (-ROUNDING..=frame - 0.001).contains(&error)
}

/// How far before the target the shown frame's timestamp may lie (millisecond-rounded container timestamps).
const ROUNDING: f64 = 0.010;

struct Rapid {
  max_gap_ms: f64,
  final_position: Option<f64>,
  expected: f64,
}

fn start_loop_ticker() -> (Rc<Cell<f64>>, glib::SourceId) {
  let max_gap = Rc::new(Cell::new(0.0_f64));
  let gap = max_gap.clone();
  let last = Cell::new(Instant::now());
  let source = glib::timeout_add_local(LOOP_TICK, move || {
    let now = Instant::now();
    let tick_ms = now.duration_since(last.replace(now)).as_secs_f64() * 1000.0;
    gap.set(gap.get().max(tick_ms - LOOP_TICK.as_secs_f64() * 1000.0));
    glib::ControlFlow::Continue
  });
  (max_gap, source)
}

/// 10 relative seeks per second for 2 s while a 10 ms main-loop ticker records the largest delay.
async fn rapid_fire(context: &Context) -> Rapid {
  let duration = context.number("duration").unwrap_or(0.0);
  let total = RAPID_DELTA * RAPID_COUNT as f64;
  let (start, delta) = if duration > total + 20.0 {
    (duration * 0.1, RAPID_DELTA)
  } else {
    (duration - 5.0, -RAPID_DELTA)
  };
  jump_to(context, start).await;
  glib::timeout_future(SETTLE).await;
  let (max_gap, source) = start_loop_ticker();
  for _ in 0..RAPID_COUNT {
    context.engine.seek_relative(delta);
    glib::timeout_future(RAPID_PERIOD).await;
  }
  wait_until_not_seeking(context).await;
  let final_position = context.number("time-pos");
  source.remove();
  let expected = (start + delta * RAPID_COUNT as f64).clamp(0.0, duration);
  Rapid {
    max_gap_ms: max_gap.get(),
    final_position,
    expected,
  }
}

async fn wait_until_not_seeking(context: &Context) {
  glib::timeout_future(Duration::from_millis(100)).await;
  for _ in 0..200 {
    let seeking = context
      .mpv()
      .get_property::<bool>("seeking")
      .unwrap_or(false);
    if !seeking {
      return;
    }
    glib::timeout_future(Duration::from_millis(10)).await;
  }
}

/// How the latency verdict is reached.
struct Judged {
  limit_ms: f64,
  /// Keyframes 9 s or more apart (one every 10 s): judged on the pooled median of all seeks, not per row.
  sparse: bool,
  interval: Option<f64>,
}

fn print_latency(results: &Results, judged: &Judged) {
  let rows = report::group_rows(&results.records, &scenario::SIZES);
  report::print_table(&rows, judged.limit_ms, !judged.sparse);
  if let (true, Some(interval)) = (judged.sparse, judged.interval) {
    let pooled = report::pooled_median(&results.records).unwrap_or(f64::NAN);
    println!(
      "sparse keyframes (every {interval:.1} s): verdict on the pooled median of all {} seeks: {pooled:.1} ms (limit {})",
      results.records.len(),
      judged.limit_ms
    );
    report::print_depth_bands(&results.records, interval);
  }
}

fn finish(
  context: &Context,
  results: &Results,
  judged: &Judged,
  exact: Exactness,
  rapid: Rapid,
) -> bool {
  let limit_ms = judged.limit_ms;
  print_latency(results, judged);
  report::print_audio(&results.records, limit_ms);
  let drifts: Vec<f64> = results
    .records
    .iter()
    .filter_map(|r| r.drift.map(f64::abs))
    .collect();
  let max_drift = drifts.iter().copied().fold(0.0, f64::max);
  println!(
    "relative seeks: {} timeouts, max |time-pos - (position before + delta)| {:.3} s",
    results.timeouts, max_drift
  );
  print_exactness(&exact);
  print_rapid(&rapid);
  let latency_ok = report::latency_sound(
    &results.records,
    results.timeouts,
    &scenario::SIZES,
    limit_ms,
    (context.has_audio, judged.interval.filter(|_| judged.sparse)),
  );
  let rapid_ok = rapid
    .final_position
    .is_some_and(|p| (-0.5..=RAPID_PLAYED_MAX).contains(&(p - rapid.expected)));
  latency_ok && exact.is_sound() && rapid_ok
}

fn print_exactness(exact: &Exactness) {
  println!(
    "exactness (absolute seeks between frames and around keyframes): {} checked, {} keyframes in the file, {} violations, {} timeouts",
    exact.checked,
    exact.keyframes,
    exact.violations.len(),
    exact.timeouts
  );
  for (target, error) in &exact.violations {
    println!("  violation: target {target:.3} s, shown frame off by {error:+.3} s");
  }
}

fn print_rapid(rapid: &Rapid) {
  println!(
    "rapid fire ({RAPID_COUNT} seeks of {RAPID_DELTA} s at 10/s): main-loop max gap {:.1} ms over the 10 ms tick, final position {:?} (expected {:.1})",
    rapid.max_gap_ms, rapid.final_position, rapid.expected
  );
}

#[cfg(test)]
mod tests {
  use super::*;

  fn exactness(checked: usize, keyframes: usize, violations: usize, timeouts: usize) -> Exactness {
    Exactness {
      checked,
      keyframes,
      violations: vec![(1.0, 0.1); violations],
      timeouts,
    }
  }

  #[test]
  fn exactness_needs_checks_and_keyframes_and_no_violations() {
    assert!(exactness(40, 45, 0, 0).is_sound());
    assert!(
      !exactness(0, 45, 0, 30).is_sound(),
      "a locked screen times out everything"
    );
    assert!(!exactness(40, 0, 0, 0).is_sound());
    assert!(!exactness(40, 45, 1, 0).is_sound());
    assert!(!exactness(40, 45, 0, 1).is_sound());
  }

  #[test]
  fn the_first_frame_at_or_after_the_target_is_exact() {
    let frame = 1.0 / 30.0;
    assert!(within_a_frame(0.0, frame));
    assert!(within_a_frame(-0.005, frame), "timestamp rounding");
    assert!(
      within_a_frame(0.027, frame),
      "next frame, less than one frame late"
    );
    assert!(!within_a_frame(-0.033, frame), "a frame before the target");
    assert!(!within_a_frame(-0.05, frame), "two frames early");
    assert!(!within_a_frame(0.033, frame), "one frame late");
    assert!(!within_a_frame(0.058, frame), "two frames late");
  }
}
