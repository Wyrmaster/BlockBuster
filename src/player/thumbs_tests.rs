//! Headless tests of the thumbnail worker against real mpv and generated clips (see `thumbs_clips`).
//! Without ffmpeg they skip unless `BLOCKBUSTER_REQUIRE_FFMPEG=1`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use gtk::glib;

use async_channel::Receiver;
use libmpv2::events::Event;
use libmpv2::Mpv;

use super::options;
use super::test_support::{encoder_args, pick_encoder};
use super::thumbs::{ThumbResult, Thumbnails};
use super::thumbs_math::bucket_start;

const WAIT: Duration = Duration::from_secs(60);
const QUIET: Duration = Duration::from_millis(1500);
const SECONDS: u32 = 20;
/// Luma of second 0 in limited range, and the step per second.
const LUMA_BASE: f64 = 16.0;
const LUMA_STEP: f64 = 10.0;

struct Clips {
  hd: PathBuf,
  uhd: PathBuf,
  sd: PathBuf,
  /// 960x1080 with pixels twice as wide as high: shows as 16:9.
  anamorphic: PathBuf,
  /// 640x360 with a keyframe every 5 s.
  sparse: PathBuf,
}

/// Every second of a clip has its own grey: luma = 16 + 10 * second, one keyframe per second.
fn encode(
  dir: &Path,
  encoder: &str,
  name: &str,
  size: &str,
  sar: &str,
  gop: u32,
) -> Result<PathBuf, String> {
  let target = dir.join(format!("thumb-{name}-{encoder}-v5.mkv"));
  if target.exists() {
    return Ok(target);
  }
  let partial = dir.join(format!("partial-{}-thumb-{name}.mkv", std::process::id()));
  let source = format!(
    "color=c=black:size=64x48:rate=25:duration={SECONDS},\
     geq=lum='{LUMA_BASE}+{LUMA_STEP}*floor(T)':cb=128:cr=128,scale=s={size}:flags=neighbor,setsar={sar},format=yuv420p"
  );
  let output = Command::new("ffmpeg")
    .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", &source])
    .args(encoder_args(encoder, gop))
    .args(["-an", "-f", "matroska"])
    .arg(&partial)
    .output()
    .map_err(|error| format!("cannot run ffmpeg: {error}"))?;
  if !output.status.success() {
    return Err(String::from_utf8_lossy(&output.stderr).into_owned());
  }
  std::fs::rename(&partial, &target).map_err(|error| error.to_string())?;
  Ok(target)
}

fn clips() -> Option<&'static Clips> {
  static CLIPS: OnceLock<Option<Clips>> = OnceLock::new();
  CLIPS
    .get_or_init(|| {
      if Command::new("ffmpeg").arg("-version").output().is_err() {
        assert!(
          std::env::var("BLOCKBUSTER_REQUIRE_FFMPEG").as_deref() != Ok("1"),
          "ffmpeg is required"
        );
        eprintln!("note: ffmpeg is not installed, skipping the thumbnail tests");
        return None;
      }
      let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/testmedia");
      std::fs::create_dir_all(&dir).expect("testmedia dir");
      let encoder = pick_encoder().unwrap_or_else(|error| panic!("{error}"));
      let make = |name, size, sar| {
        encode(&dir, &encoder, name, size, sar, 25).unwrap_or_else(|error| panic!("{error}"))
      };
      Some(Clips {
        hd: make("hd", "1920x1080", "1"),
        uhd: make("uhd", "3840x2160", "1"),
        sd: make("sd", "640x480", "1"),
        anamorphic: make("anamorphic", "960x1080", "2"),
        sparse: encode(&dir, &encoder, "sparse", "640x360", "1", 125)
          .unwrap_or_else(|error| panic!("{error}")),
      })
    })
    .as_ref()
}

fn path_text(path: &Path) -> &str {
  path.to_str().expect("utf-8 path")
}

fn recv(receiver: &Receiver<ThumbResult>) -> ThumbResult {
  let deadline = Instant::now() + WAIT;
  loop {
    if let Ok(result) = receiver.try_recv() {
      return result;
    }
    assert!(Instant::now() < deadline, "no thumbnail within {WAIT:?}");
    std::thread::sleep(Duration::from_millis(1));
  }
}

/// Everything delivered until `QUIET` passes without a result.
fn recv_all(receiver: &Receiver<ThumbResult>) -> Vec<ThumbResult> {
  recv_until_quiet(receiver, QUIET)
}

