//! Seek-bar previews. A second, hidden mpv handle (no window, no sound, software decoding) lives on a worker
//! thread, so the playback handle is never touched and the GTK thread never waits for decoding. For a requested
//! time the worker seeks to the middle of the 5 s bucket (a keyframe seek, not exact: fast) and grabs the frame with
//! `screenshot-raw`, scaled to `THUMB_WIDTH` pixels by a video filter.
//!
//! Requests: `request` returns at once with the request id. A cached bucket is answered from the cache; otherwise
//! the request goes into a one-slot mailbox where a newer request replaces an older waiting one (latest wins,
//! nothing queues). A fetch that is overtaken by a request for another bucket is abandoned or, when already done,
//! only cached. So of a burst of requests only the last one is delivered.
//!
//! Results reach the channel under the mailbox lock, so in channel order their ids only grow. A receiver still
//! has to ignore results whose id is below the latest request id it got from `request` (they were overtaken after
//! delivery); `Thumbnails::new` does that and calls back only with the newest result.
//!
//! Callers must keep requests inside the video (clamp to the duration); a time past the end gives the last frame.

use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use async_channel::{Receiver, Sender};
use gtk::glib;
use libmpv2::events::Event;
use libmpv2::Mpv;

use super::error::{PlayerError, Result};
use super::ffi::{self, RawFrame};
use super::thumbs_math::{
  bucket_center, bucket_of, Fetch, Job, Mailbox, ThumbCache, Thumbnail, CACHE_MAX_BYTES,
  THUMB_WIDTH,
};

const LOG_DOMAIN: &str = "blockbuster";
/// How long the worker waits for mpv to open a file or finish a seek before it gives up on that request.
const MPV_TIMEOUT: Duration = Duration::from_secs(5);
/// How often the worker looks at the mailbox while it waits for mpv.
const POLL_SECONDS: f64 = 0.02;
/// How long `Drop` waits for the worker before it lets the thread finish on its own.
const SHUTDOWN_WAIT: Duration = Duration::from_millis(300);
/// The worker (and the decoder threads it starts) runs nicer than playback.
const WORKER_NICE: i32 = 10;
/// mpv's `MPV_END_FILE_REASON_ERROR`.
const END_FILE_ERROR: u32 = libmpv2_sys::mpv_end_file_reason_MPV_END_FILE_REASON_ERROR;

/// Everything that makes the second handle cheap: no output, no audio or subtitles, no hardware decoding (a
/// keyframe at 160 px is fast in software, and the GPU stays free for playback), two decoder threads, a small
/// demuxer cache.
const WORKER_OPTIONS: &[(&str, &str)] = &[
  ("vo", "null"),
  ("ao", "null"),
  ("aid", "no"),
  ("sid", "no"),
  ("mute", "yes"),
  ("pause", "yes"),
  ("hwdec", "no"),
  ("ytdl", "no"),
  ("hr-seek", "no"),
  ("keep-open", "yes"),
  ("cache", "no"),
  ("demuxer-max-bytes", "16MiB"),
  ("demuxer-max-back-bytes", "4MiB"),
  ("demuxer-readahead-secs", "1"),
  ("vd-lavc-threads", "2"),
  ("vd-lavc-fast", "yes"),
  ("vd-lavc-skiploopfilter", "all"),
  ("load-scripts", "no"),
  ("input-default-bindings", "no"),
  ("config", "no"),
];

/// A finished preview. `id` is the id `request` returned for the request it answers.
#[derive(Debug, Clone)]
pub struct ThumbResult {
  pub id: u64,
  pub bucket: u32,
  /// The picture and `Thumbnail::time`, the time of the frame it really shows.
  pub thumbnail: Arc<Thumbnail>,
}

pub struct Thumbnails {
  mailbox: Arc<Mailbox>,
  cache: Arc<Mutex<ThumbCache>>,
  results: Sender<ThumbResult>,
  worker: Option<JoinHandle<()>>,
}

impl Thumbnails {
  /// Starts the worker; `on_ready` runs on the GLib main context for the newest delivered preview, never for one
  /// that a later request has overtaken.
  ///
  /// Must be called on the GTK main thread (the thread that runs the default main context); it panics elsewhere.
  pub fn new(on_ready: impl Fn(ThumbResult) + 'static) -> Result<Self> {
    Self::on_context(&glib::MainContext::default(), on_ready)
  }

