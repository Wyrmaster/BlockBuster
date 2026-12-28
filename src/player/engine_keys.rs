//! What the keyboard does to the player. Every command is queued without waiting for mpv, so the GTK thread never
//! blocks; seeks go through the coalescer. Reads of the current state are cheap property gets.

use libmpv2::Mpv;

use super::engine::Engine;
use super::engine_props::VOLUME_MAX;
use super::error::Result;
use super::levels;
use super::outcome::Outcome;
use crate::keymap::{Action, DelayChange, Direction, SeekSteps};

/// Pitch correction is mpv's default; set explicitly because AC-2.3 depends on it. The volume ceiling matches the UI.
pub fn configure(mpv: &Mpv) -> Result<()> {
  mpv.set_property("audio-pitch-correction", true)?;
  mpv.set_property("volume-max", VOLUME_MAX)?;
  Ok(())
}

impl Engine {
  /// Runs a playback action and reports what happened for the on-screen message.
  /// `None` for window actions (fullscreen), which the UI handles, and when mpv refused the command.
  pub fn perform(&self, action: Action, steps: &SeekSteps) -> Option<Outcome> {
    match action {
      Action::Seek(direction, step) => Some(self.key_seek(direction, steps.seconds(step))),
      Action::TogglePause => self.toggle_pause().ok().map(Outcome::Paused),
      Action::ToggleMute => self.toggle_mute().ok().map(Outcome::Muted),
      Action::Volume(direction) => self.key_volume(direction),
      Action::Speed(change) => self.key_speed(levels::changed_speed(self.speed.get(), change)),
      Action::Frame(direction) => self.key_frame(direction),
      other => self.perform_other(other),
    }
  }

  /// Delays and track keys; the rest belongs to the window and the playlist.
  fn perform_other(&self, action: Action) -> Option<Outcome> {
    match action {
      Action::SubtitleDelay(change) => self.key_sub_delay(change),
      Action::AudioDelay(change) => self.key_audio_delay(change),
      Action::ToggleSubtitles => self.toggle_subtitles().map(Outcome::Text),
      Action::CycleSubtitle => self.cycle_subtitle().map(Outcome::Text),
      Action::CycleAudio => self.cycle_audio().map(Outcome::Text),
      _ => None,
    }
  }

  fn key_sub_delay(&self, change: DelayChange) -> Option<Outcome> {
    let target = levels::changed_delay(self.sub_delay_ms.get(), change);
    self
      .queue("set", &["sub-delay", &seconds_text(target)])
      .ok()?;
    self.sub_delay_ms.set(target);
    Some(Outcome::SubtitleDelay(target))
  }

  fn key_audio_delay(&self, change: DelayChange) -> Option<Outcome> {
    let target = levels::changed_delay(self.audio_delay_ms.get(), change);
    self
      .queue("set", &["audio-delay", &seconds_text(target)])
      .ok()?;
    self.audio_delay_ms.set(target);
    Some(Outcome::AudioDelay(target))
  }

  fn key_seek(&self, direction: Direction, seconds: f64) -> Outcome {
    let delta = direction.sign() * seconds;
    self.seek_relative(delta);
    Outcome::Seek(delta)
  }

  fn key_volume(&self, direction: Direction) -> Option<Outcome> {
    let target = levels::changed_volume(self.volume_percent(), direction.sign());
    self
      .set_volume_percent(target)
      .ok()
      .map(|()| Outcome::Volume(target))
  }

  fn key_speed(&self, target: f64) -> Option<Outcome> {
    self.queue("set", &["speed", &target.to_string()]).ok()?;
    self.speed.set(target);
    Some(Outcome::Speed(target))
  }

  /// Frame stepping pauses by itself.
  fn key_frame(&self, direction: Direction) -> Option<Outcome> {
    let (name, forward) = match direction {
      Direction::Forward => ("frame-step", true),
      Direction::Back => ("frame-back-step", false),
    };
    self.queue(name, &[]).ok()?;
    Some(Outcome::Frame { forward })
  }
}

/// Milliseconds as the seconds mpv's delay options take ("0.1", "-1.5").
fn seconds_text(milliseconds: i32) -> String {
  (f64::from(milliseconds) / 1000.0).to_string()
}