fn recv_until_quiet(receiver: &Receiver<ThumbResult>, quiet: Duration) -> Vec<ThumbResult> {
  let mut results = Vec::new();
  let mut last = Instant::now();
  while last.elapsed() < quiet {
    if let Ok(result) = receiver.try_recv() {
      results.push(result);
      last = Instant::now();
    }
    std::thread::sleep(Duration::from_millis(1));
  }
  results
}

/// The second of the clip a preview shows, read from its grey (centre pixel).
fn second_of(result: &ThumbResult) -> f64 {
  let thumbnail = &result.thumbnail;
  let centre =
    (thumbnail.height as usize / 2 * thumbnail.width as usize + thumbnail.width as usize / 2) * 4;
  let grey = f64::from(thumbnail.rgba[centre]);
  ((grey * 219.0 / 255.0 + 16.0 - LUMA_BASE) / LUMA_STEP).round()
}

fn started(path: &Path) -> (Thumbnails, Receiver<ThumbResult>) {
  let (thumbnails, receiver) = Thumbnails::with_channel().expect("thumbnails");
  thumbnails.load(path_text(path));
  (thumbnails, receiver)
}

#[test]
fn preview_lies_in_the_requested_bucket() {
  let Some(clips) = clips() else { return };
  let (thumbnails, receiver) = started(&clips.hd);
  for seconds in [0.0, 4.9, 5.0, 12.9, 19.9] {
    thumbnails.request(seconds);
    let result = recv(&receiver);
    let start = bucket_start(result.bucket);
    let shown = second_of(&result);
    assert_eq!(result.bucket, (seconds / 5.0).floor() as u32);
    assert_eq!(
      shown,
      result.thumbnail.time.floor(),
      "the reported time is the frame's time"
    );
    assert!(
      shown >= start - 1.0 && shown < start + 5.0,
      "asked for {seconds} s, bucket starts at {start} s, the preview shows second {shown}"
    );
    assert_eq!((result.thumbnail.width, result.thumbnail.height), (160, 90));
  }
}

#[test]
fn anamorphic_video_gets_its_display_aspect() {
  let Some(clips) = clips() else { return };
  let (thumbnails, receiver) = started(&clips.anamorphic);
  thumbnails.request(3.0);
  let result = recv(&receiver);
  assert_eq!((result.thumbnail.width, result.thumbnail.height), (160, 90));
}

#[test]
fn keeps_the_aspect_ratio() {
  let Some(clips) = clips() else { return };
  let (thumbnails, receiver) = started(&clips.sd);
  thumbnails.request(3.0);
  let result = recv(&receiver);
  assert_eq!(
    (result.thumbnail.width, result.thumbnail.height),
    (160, 120)
  );
}

#[test]
fn cached_bucket_is_not_decoded_again() {
  let Some(clips) = clips() else { return };
  let (thumbnails, receiver) = started(&clips.hd);
  thumbnails.request(11.0);
  let first = recv(&receiver);
  let asked = Instant::now();
  thumbnails.request(14.9);
  let again = receiver
    .try_recv()
    .expect("a cache hit is delivered by the time request returns");
  assert!(
    asked.elapsed() < Duration::from_millis(50),
    "took {:?}",
    asked.elapsed()
  );
  assert!(
    Arc::ptr_eq(&first.thumbnail, &again.thumbnail),
    "a second decode would have made a new picture"
  );
  assert!(again.id > first.id);
}

#[test]
fn sparse_keyframes_report_the_real_frame_time() {
  let Some(clips) = clips() else { return };
  let (thumbnails, receiver) = started(&clips.sparse);
  for (seconds, keyframe) in [(7.0, 5.0), (12.0, 10.0), (3.0, 0.0)] {
    thumbnails.request(seconds);
    let time = recv(&receiver).thumbnail.time;
    assert!(
      (time - keyframe).abs() < 0.1,
      "asked {seconds} s, keyframe {keyframe} s, frame at {time} s"
    );
  }
}

#[test]
fn a_cache_hit_racing_a_worker_result_wins_when_it_is_newer() {
  let Some(clips) = clips() else { return };
  let (thumbnails, receiver) = started(&clips.hd);
  for round in 0..30 {
    thumbnails.load(path_text(&clips.hd));
    thumbnails.request(1.0);
    let warm = recv(&receiver);
    assert_eq!(warm.bucket, 0);
    thumbnails.request(6.0 + f64::from(round % 3) * 5.0);
    let newest = thumbnails.request(1.0);
    let results = recv_until_quiet(&receiver, Duration::from_millis(250));
    let ids: Vec<u64> = results.iter().map(|result| result.id).collect();
    assert!(
      ids.windows(2).all(|pair| pair[0] < pair[1]),
      "channel order is id order: {ids:?}"
    );
    let last = results.last().expect("the cache hit");
    assert_eq!((last.id, last.bucket), (newest, 0));
  }
}