  /// `new` for another main context, which the calling thread must own.
  pub fn on_context(
    context: &glib::MainContext,
    on_ready: impl Fn(ThumbResult) + 'static,
  ) -> Result<Self> {
    let (thumbnails, receiver) = Self::with_channel()?;
    let mailbox = thumbnails.mailbox.clone();
    context.spawn_local(async move {
      while let Ok(mut result) = receiver.recv().await {
        while let Ok(newer) = receiver.try_recv() {
          if newer.id > result.id {
            result = newer;
          }
        }
        if result.id >= mailbox.latest() {
          on_ready(result);
        }
      }
    });
    Ok(thumbnails)
  }

  /// Like `new`, but hands out the receiving end instead of calling back (no main loop needed). Results come in
  /// the order of their ids; a receiver must drop those with an id below the latest `request` id.
  pub fn with_channel() -> Result<(Self, Receiver<ThumbResult>)> {
    let mailbox = Arc::new(Mailbox::new());
    let cache = Arc::new(Mutex::new(ThumbCache::new(CACHE_MAX_BYTES)));
    let (results, receiver) = async_channel::unbounded();
    let (started, init) = mpsc::sync_channel(1);
    let (worker_mailbox, worker_cache, worker_results) =
      (mailbox.clone(), cache.clone(), results.clone());
    let handle = std::thread::Builder::new()
      .name("thumbnails".to_string())
      .spawn(move || run_worker(worker_mailbox, worker_cache, worker_results, &started))
      .map_err(|error| PlayerError::Thread(error.to_string()))?;
    init
      .recv()
      .map_err(|_| PlayerError::Thread("the thumbnail thread ended at once".to_string()))??;
    let thumbnails = Self {
      mailbox,
      cache,
      results,
      worker: Some(handle),
    };
    Ok((thumbnails, receiver))
  }

  fn cache(&self) -> MutexGuard<'_, ThumbCache> {
    self.cache.lock().unwrap_or_else(PoisonError::into_inner)
  }

  /// Opens the file the previews come from; forgets the previews of the previous file and cancels pending requests.
  /// The cache is cleared and the load posted under the cache lock, so no request sees the old file's previews
  /// after this call started.
  pub fn load(&self, path: &str) {
    let mut cache = self.cache();
    cache.clear();
    self.mailbox.post_load(path);
  }

  /// Asks for the preview at `seconds` and returns the request id at once. The result arrives later (for a cached
  /// bucket straight away, through the same channel); a newer request replaces this one.
  pub fn request(&self, seconds: f64) -> u64 {
    let bucket = bucket_of(seconds);
    let mut cache = self.cache();
    match cache.get(bucket) {
      Some(thumbnail) => self.mailbox.supersede_with(bucket, |id| {
        let _ = self.results.try_send(ThumbResult {
          id,
          bucket,
          thumbnail,
        });
      }),
      None => self.mailbox.post_fetch(bucket, cache.generation()),
    }
  }

  /// Withdraws the pending request, for example when the pointer leaves the seek bar.
  pub fn cancel(&self) {
    self.mailbox.supersede(u32::MAX);
  }
}

impl Drop for Thumbnails {
  /// Asks the worker to stop and waits up to `SHUTDOWN_WAIT` for it, so the GTK thread never hangs on a file that
  /// is slow to open. A worker that is still busy then is left to finish on its own: it destroys its mpv handle as
  /// soon as it unblocks.
  fn drop(&mut self) {
    self.mailbox.stop();
    let Some(worker) = self.worker.take() else {
      return;
    };
    let deadline = Instant::now() + SHUTDOWN_WAIT;
    while !worker.is_finished() && Instant::now() < deadline {
      std::thread::sleep(Duration::from_millis(5));
    }
    if !worker.is_finished() {
      glib::g_warning!(
        LOG_DOMAIN,
        "the thumbnail thread is still busy; leaving it to finish alone"
      );
    } else if worker.join().is_err() {
      glib::g_warning!(LOG_DOMAIN, "the thumbnail thread panicked");
    }
  }
}