#[cfg(test)]
mod tests {
  use std::time::{Duration, Instant};

  use libmpv2::events::Event;

  use super::super::audio_settings;
  use super::super::engine_props::FIRE_AND_FORGET;
  use super::super::ffi;
  use super::super::hwdec::HwDecoding;
  use super::super::{options, test_support};
  use super::*;
  use crate::keymap::{SeekStep, SpeedChange};

  fn open_paused() -> Option<Mpv> {
    let clips = test_support::clips()?;
    let mpv = Mpv::with_initializer(|init| options::apply_headless(&init)).expect("mpv starts");
    configure(&mpv).expect("configure");
    let path = clips.short.path.to_str().expect("utf-8 path");
    mpv.command("loadfile", &[path]).expect("loadfile");
    wait_for(&mpv, |event| matches!(event, Event::PlaybackRestart));
    Some(mpv)
  }

  fn wait_for(mpv: &Mpv, done: impl Fn(&Event) -> bool) {
    let deadline = Instant::now() + test_support::WAIT;
    while Instant::now() < deadline {
      match mpv.wait_event(0.05) {
        Some(Ok(event)) if done(&event) => return,
        _ => {}
      }
    }
    panic!("timed out");
  }

  /// A command round trip: the reply event arrives after mpv ran it.
  fn run(mpv: &Mpv, name: &str, args: &[&str]) {
    ffi::command_async(mpv, FIRE_AND_FORGET, name, args).expect("queued");
    wait_for(mpv, |event| {
      matches!(event, Event::CommandReply(FIRE_AND_FORGET))
    });
  }

  #[test]
  fn pitch_is_corrected_and_volume_capped() {
    let Some(mpv) = open_paused() else {
      return;
    };
    assert!(mpv.get_property::<bool>("audio-pitch-correction").unwrap());
    assert_eq!(mpv.get_property::<f64>("volume-max").unwrap(), VOLUME_MAX);
    run(&mpv, "set", &["speed", "1.25"]);
    assert_eq!(mpv.get_property::<f64>("speed").unwrap(), 1.25);
    // Loudness normalization sits in `af` and leaves pitch correction alone.
    mpv
      .set_property("af", audio_settings::filter_chain(true))
      .expect("mpv accepts the filter");
    assert_eq!(mpv.get_property::<f64>("speed").unwrap(), 1.25);
    assert!(mpv.get_property::<bool>("audio-pitch-correction").unwrap());
    run(&mpv, "set", &["af", audio_settings::filter_chain(false)]);
    for _ in 0..30 {
      run(&mpv, "add", &["volume", "5"]);
    }
    assert_eq!(mpv.get_property::<f64>("volume").unwrap(), VOLUME_MAX);
    run(&mpv, "add", &["volume", "-5"]);
    assert_eq!(mpv.get_property::<f64>("volume").unwrap(), 125.0);
  }

