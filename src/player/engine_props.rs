//! Playback state the control bar and the keys read and write. Writes are queued without waiting for mpv, so the GTK
//! thread never blocks. Reads are cheap property gets; they return `None` or a default while nothing is loaded.

use super::engine::Engine;
use super::error::Result;
use super::ffi;

/// The volume mpv starts with: 100 % is unity gain, the level the file was mastered at.
pub const VOLUME_DEFAULT: f64 = 100.0;
/// The top of the volume range (mpv's own default `volume-max`). Above 100 % mpv amplifies in software, so quiet files
/// can be made louder; loud ones may clip there.
pub const VOLUME_MAX: f64 = 130.0;

/// `userdata` of fire-and-forget commands; the seek controller ignores replies it does not know.
pub(super) const FIRE_AND_FORGET: u64 = 500;

impl Engine {
  pub fn position(&self) -> Option<f64> {
    self.handle().get_property::<f64>("time-pos").ok()
  }

  pub fn duration(&self) -> Option<f64> {
    self.handle().get_property::<f64>("duration").ok()
  }

  pub fn is_paused(&self) -> bool {
    self.handle().get_property::<bool>("pause").unwrap_or(false)
  }

  /// Queues an mpv command and returns at once; mpv's answer is not awaited.
  pub(super) fn queue(&self, name: &str, args: &[&str]) -> Result<()> {
    ffi::command_async(self.handle(), FIRE_AND_FORGET, name, args)
  }

  /// Unloads the file; the window shows nothing until the next load.
  pub fn stop(&self) -> Result<()> {
    self.queue("stop", &[])
  }

  /// Flips pause inside mpv and returns whether it is paused afterwards.
  pub fn toggle_pause(&self) -> Result<bool> {
    let paused = !self.is_paused();
    self.queue("cycle", &["pause"])?;
    Ok(paused)
  }

  /// Flips mute inside mpv and returns whether it is muted afterwards.
  pub fn toggle_mute(&self) -> Result<bool> {
    let muted = !self.handle().get_property::<bool>("mute").unwrap_or(false);
    self.queue("cycle", &["mute"])?;
    Ok(muted)
  }

  /// The volume last asked for, which is what mpv ends up with, even while commands are still queued.
  pub fn volume_percent(&self) -> f64 {
    self.volume.get()
  }

  /// NaN is ignored: it would stay in the cached volume (`clamp` keeps it) and make every later step NaN.
  pub fn set_volume_percent(&self, percent: f64) -> Result<()> {
    if percent.is_nan() {
      return Ok(());
    }
    let percent = percent.clamp(0.0, VOLUME_MAX);
    self.queue("set", &["volume", &percent.to_string()])?;
    self.volume.set(percent);
    Ok(())
  }
}