/// The body of the worker thread: lowers its priority, creates the second handle (so mpv's own threads inherit the
/// priority), reports whether that worked and then serves the mailbox until stopped.
fn run_worker(
  mailbox: Arc<Mailbox>,
  cache: Arc<Mutex<ThumbCache>>,
  results: Sender<ThumbResult>,
  started: &mpsc::SyncSender<Result<()>>,
) {
  if !ffi::set_thread_nice(WORKER_NICE) {
    glib::g_debug!(LOG_DOMAIN, "thumbnails: cannot lower the thread priority");
  }
  let mpv = match create_handle() {
    Ok(mpv) => mpv,
    Err(error) => {
      let _ = started.send(Err(error));
      return;
    }
  };
  let _ = started.send(Ok(()));
  Worker {
    mpv,
    mailbox,
    cache,
    results,
  }
  .run();
}

fn create_handle() -> Result<Mpv> {
  let mpv = Mpv::with_initializer(|init| {
    for (name, value) in WORKER_OPTIONS {
      init.set_option(name, *value)?;
    }
    let filter = format!("scale={THUMB_WIDTH}:trunc({THUMB_WIDTH}/dar/2)*2:flags=area,setsar=1");
    init.set_option("vf", filter.as_str())
  })?;
  Ok(mpv)
}

/// How waiting for mpv ended.
#[derive(Debug, PartialEq, Eq)]
enum Wait {
  Restarted,
  Abandoned,
  Failed,
}

struct Worker {
  mpv: Mpv,
  mailbox: Arc<Mailbox>,
  cache: Arc<Mutex<ThumbCache>>,
  results: Sender<ThumbResult>,
}

impl Worker {
  fn run(self) {
    let mut loaded = false;
    loop {
      match self.mailbox.next() {
        Job::Stop => break,
        Job::Load(path) => loaded = self.load(&path),
        Job::Fetch(fetch) if loaded => self.fetch(fetch),
        Job::Fetch(_) => self.mailbox.finish(),
      }
    }
  }

  /// Opens a file; gives up early when a newer load or a stop arrives while mpv is still opening it.
  fn load(&self, path: &str) -> bool {
    self.drain_events();
    if let Err(error) = self.mpv.command("loadfile", &[path]) {
      glib::g_warning!(LOG_DOMAIN, "thumbnails: cannot open {path}: {error:?}");
      return false;
    }
    match self.wait_restart(|| self.mailbox.should_interrupt()) {
      Wait::Restarted => true,
      Wait::Abandoned => false,
      Wait::Failed => {
        glib::g_warning!(LOG_DOMAIN, "thumbnails: {path} did not open");
        false
      }
    }
  }

  fn fetch(&self, fetch: Fetch) {
    if let Err(error) = self.grab(fetch) {
      glib::g_warning!(
        LOG_DOMAIN,
        "thumbnails: bucket {} failed: {error}",
        fetch.bucket
      );
    }
    // After a failure or an abandoned fetch there is nothing to deliver; this only ends the "running" state.
    self.mailbox.finish();
  }

  fn grab(&self, fetch: Fetch) -> Result<()> {
    self.drain_events();
    let center = bucket_center(fetch.bucket);
    self
      .mpv
      .command("seek", &[&center.to_string(), "absolute+keyframes"])?;
    match self.wait_restart(|| self.mailbox.should_abandon()) {
      Wait::Restarted => {}
      Wait::Abandoned => return Ok(()),
      Wait::Failed => return Err(PlayerError::Thread("the seek did not finish".to_string())),
    }
    let time = self.mpv.get_property::<f64>("time-pos").unwrap_or(center);
    let thumbnail = Arc::new(into_thumbnail(
      ffi::screenshot_raw(&self.mpv, "rgba")?,
      time,
    )?);
    self
      .cache
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .insert(fetch.generation, fetch.bucket, thumbnail.clone());
    self.mailbox.finish_with(|id| {
      let _ = self.results.try_send(ThumbResult {
        id,
        bucket: fetch.bucket,
        thumbnail,
      });
    });
    Ok(())
  }

  fn drain_events(&self) {
    while self.mpv.wait_event(0.0).is_some() {}
  }

