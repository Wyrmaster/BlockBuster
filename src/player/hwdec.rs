//! Hardware decoding: the user-facing setting, its mapping to mpv options, the safe fallback to software decoding
//! and the log line that names the decoder in use.

use gtk::glib;
use libmpv2::events::PropertyData;
use libmpv2::{Format, Mpv, MpvInitializer, Result};

use super::engine::Engine;

const LOG_DOMAIN: &str = "blockbuster";

pub const HWDEC_CURRENT: &str = "hwdec-current";
const HWDEC_CURRENT_ID: u64 = 3;
const HWDEC: &str = "hwdec";
const SOFTWARE: &str = "no";
/// `Auto` uses NVDEC only (with the copying variant for when its GL interop is missing): it passes the seek limits
/// of AC-1.1 to AC-1.3. VA-API on the AMD 780M does not (HD 150 to 210 ms, 4K 460 ms median, software 68 / 216 ms), and
/// mpv's own `auto-safe` picks `vulkan-copy` on AMD, which is slower still (acceptance run D-2), so mpv never chooses.
const AUTO_LIST: &str = "nvdec,nvdec-copy";
/// "Hardware" is an explicit request for the GPU: also VA-API, zero-copy first. Never `vulkan-copy`.
const HARDWARE_LIST: &str = "nvdec,nvdec-copy,vaapi,vaapi-copy";
/// Environment override for development and for testing a specific setting (`auto`, `hardware`, `software`).
const API_ENV_VAR: &str = "BLOCKBUSTER_HWDEC_API";
const ENV_VAR: &str = "BLOCKBUSTER_HWDEC";

/// The "decoding" preference (AC-6.3). Kept independent of the preferences window, which stores and loads it later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HwDecoding {
  /// NVDEC where it works, software otherwise (VA-API is too slow at seeking on AMD).
  #[default]
  Auto,
  /// Like `Auto`, plus VA-API (zero-copy, then copying); software if none works. Never `vulkan-copy`.
  Hardware,
  /// Never use hardware decoding.
  Software,
}

impl HwDecoding {
  /// The modes in the order the preferences list them.
  pub const ALL: [Self; 3] = [Self::Auto, Self::Hardware, Self::Software];

  /// The preferences label of the mode.
  pub const fn label(self) -> &'static str {
    match self {
      Self::Auto => "Automatic",
      Self::Hardware => "Hardware",
      Self::Software => "Software",
    }
  }

  /// The value of mpv's `hwdec` option.
  pub const fn mpv_value(self) -> &'static str {
    match self {
      Self::Auto => AUTO_LIST,
      Self::Hardware => HARDWARE_LIST,
      Self::Software => SOFTWARE,
    }
  }

  /// The name stored in `config.json`.
  pub const fn name(self) -> &'static str {
    match self {
      Self::Auto => "auto",
      Self::Hardware => "hardware",
      Self::Software => "software",
    }
  }

  pub fn parse(text: &str) -> Option<Self> {
    match text.trim().to_ascii_lowercase().as_str() {
      "auto" => Some(Self::Auto),
      "hardware" => Some(Self::Hardware),
      "software" => Some(Self::Software),
      _ => None,
    }
  }

  // Developer override only: the stored preference (`Config::effective_hwdec`) wins over this.
  /// `BLOCKBUSTER_HWDEC`, or the default when it is unset or not a known setting.
  pub fn from_env() -> Self {
    let Ok(text) = std::env::var(ENV_VAR) else {
      return Self::default();
    };
    Self::parse(&text).unwrap_or_else(|| {
      glib::g_warning!(
        LOG_DOMAIN,
        "{ENV_VAR}={text:?} is not auto, hardware or software; using auto"
      );
      Self::default()
    })
  }
}

/// Sets the decoding mode. A value mpv does not accept (an unknown hardware API, for example) must not stop the
/// player from starting, so it falls back to software decoding.
pub fn apply(init: &MpvInitializer, mode: HwDecoding) -> Result<()> {
  let api = std::env::var(API_ENV_VAR).ok();
  apply_value(init, &value_for(mode, api.as_deref()))
}