#[test]
fn a_burst_of_requests_delivers_only_the_latest() {
  let Some(clips) = clips() else { return };
  let (thumbnails, receiver) = started(&clips.hd);
  for step in 0..40 {
    thumbnails.request(5.0 + f64::from(step % 3) * 5.0);
  }
  thumbnails.request(17.0);
  let results = recv_all(&receiver);
  assert_eq!(
    results.len(),
    1,
    "got buckets {:?}",
    results.iter().map(|r| r.bucket).collect::<Vec<_>>()
  );
  assert_eq!(results[0].bucket, 3);
}

#[test]
fn cancel_withdraws_the_pending_request() {
  let Some(clips) = clips() else { return };
  let (thumbnails, receiver) = started(&clips.uhd);
  thumbnails.request(15.0);
  thumbnails.cancel();
  assert!(recv_all(&receiver).is_empty());
  thumbnails.request(15.0);
  assert_eq!(recv(&receiver).bucket, 3);
}

#[test]
fn loading_another_file_forgets_the_old_previews() {
  let Some(clips) = clips() else { return };
  let (thumbnails, receiver) = started(&clips.hd);
  thumbnails.request(3.0);
  let wide = recv(&receiver);
  thumbnails.load(path_text(&clips.sd));
  thumbnails.request(3.0);
  let narrow = recv(&receiver);
  assert!(!Arc::ptr_eq(&wide.thumbnail, &narrow.thumbnail));
  assert_eq!(narrow.thumbnail.height, 120);
}

#[test]
fn unknown_file_delivers_nothing_and_recovers() {
  let Some(clips) = clips() else { return };
  let (thumbnails, receiver) = started(&clips.hd);
  thumbnails.load("/nonexistent/clip.mkv");
  thumbnails.request(3.0);
  assert!(recv_all(&receiver).is_empty());
  thumbnails.load(path_text(&clips.hd));
  thumbnails.request(3.0);
  assert_eq!(recv(&receiver).bucket, 0);
}

#[test]
fn requests_before_load_are_ignored() {
  let Some(_) = clips() else { return };
  let (thumbnails, receiver) = Thumbnails::with_channel().expect("thumbnails");
  thumbnails.request(3.0);
  assert!(recv_all(&receiver).is_empty());
}

#[test]
fn dropping_stops_the_worker_even_mid_fetch() {
  let Some(clips) = clips() else { return };
  for _ in 0..3 {
    let (thumbnails, receiver) = started(&clips.uhd);
    thumbnails.request(12.0);
    let started = Instant::now();
    drop(thumbnails);
    assert!(
      started.elapsed() < Duration::from_secs(5),
      "shutdown took {:?}",
      started.elapsed()
    );
    assert!(receiver.is_closed(), "the channel closes with the engine");
  }
}

#[test]
fn dropping_during_a_load_that_never_finishes_returns_quickly() {
  let Some(_) = clips() else { return };
  let fifo = fifo("slow");
  let (thumbnails, receiver) = Thumbnails::with_channel().expect("thumbnails");
  thumbnails.load(path_text(&fifo));
  thumbnails.request(1.0);
  std::thread::sleep(Duration::from_millis(300));
  let started = Instant::now();
  drop(thumbnails);
  assert!(
    started.elapsed() < Duration::from_secs(1),
    "drop took {:?}",
    started.elapsed()
  );
  assert!(recv_all(&receiver).is_empty());
  release(&fifo);
}

#[test]
fn a_new_load_replaces_one_that_is_still_opening() {
  let Some(clips) = clips() else { return };
  let fifo = fifo("slow2");
  let (thumbnails, receiver) = Thumbnails::with_channel().expect("thumbnails");
  thumbnails.load(path_text(&fifo));
  std::thread::sleep(Duration::from_millis(200));
  thumbnails.load(path_text(&clips.hd));
  thumbnails.request(1.0);
  let started = Instant::now();
  assert_eq!(recv(&receiver).bucket, 0);
  assert!(
    started.elapsed() < Duration::from_secs(3),
    "took {:?}",
    started.elapsed()
  );
  drop(thumbnails);
  release(&fifo);
}

