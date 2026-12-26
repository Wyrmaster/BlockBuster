//! Plain data and logic of the seek-bar thumbnails: bucket math, the bounded cache and the one-slot request mailbox.
//! Nothing here touches mpv, so all of it is covered by unit tests.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// Previews are shared by all times inside one bucket.
pub const BUCKET_SECONDS: f64 = 5.0;
/// Width of a preview in pixels; the scaler picks the (even) height from the aspect ratio of the video.
pub const THUMB_WIDTH: u32 = 160;
/// The cache never holds more than this many bytes of pixels (about 580 previews of 160x90).
pub const CACHE_MAX_BYTES: usize = 32 * 1024 * 1024;

/// The bucket a time belongs to. Negative and non-finite times fall into bucket 0.
pub fn bucket_of(seconds: f64) -> u32 {
  if !seconds.is_finite() || seconds <= 0.0 {
    return 0;
  }
  // Saturating cast: a bucket number beyond u32 is not a real video position anyway.
  (seconds / BUCKET_SECONDS).floor() as u32
}

/// The start of a bucket.
pub fn bucket_start(bucket: u32) -> f64 {
  f64::from(bucket) * BUCKET_SECONDS
}

/// The time a bucket's preview is taken at: the middle of the bucket. A keyframe seek lands on the keyframe at or
/// before this time, so seeking to the middle halves the worst-case distance to any time inside the bucket
/// (2.5 s instead of 5 s) for videos with frequent keyframes. With a keyframe interval above 5 s the previews
/// are only as exact as the keyframes allow; that error is accepted, and `Thumbnail::time` tells the real time.
pub fn bucket_center(bucket: u32) -> f64 {
  bucket_start(bucket) + BUCKET_SECONDS / 2.0
}

/// A preview as tightly packed RGBA pixels (no row padding).
#[derive(Debug, PartialEq)]
pub struct Thumbnail {
  pub width: u32,
  pub height: u32,
  /// The time of the frame that is actually shown (after the keyframe seek), in seconds; this is what a timestamp
  /// next to the preview should say.
  pub time: f64,
  pub rgba: Vec<u8>,
}

impl Thumbnail {
  pub fn byte_size(&self) -> usize {
    self.rgba.len()
  }
}

struct Entry {
  thumbnail: Arc<Thumbnail>,
  last_used: u64,
}

/// Previews by bucket, bounded by bytes; the least recently used ones go first.
/// The generation changes with every file, so a late result of the previous file is not stored.
pub struct ThumbCache {
  entries: HashMap<u32, Entry>,
  bytes: usize,
  clock: u64,
  max_bytes: usize,
  generation: u64,
}

impl ThumbCache {
  pub fn new(max_bytes: usize) -> Self {
    Self {
      entries: HashMap::new(),
      bytes: 0,
      clock: 0,
      max_bytes,
      generation: 0,
    }
  }

  pub fn generation(&self) -> u64 {
    self.generation
  }

  #[cfg(test)]
  pub fn len(&self) -> usize {
    self.entries.len()
  }

  #[cfg(test)]
  pub fn is_empty(&self) -> bool {
    self.entries.is_empty()
  }

  #[cfg(test)]
  pub fn bytes(&self) -> usize {
    self.bytes
  }

  /// Starts a new generation (a different file) and forgets everything.
  pub fn clear(&mut self) {
    self.entries.clear();
    self.bytes = 0;
    self.generation += 1;
  }

  pub fn get(&mut self, bucket: u32) -> Option<Arc<Thumbnail>> {
    self.clock += 1;
    let entry = self.entries.get_mut(&bucket)?;
    entry.last_used = self.clock;
    Some(entry.thumbnail.clone())
  }

  /// Stores a preview unless it belongs to an earlier generation or alone exceeds the limit.
  /// Returns whether it was stored.
  pub fn insert(&mut self, generation: u64, bucket: u32, thumbnail: Arc<Thumbnail>) -> bool {
    let size = thumbnail.byte_size();
    if generation != self.generation || size > self.max_bytes {
      return false;
    }
    self.clock += 1;
    let entry = Entry {
      thumbnail,
      last_used: self.clock,
    };
    if let Some(old) = self.entries.insert(bucket, entry) {
      self.bytes -= old.thumbnail.byte_size();
    }
    self.bytes += size;
    self.evict();
    true
  }

