//! Engine-level seek tests against a real, headless mpv. They skip when ffmpeg is missing,
//! unless `BLOCKBUSTER_REQUIRE_FFMPEG=1` is set, in which case a missing ffmpeg fails them
//! (see `test_support`).

use super::test_support::{clips, Harness, FPS};

/// One frame plus slack for the float arithmetic.
const FRAME: f64 = 1.0 / FPS + 0.01;

fn assert_at(player: &Harness, expected: f64) {
  let position = player.time_pos();
  assert!(
    (position - expected).abs() <= FRAME,
    "at {position}, expected {expected}"
  );
}

#[test]
fn exact_seek_lands_on_the_target_not_the_keyframe() {
  let Some(clips) = clips() else { return };
  let mut player = Harness::open(&clips.sparse);
  for target in [55.0, 12.3] {
    let elapsed = player.time_to_restart(target);
    eprintln!("sparse clip, exact seek to {target} s took {elapsed:?}");
    assert_at(&player, target);
  }
}

#[test]
fn rapid_relative_seeks_collapse_to_two_commands() {
  let Some(clips) = clips() else { return };
  let mut player = Harness::open(&clips.short);
  assert_eq!(player.time_pos(), 0.0);
  for _ in 0..10 {
    player.seek_relative(1.0);
  }
  player.settle();
  assert_eq!(player.commands_sent(), 2);
  assert_at(&player, 10.0);
}

#[test]
fn key_repeat_never_queues_seeks() {
  let Some(clips) = clips() else { return };
  let mut player = Harness::open(&clips.short);
  for index in 0..30 {
    player.seek_relative(0.5);
    if index % 2 == 0 {
      player.pump_ready();
    }
  }
  player.settle();
  assert!(
    player.commands_sent() < 30,
    "sent {}",
    player.commands_sent()
  );
  assert_at(&player, 15.0);
}

#[test]
fn dragging_ends_at_the_last_target() {
  let Some(clips) = clips() else { return };
  let mut player = Harness::open(&clips.short);
  for index in 0..100 {
    player.seek_absolute(f64::from(index) * 0.19);
    if index % 3 == 0 {
      player.pump_ready();
    }
  }
  player.settle();
  assert!(
    player.commands_sent() < 100,
    "sent {}",
    player.commands_sent()
  );
  assert_at(&player, 18.81);
}

#[test]
fn absolute_then_relative_composes() {
  let Some(clips) = clips() else { return };
  let mut player = Harness::open(&clips.short);
  player.seek_absolute(5.0);
  player.seek_relative(2.0);
  player.settle();
  assert_at(&player, 7.0);
  player.seek_relative(-3.0);
  player.settle();
  assert_at(&player, 4.0);
}

#[test]
fn seeking_beyond_the_duration_clamps() {
  let Some(clips) = clips() else { return };
  let mut player = Harness::open(&clips.short);
  player.seek_absolute(1000.0);
  player.settle();
  let position = player.time_pos();
  assert!(
    position <= clips.short.seconds + 0.05 && position >= clips.short.seconds - 1.0,
    "at {position}"
  );
}

#[test]
fn seek_during_a_pending_seek_ends_at_the_last_target() {
  let Some(clips) = clips() else { return };
  let mut player = Harness::open(&clips.sparse);
  player.seek_absolute(3.0);
  player.seek_absolute(55.0);
  player.seek_absolute(12.3);
  player.settle();
  assert_eq!(player.commands_sent(), 2);
  assert_at(&player, 12.3);
}

#[test]
fn a_seek_requested_while_loading_is_applied_after_the_load() {
  let Some(clips) = clips() else { return };
  let mut player = Harness::load(&clips.short);
  player.seek_absolute(9.0);
  assert_eq!(player.commands_sent(), 0);
  player.settle();
  assert_at(&player, 9.0);
}

/// Latency proxy for CI; the real limits are checked by the T-7 benchmark, so nothing is asserted on the time.
#[test]
fn hd_seek_latency_proxy() {
  let Some(clips) = clips() else { return };
  for (name, clip) in [("sparse", &clips.sparse), ("reference", &clips.reference)] {
    let mut player = Harness::open(clip);
    for target in [5.0, 35.0, 2.0, 55.0, 29.5] {
      let elapsed = player.time_to_restart(target);
      eprintln!("{name} 1080p seek to {target:>5.1} s: {elapsed:?} until playback-restart");
      assert_at(&player, target);
    }
  }
}