/// Developer-only `BLOCKBUSTER_HWDEC_API` (for example `vaapi` or `nvdec`) forces that raw mpv API over the mode.
fn value_for(mode: HwDecoding, api: Option<&str>) -> String {
  match api.map(str::trim) {
    Some(api) if !api.is_empty() => api.to_string(),
    _ => mode.mpv_value().to_string(),
  }
}

fn apply_value(init: &MpvInitializer, value: &str) -> Result<()> {
  if let Err(error) = init.set_option(HWDEC, value) {
    glib::g_warning!(
      LOG_DOMAIN,
      "hwdec={value} rejected ({error:?}); decoding in software"
    );
    init.set_option(HWDEC, SOFTWARE)?;
  }
  Ok(())
}

impl Engine {
  /// Switches the decoding mode of the running player; mpv applies it to the next file or seek restart.
  pub fn set_hwdec(&self, mode: HwDecoding) -> super::error::Result<()> {
    self.queue("set", &[HWDEC, mode.mpv_value()])
  }
}

pub fn observe(mpv: &Mpv) -> Result<()> {
  mpv.observe_property(HWDEC_CURRENT, Format::String, HWDEC_CURRENT_ID)?;
  Ok(())
}

/// Logs the decoder in use whenever mpv reports a new one (after a file loads, and again if mpv switches to software).
/// The value is `no` for software decoding, otherwise the API such as `nvdec` or `vaapi`.
pub fn on_property(name: &str, change: &PropertyData) {
  if name != HWDEC_CURRENT {
    return;
  }
  if let PropertyData::Str(value) = change {
    glib::g_message!(LOG_DOMAIN, "decoder: {}", describe(value));
  }
}

fn describe(value: &str) -> &str {
  match value {
    "" => "none yet",
    SOFTWARE => "software",
    other => other,
  }
}

#[cfg(test)]
mod tests {
  use std::time::Instant;

  use libmpv2::events::Event;

  use super::super::test_support;
  use super::*;

  /// Playback counts as working once this much of the clip has played.
  const PLAYED_SECONDS: f64 = 1.5;

  #[test]
  fn maps_each_setting_to_an_mpv_value() {
    assert_eq!(HwDecoding::Auto.mpv_value(), "nvdec,nvdec-copy");
    assert_eq!(
      HwDecoding::Hardware.mpv_value(),
      "nvdec,nvdec-copy,vaapi,vaapi-copy"
    );
    assert_eq!(HwDecoding::Software.mpv_value(), "no");
  }

  /// D-2: mpv's `auto` and `auto-safe` pick `vulkan-copy` on AMD, which is slower than software.
  #[test]
  fn no_mode_lets_mpv_choose_a_decoder_by_itself() {
    for mode in HwDecoding::ALL {
      let value = mode.mpv_value();
      assert!(!value.contains("vulkan"), "{value}");
      assert!(!value.starts_with("auto"), "{value}");
    }
  }

  #[test]
  fn real_mpv_accepts_every_mode_value() {
    for mode in HwDecoding::ALL {
      let result = Mpv::with_initializer(|init| {
        init.set_option("vo", "null")?;
        init.set_option("ao", "null")?;
        init.set_option(HWDEC, mode.mpv_value())
      });
      assert!(result.is_ok(), "{mode:?}: {:?}", result.err());
    }
  }

  #[test]
  fn a_raw_api_overrides_the_mode_only_when_given() {
    assert_eq!(value_for(HwDecoding::Auto, None), AUTO_LIST);
    assert_eq!(value_for(HwDecoding::Auto, Some("  ")), AUTO_LIST);
    assert_eq!(value_for(HwDecoding::Software, Some("vaapi")), "vaapi");
  }

  #[test]
  fn defaults_to_auto() {
    assert_eq!(HwDecoding::default(), HwDecoding::Auto);
  }