  fn evict(&mut self) {
    while self.bytes > self.max_bytes {
      let Some((&oldest, _)) = self.entries.iter().min_by_key(|(_, entry)| entry.last_used) else {
        return;
      };
      if let Some(removed) = self.entries.remove(&oldest) {
        self.bytes -= removed.thumbnail.byte_size();
      }
    }
  }
}

/// A preview the worker has to produce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fetch {
  pub bucket: u32,
  pub generation: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Job {
  Load(String),
  Fetch(Fetch),
  Stop,
}

#[derive(Default)]
struct Slots {
  load: Option<String>,
  fetch: Option<Fetch>,
  /// The fetch the worker is busy with.
  running: Option<Fetch>,
  stop: bool,
  /// Id of the newest request; results carry it so the receiver can tell stale ones.
  latest: u64,
  /// The bucket the newest request wants; `None` after a load.
  wanted: Option<u32>,
}

/// One slot per kind of work instead of a queue: a newer request replaces the waiting one (latest wins).
/// A load replaces and cancels waiting fetches, stop beats everything.
#[derive(Default)]
pub struct Mailbox {
  slots: Mutex<Slots>,
  wake: Condvar,
}

impl Mailbox {
  pub fn new() -> Self {
    Self::default()
  }

  fn lock(&self) -> MutexGuard<'_, Slots> {
    self.slots.lock().unwrap_or_else(PoisonError::into_inner)
  }

  pub fn post_load(&self, path: &str) {
    let mut slots = self.lock();
    slots.load = Some(path.to_string());
    slots.fetch = None;
    slots.wanted = None;
    slots.latest += 1;
    self.wake.notify_one();
  }

  /// Replaces the waiting fetch (if any) and returns the id of the request. When the worker is already busy with
  /// this very bucket nothing new is queued: its result will answer this request.
  pub fn post_fetch(&self, bucket: u32, generation: u64) -> u64 {
    let mut slots = self.lock();
    slots.latest += 1;
    slots.wanted = Some(bucket);
    let fetch = Fetch { bucket, generation };
    slots.fetch = (slots.running != Some(fetch)).then_some(fetch);
    self.wake.notify_one();
    slots.latest
  }

  /// A request answered from the cache: drops the waiting fetch and makes the running one stale. `deliver` gets the
  /// request id and runs while the mailbox is locked, so results reach the channel in the order of their ids.
  pub fn supersede_with(&self, bucket: u32, deliver: impl FnOnce(u64)) -> u64 {
    let mut slots = self.lock();
    slots.latest += 1;
    slots.wanted = Some(bucket);
    slots.fetch = None;
    deliver(slots.latest);
    slots.latest
  }

  /// Withdraws the pending request without answering it.
  pub fn supersede(&self, bucket: u32) -> u64 {
    self.supersede_with(bucket, |_| {})
  }

  /// The id of the newest request.
  pub fn latest(&self) -> u64 {
    self.lock().latest
  }

  pub fn stop(&self) {
    self.lock().stop = true;
    self.wake.notify_one();
  }

  /// Whether the worker should give up on the running fetch: a request for another bucket, a load or a stop is
  /// waiting.
  pub fn should_abandon(&self) -> bool {
    let slots = self.lock();
    slots.stop || slots.load.is_some() || slots.wanted != slots.running.map(|fetch| fetch.bucket)
  }

  /// Whether the worker has to stop what it waits for: a load or a stop is pending.
  pub fn should_interrupt(&self) -> bool {
    let slots = self.lock();
    slots.stop || slots.load.is_some()
  }

  /// Ends the running fetch. When its result is still wanted, `deliver` gets the id of the request it answers; it
  /// runs while the mailbox is locked (see `supersede_with`). Returns whether it ran.
  pub fn finish_with(&self, deliver: impl FnOnce(u64)) -> bool {
    let mut slots = self.lock();
    let Some(running) = slots.running.take() else {
      return false;
    };
    let wanted = slots.wanted == Some(running.bucket) && slots.load.is_none();
    if wanted {
      deliver(slots.latest);
    }
    wanted
  }

  /// Ends the running fetch without delivering anything.
  pub fn finish(&self) {
    self.finish_with(|_| {});
  }

  /// Blocks until there is work: stop first, then a load, then a fetch.
  pub fn next(&self) -> Job {
    let mut slots = self.lock();
    loop {
      if slots.stop {
        return Job::Stop;
      }
      if let Some(path) = slots.load.take() {
        return Job::Load(path);
      }
      if let Some(fetch) = slots.fetch.take() {
        slots.running = Some(fetch);
        return Job::Fetch(fetch);
      }
      slots = self
        .wake
        .wait(slots)
        .unwrap_or_else(PoisonError::into_inner);
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn thumb(bytes: usize) -> Arc<Thumbnail> {
    Arc::new(Thumbnail {
      width: 1,
      height: 1,
      time: 0.0,
      rgba: vec![0; bytes],
    })
  }

  #[test]
  fn buckets_are_five_seconds_wide() {
    assert_eq!(bucket_of(0.0), 0);
    assert_eq!(bucket_of(4.999), 0);
    assert_eq!(bucket_of(5.0), 1);
    assert_eq!(bucket_of(12.3), 2);
    assert_eq!(bucket_of(3600.0), 720);
  }

  #[test]
  fn odd_times_fall_into_bucket_zero() {
    assert_eq!(bucket_of(-3.0), 0);
    assert_eq!(bucket_of(f64::NAN), 0);
    assert_eq!(bucket_of(f64::NEG_INFINITY), 0);
    assert_eq!(bucket_of(f64::INFINITY), 0);
  }

  #[test]
  fn huge_times_saturate() {
    assert_eq!(bucket_of(1e300), u32::MAX);
  }

  #[test]
  fn bucket_start_is_inside_its_bucket() {
    for bucket in [0, 1, 7, 720] {
      assert_eq!(bucket_of(bucket_start(bucket)), bucket);
    }
    assert_eq!(bucket_start(3), 15.0);
  }

  #[test]
  fn cache_returns_what_was_stored() {
    let mut cache = ThumbCache::new(100);
    let stored = thumb(10);
    assert!(cache.insert(0, 4, stored.clone()));
    assert!(Arc::ptr_eq(&cache.get(4).expect("hit"), &stored));
    assert!(cache.get(5).is_none());
    assert_eq!(cache.bytes(), 10);
  }

  #[test]
  fn cache_evicts_the_least_recently_used() {
    let mut cache = ThumbCache::new(30);
    cache.insert(0, 1, thumb(10));
    cache.insert(0, 2, thumb(10));
    cache.insert(0, 3, thumb(10));
    assert!(cache.get(1).is_some(), "touch 1, so 2 is the oldest");
    cache.insert(0, 4, thumb(10));
    assert!(cache.get(2).is_none());
    assert!(cache.get(1).is_some());
    assert!(cache.get(3).is_some());
    assert!(cache.get(4).is_some());
    assert_eq!(cache.bytes(), 30);
  }

  #[test]
  fn cache_replacing_a_bucket_does_not_double_count() {
    let mut cache = ThumbCache::new(100);
    cache.insert(0, 1, thumb(40));
    cache.insert(0, 1, thumb(10));
    assert_eq!((cache.len(), cache.bytes()), (1, 10));
  }

  #[test]
  fn cache_refuses_an_oversized_entry() {
    let mut cache = ThumbCache::new(10);
    assert!(!cache.insert(0, 1, thumb(11)));
    assert!(cache.is_empty());
  }

  #[test]
  fn clear_starts_a_new_generation_and_rejects_late_results() {
    let mut cache = ThumbCache::new(100);
    cache.insert(0, 1, thumb(10));
    cache.clear();
    assert!(cache.is_empty());
    assert_eq!(cache.generation(), 1);
    assert!(!cache.insert(0, 1, thumb(10)), "result of the old file");
    assert!(cache.insert(1, 1, thumb(10)));
  }

  fn fetch(bucket: u32) -> Fetch {
    Fetch {
      bucket,
      generation: 0,
    }
  }

  #[test]
  fn newer_fetch_replaces_the_waiting_one() {
    let mailbox = Mailbox::new();
    let first = mailbox.post_fetch(1, 0);
    let second = mailbox.post_fetch(2, 0);
    assert_ne!(first, second);
    assert_eq!(mailbox.next(), Job::Fetch(fetch(2)));
    let mut delivered = None;
    assert!(mailbox.finish_with(|id| delivered = Some(id)));
    assert_eq!(delivered, Some(second));
  }

  #[test]
  fn running_fetch_is_abandoned_for_another_bucket_only() {
    let mailbox = Mailbox::new();
    mailbox.post_fetch(1, 0);
    mailbox.next();
    assert!(!mailbox.should_abandon());
    let same = mailbox.post_fetch(1, 0);
    assert!(!mailbox.should_abandon(), "same bucket: keep going");
    mailbox.post_fetch(2, 0);
    assert!(mailbox.should_abandon());
    assert!(!mailbox.finish_with(|_| panic!("bucket 1 is no longer wanted")));
    assert_ne!(same, 0);
    assert_eq!(mailbox.next(), Job::Fetch(fetch(2)));
  }

  #[test]
  fn same_bucket_request_while_running_answers_with_the_newest_id() {
    let mailbox = Mailbox::new();
    mailbox.post_fetch(3, 0);
    mailbox.next();
    let newest = mailbox.post_fetch(3, 0);
    let mut delivered = None;
    mailbox.finish_with(|id| delivered = Some(id));
    assert_eq!(delivered, Some(newest));
    mailbox.stop();
    assert_eq!(mailbox.next(), Job::Stop, "no second fetch was queued");
  }

  #[test]
  fn load_beats_fetch_and_cancels_it() {
    let mailbox = Mailbox::new();
    mailbox.post_fetch(1, 0);
    mailbox.post_load("a.mkv");
    assert_eq!(mailbox.next(), Job::Load("a.mkv".to_string()));
    mailbox.stop();
    assert_eq!(mailbox.next(), Job::Stop, "the fetch was cancelled");
  }

  #[test]
  fn result_of_a_running_fetch_is_dropped_after_a_load() {
    let mailbox = Mailbox::new();
    mailbox.post_fetch(1, 0);
    mailbox.next();
    mailbox.post_load("b.mkv");
    assert!(mailbox.should_abandon());
    assert!(!mailbox.finish_with(|_| panic!("old file")));
  }

  #[test]
  fn stop_beats_everything() {
    let mailbox = Mailbox::new();
    mailbox.post_load("a.mkv");
    mailbox.post_fetch(1, 0);
    mailbox.stop();
    assert_eq!(mailbox.next(), Job::Stop);
  }

  #[test]
  fn supersede_drops_the_waiting_fetch_and_stales_the_running_one() {
    let mailbox = Mailbox::new();
    mailbox.post_fetch(1, 0);
    mailbox.next();
    mailbox.post_fetch(2, 0);
    let mut delivered = None;
    let hit = mailbox.supersede_with(7, |id| delivered = Some(id));
    assert!(mailbox.should_abandon());
    assert!(!mailbox.finish_with(|_| panic!("stale")));
    assert_eq!(hit, 3);
    assert_eq!(delivered, Some(3));
    assert_eq!(mailbox.latest(), 3);
    mailbox.stop();
    assert_eq!(mailbox.next(), Job::Stop, "the waiting fetch is gone");
  }

  #[test]
  fn interrupt_means_load_or_stop() {
    let mailbox = Mailbox::new();
    assert!(!mailbox.should_interrupt());
    mailbox.post_fetch(1, 0);
    assert!(!mailbox.should_interrupt());
    mailbox.post_load("a");
    assert!(mailbox.should_interrupt());
    mailbox.next();
    mailbox.stop();
    assert!(mailbox.should_interrupt());
  }

  #[test]
  fn centre_of_a_bucket_is_inside_it() {
    assert_eq!(bucket_center(0), 2.5);
    assert_eq!(bucket_center(3), 17.5);
    assert_eq!(bucket_of(bucket_center(3)), 3);
  }

  #[test]
  fn next_waits_for_work_posted_from_another_thread() {
    let mailbox = Arc::new(Mailbox::new());
    let poster = mailbox.clone();
    let handle = std::thread::spawn(move || {
      std::thread::sleep(std::time::Duration::from_millis(50));
      poster.post_fetch(9, 0);
    });
    assert!(matches!(mailbox.next(), Job::Fetch(found) if found.bucket == 9));
    handle.join().expect("poster");
  }
}