  /// Waits for the frame after a load or seek; `abandon` is polled to give up early.
  fn wait_restart(&self, abandon: impl Fn() -> bool) -> Wait {
    let deadline = Instant::now() + MPV_TIMEOUT;
    while Instant::now() < deadline {
      match self.mpv.wait_event(POLL_SECONDS) {
        Some(Ok(Event::PlaybackRestart)) => return Wait::Restarted,
        // Loading over a loaded file first ends the old one (reason stop); only an error ends the wait.
        Some(Ok(Event::EndFile(reason))) if reason == END_FILE_ERROR => return Wait::Failed,
        Some(_) => {}
        None if abandon() => return Wait::Abandoned,
        None => {}
      }
    }
    Wait::Failed
  }
}

fn bad_frame() -> PlayerError {
  PlayerError::Thread("unusable screenshot".to_string())
}

/// The byte sizes of one row and of the whole picture, when the frame is usable as RGBA.
fn frame_sizes(frame: &RawFrame) -> Result<(usize, usize)> {
  let row = frame.width.checked_mul(4).ok_or_else(bad_frame)?;
  let size = row.checked_mul(frame.height).ok_or_else(bad_frame)?;
  if frame.format != "rgba" || frame.height == 0 || frame.stride < row || frame.data.len() < size {
    return Err(bad_frame());
  }
  // The repacking reads whole strides, so the padded size has to fit as well.
  let padded = frame
    .stride
    .checked_mul(frame.height)
    .ok_or_else(bad_frame)?;
  if padded > frame.data.len() {
    return Err(bad_frame());
  }
  Ok((row, size))
}

/// Repacks a `screenshot-raw` frame into a `Thumbnail` without row padding.
fn into_thumbnail(frame: RawFrame, time: f64) -> Result<Thumbnail> {
  let (row, size) = frame_sizes(&frame)?;
  let (width, height) = (
    u32::try_from(frame.width).map_err(|_| bad_frame())?,
    u32::try_from(frame.height).map_err(|_| bad_frame())?,
  );
  let rgba = if frame.stride == row {
    let mut data = frame.data;
    data.truncate(size);
    data
  } else {
    frame
      .data
      .chunks(frame.stride)
      .take(frame.height)
      .flat_map(|line| &line[..row])
      .copied()
      .collect()
  };
  Ok(Thumbnail {
    width,
    height,
    time,
    rgba,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  fn frame(stride: usize) -> RawFrame {
    let mut data = Vec::new();
    for line in 0..2u8 {
      data.extend(std::iter::repeat_n(line + 1, 8));
      data.extend(std::iter::repeat_n(0xEE, stride - 8));
    }
    RawFrame {
      width: 2,
      height: 2,
      stride,
      format: "rgba".to_string(),
      data,
    }
  }

  #[test]
  fn tight_frames_are_kept() {
    let thumbnail = into_thumbnail(frame(8), 1.5).expect("thumbnail");
    assert_eq!(
      (thumbnail.width, thumbnail.height, thumbnail.time),
      (2, 2, 1.5)
    );
    assert_eq!(
      thumbnail.rgba,
      [1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2]
    );
  }

  #[test]
  fn row_padding_is_removed() {
    let thumbnail = into_thumbnail(frame(12), 0.0).expect("thumbnail");
    assert_eq!(thumbnail.rgba.len(), 16);
    assert!(!thumbnail.rgba.contains(&0xEE));
  }

  #[test]
  fn data_shorter_than_the_padded_rows_is_refused() {
    let mut short = frame(12);
    short.data.truncate(16);
    assert!(into_thumbnail(short, 0.0).is_err());
  }

  #[test]
  fn unusable_frames_are_refused() {
    let mut other = frame(8);
    other.format = "bgra".to_string();
    assert!(into_thumbnail(other, 0.0).is_err());
    let mut flat = frame(8);
    flat.height = 0;
    assert!(into_thumbnail(flat, 0.0).is_err());
    let mut huge = frame(8);
    huge.width = usize::MAX;
    assert!(into_thumbnail(huge, 0.0).is_err());
    let mut short = frame(8);
    short.data.truncate(10);
    assert!(into_thumbnail(short, 0.0).is_err());
  }
}