/// A named pipe nobody writes to: opening it blocks.
fn fifo(name: &str) -> PathBuf {
  let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
    "target/testmedia/{name}-{}.fifo",
    std::process::id()
  ));
  assert!(Command::new("mkfifo")
    .arg(&path)
    .status()
    .expect("mkfifo")
    .success());
  path
}

/// Lets a blocked open finish so a detached worker can end, then removes the pipe.
fn release(path: &Path) {
  let writer = path.to_path_buf();
  std::thread::spawn(move || drop(std::fs::OpenOptions::new().write(true).open(writer)));
  std::thread::sleep(Duration::from_millis(300));
  let _ = std::fs::remove_file(path);
}

#[test]
fn the_callback_gets_the_newest_result_on_the_main_context() {
  let Some(clips) = clips() else { return };
  let context = glib::MainContext::new();
  let _guard = context.acquire().expect("main context");
  let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
  let sink = seen.clone();
  let thumbnails = Thumbnails::on_context(&context, move |result| {
    sink.borrow_mut().push(result.bucket)
  })
  .expect("thumbnails");
  thumbnails.load(path_text(&clips.hd));
  for bucket in 0..4 {
    thumbnails.request(f64::from(bucket) * 5.0);
  }
  let deadline = Instant::now() + Duration::from_secs(30);
  while seen.borrow().is_empty() && Instant::now() < deadline {
    context.iteration(false);
    std::thread::sleep(Duration::from_millis(2));
  }
  assert_eq!(*seen.borrow(), [3]);
  // The channel closes with the engine; run the context until the task has ended, so no other thread meets it.
  drop(thumbnails);
  let end = Instant::now() + Duration::from_millis(300);
  while Instant::now() < end {
    context.iteration(false);
    std::thread::sleep(Duration::from_millis(2));
  }
}

fn headless_player(path: &Path) -> Mpv {
  let mpv = Mpv::with_initializer(|init| options::apply_headless(&init)).expect("mpv");
  mpv
    .command("loadfile", &[path_text(path)])
    .expect("loadfile");
  wait_restart(&mpv);
  mpv
}

fn wait_restart(mpv: &Mpv) {
  let deadline = Instant::now() + WAIT;
  while Instant::now() < deadline {
    if matches!(mpv.wait_event(0.05), Some(Ok(Event::PlaybackRestart))) {
      return;
    }
  }
  panic!("no playback restart");
}

#[test]
fn previews_do_not_disturb_the_playback_handle() {
  let Some(clips) = clips() else { return };
  let player = headless_player(&clips.hd);
  player.command("seek", &["7", "absolute"]).expect("seek");
  wait_restart(&player);
  let before = player.get_property::<f64>("time-pos").expect("time-pos");
  let (thumbnails, receiver) = started(&clips.hd);
  for seconds in [1.0, 16.0, 9.0, 3.0] {
    thumbnails.request(seconds);
    recv(&receiver);
  }
  let after = player.get_property::<f64>("time-pos").expect("time-pos");
  assert_eq!(before, after);
  assert!(
    player.get_property::<bool>("pause").expect("pause"),
    "still paused"
  );
  assert_eq!(
    player.get_property::<String>("path").expect("path"),
    path_text(&clips.hd)
  );
}

/// Timings for `cargo test -- --ignored --nocapture thumbnail_timings`; files from `BLOCKBUSTER_THUMB_FILES`
/// (separated by `:`) in addition to the generated clips.
#[test]
#[ignore = "prints timings"]
fn thumbnail_timings() {
  let Some(clips) = clips() else { return };
  let mut files = vec![clips.hd.clone(), clips.uhd.clone()];
  if let Ok(extra) = std::env::var("BLOCKBUSTER_THUMB_FILES") {
    files.extend(extra.split(':').map(PathBuf::from));
  }
  for file in files {
    time_file(&file);
  }
}

fn time_file(file: &Path) {
  let opened = Instant::now();
  let (thumbnails, receiver) = started(file);
  thumbnails.request(0.0);
  recv(&receiver);
  let first = opened.elapsed();
  let mut times = Vec::new();
  for bucket in [7, 2, 5, 3, 6, 1, 4, 8] {
    let asked = Instant::now();
    thumbnails.request(f64::from(bucket) * 5.0 + 1.0);
    recv(&receiver);
    times.push(asked.elapsed());
  }
  let hit = Instant::now();
  thumbnails.request(36.0);
  recv(&receiver);
  eprintln!(
    "{}: open+first {:?}, fetches {:?}, cache hit {:?}",
    file.display(),
    first,
    times,
    hit.elapsed()
  );
}