  /// Polls until `read` returns true; commands are queued, so the effect shows up a moment later.
  fn eventually(what: &str, read: impl Fn() -> bool) {
    let deadline = Instant::now() + test_support::WAIT;
    while Instant::now() < deadline {
      if read() {
        return;
      }
      std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for {what}");
  }

  fn time_pos(mpv: &Mpv) -> f64 {
    mpv.get_property::<f64>("time-pos").unwrap()
  }

  #[test]
  fn frame_steps_move_one_frame_and_stay_paused() {
    let Some(mpv) = open_paused() else {
      return;
    };
    let start = time_pos(&mpv);
    ffi::command_async(&mpv, FIRE_AND_FORGET, "frame-step", &[]).expect("queued");
    eventually("the frame to advance", || time_pos(&mpv) > start);
    let forward = time_pos(&mpv);
    assert!(mpv.get_property::<bool>("pause").unwrap());
    ffi::command_async(&mpv, FIRE_AND_FORGET, "frame-back-step", &[]).expect("queued");
    eventually("the frame to go back", || time_pos(&mpv) < forward);
    assert!(mpv.get_property::<bool>("pause").unwrap());
  }

  fn property<T: libmpv2::GetData>(engine: &Engine, name: &str) -> T {
    engine.handle().get_property::<T>(name).unwrap()
  }

  /// Key actions against a real engine (no window, nothing loaded): the command each key sends, the message it
  /// reports and the state that follows from repeated presses.
  #[test]
  fn perform_maps_keys_to_mpv_commands() {
    let engine = Engine::with_hwdec(HwDecoding::Software).expect("engine starts");
    let steps = SeekSteps::default();
    let speed = Action::Speed;
    assert_eq!(
      engine.perform(speed(SpeedChange::Faster), &steps),
      Some(Outcome::Speed(1.25))
    );
    assert_eq!(
      engine.perform(speed(SpeedChange::Faster), &steps),
      Some(Outcome::Speed(1.5))
    );
    eventually("speed 1.5", || property::<f64>(&engine, "speed") == 1.5);
    assert_eq!(
      engine.perform(speed(SpeedChange::Reset), &steps),
      Some(Outcome::Speed(1.0))
    );
    for expected in [95.0, 90.0, 85.0] {
      let outcome = engine.perform(Action::Volume(Direction::Back), &steps);
      assert_eq!(outcome, Some(Outcome::Volume(expected)));
    }
    eventually("volume 85", || property::<f64>(&engine, "volume") == 85.0);
    assert_eq!(engine.set_volume_percent(98.0).ok(), Some(()));
    // A NaN from outside (MPRIS) is ignored and does not poison the cached volume.
    assert_eq!(engine.set_volume_percent(f64::NAN).ok(), Some(()));
    let louder = engine.perform(Action::Volume(Direction::Forward), &steps);
    assert_eq!(louder, Some(Outcome::Volume(103.0)));
    assert_eq!(
      engine.perform(Action::ToggleMute, &steps),
      Some(Outcome::Muted(true))
    );
    eventually("mute", || property::<bool>(&engine, "mute"));
    assert_eq!(
      engine.perform(Action::TogglePause, &steps),
      Some(Outcome::Paused(true))
    );
    eventually("pause", || engine.is_paused());
    assert_eq!(
      engine.perform(Action::Seek(Direction::Back, SeekStep::Small), &steps),
      Some(Outcome::Seek(-5.0))
    );
    assert_eq!(engine.perform(Action::ToggleFullscreen, &steps), None);
    assert_eq!(engine.perform(Action::Stop, &steps), None);
    let button = SeekSteps::new(1.0, 1.0, 1.0);
    assert_eq!(
      engine.perform(Action::Seek(Direction::Forward, SeekStep::Button), &button),
      Some(Outcome::Seek(10.0))
    );
  }

  /// mpv keeps the delays as 32-bit floats, so 0.3 reads back as 0.30000001192.
  const DELAY_TOLERANCE: f64 = 1e-6;

  #[test]
  fn delays_go_to_mpv_in_tenths_of_a_second() {
    let engine = Engine::with_hwdec(HwDecoding::Software).expect("engine starts");
    let steps = SeekSteps::default();
    let sub = Action::SubtitleDelay;
    assert_eq!(
      engine.perform(sub(DelayChange::Increase), &steps),
      Some(Outcome::SubtitleDelay(100))
    );
    engine.perform(sub(DelayChange::Increase), &steps);
    engine.perform(sub(DelayChange::Increase), &steps);
    eventually("sub-delay 0.3", || {
      (property::<f64>(&engine, "sub-delay") - 0.3).abs() < DELAY_TOLERANCE
    });
    assert_eq!(
      engine.perform(sub(DelayChange::Reset), &steps),
      Some(Outcome::SubtitleDelay(0))
    );
    eventually("sub-delay 0", || {
      property::<f64>(&engine, "sub-delay") == 0.0
    });
    assert_eq!(
      engine.perform(Action::AudioDelay(DelayChange::Decrease), &steps),
      Some(Outcome::AudioDelay(-100))
    );
    eventually("audio-delay -0.1", || {
      (property::<f64>(&engine, "audio-delay") + 0.1).abs() < DELAY_TOLERANCE
    });
  }
}