  #[test]
  fn all_modes_are_listed_once_with_distinct_labels() {
    let labels: Vec<_> = HwDecoding::ALL.iter().map(|mode| mode.label()).collect();
    for (index, label) in labels.iter().enumerate() {
      assert!(!label.is_empty());
      assert!(!labels[..index].contains(label));
    }
    for (index, mode) in HwDecoding::ALL.iter().enumerate() {
      assert!(!HwDecoding::ALL[..index].contains(mode));
    }
    assert_eq!(HwDecoding::ALL[0], HwDecoding::default());
  }

  #[test]
  fn names_round_trip() {
    for mode in [HwDecoding::Auto, HwDecoding::Hardware, HwDecoding::Software] {
      assert_eq!(HwDecoding::parse(mode.name()), Some(mode));
    }
  }

  #[test]
  fn parse_ignores_case_and_space_and_rejects_unknown() {
    assert_eq!(HwDecoding::parse(" Hardware "), Some(HwDecoding::Hardware));
    assert_eq!(HwDecoding::parse("gpu"), None);
    assert_eq!(HwDecoding::parse(""), None);
  }

  #[test]
  fn describes_decoders() {
    assert_eq!(describe("no"), "software");
    assert_eq!(describe("nvdec"), "nvdec");
    assert_eq!(describe(""), "none yet");
  }

  /// Plays the short clip headless with the given decoding setup until it ends; returns the playback position
  /// reached and the decoder mpv reports. `None` when ffmpeg is not available.
  fn play_with(setup: impl FnOnce(&MpvInitializer) -> Result<()>) -> Option<(f64, String)> {
    let clip = &test_support::clips()?.short;
    let mpv = Mpv::with_initializer(|init| {
      for (name, value) in [
        ("vo", "null"),
        ("ao", "null"),
        ("mute", "yes"),
        ("keep-open", "no"),
      ] {
        init.set_option(name, value)?;
      }
      setup(&init)
    })
    .expect("mpv starts despite the bad hwdec value");
    mpv
      .command("loadfile", &[clip.path.to_str().expect("utf-8 path")])
      .expect("loadfile");
    let mut decoder = String::new();
    let deadline = Instant::now() + test_support::WAIT;
    while Instant::now() < deadline {
      match mpv.wait_event(0.1) {
        Some(Ok(Event::PlaybackRestart)) => {
          decoder = mpv
            .get_property::<String>(HWDEC_CURRENT)
            .unwrap_or_default();
        }
        Some(Ok(Event::EndFile(reason))) => panic!("playback ended early (reason {reason})"),
        _ => {}
      }
      let position = mpv.get_property::<f64>("time-pos").unwrap_or(0.0);
      if position >= PLAYED_SECONDS {
        return Some((position, decoder));
      }
    }
    panic!("playback did not advance in time");
  }

  #[test]
  fn invalid_hardware_api_falls_back_to_software_and_still_plays() {
    let Some((_, decoder)) = play_with(|init| apply_value(init, "no-such-hwdec-api")) else {
      return;
    };
    assert_eq!(decoder, "no", "expected software decoding");
  }

  #[test]
  fn unusable_hardware_decoder_falls_back_to_software_and_still_plays() {
    // Headless (no GL), so no native hardware path exists: mpv has to end up decoding in software.
    let Some((_, decoder)) = play_with(|init| apply_value(init, "vulkan")) else {
      return;
    };
    assert_eq!(decoder, "no", "expected software decoding");
  }

  #[test]
  fn every_setting_plays_headless() {
    for mode in [HwDecoding::Auto, HwDecoding::Hardware, HwDecoding::Software] {
      let Some((_, decoder)) = play_with(|init| apply(init, mode)) else {
        return;
      };
      assert!(!decoder.is_empty(), "{mode:?} reported no decoder");
      if mode == HwDecoding::Software {
        assert_eq!(decoder, "no");
      }
    }
  }

  // Only the init-time fallback is tested here. A hardware failure in the middle of a file (AC-6.4) cannot be forced
  // headless without a GPU; it is left to the manual check in T-36.
}
