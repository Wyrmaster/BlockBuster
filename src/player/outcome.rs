//! What a key action did, and the on-screen text for it.

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
  /// Seconds, negative for backwards.
  Seek(f64),
  Speed(f64),
  Volume(f64),
  Muted(bool),
  Paused(bool),
  Frame {
    forward: bool,
  },
  /// Milliseconds.
  SubtitleDelay(i32),
  AudioDelay(i32),
  /// A finished message, for the track keys (it names the track).
  Text(String),
}

impl Outcome {
  pub fn message(self) -> String {
    match self {
      Self::Seek(seconds) => format!("{} s", signed(seconds)),
      Self::Speed(speed) => format!("{}x", number(speed)),
      Self::Volume(percent) => format!("Volume {} %", number(percent)),
      Self::SubtitleDelay(ms) => format!("Subtitle delay {}", delay(ms)),
      Self::AudioDelay(ms) => format!("Audio delay {}", delay(ms)),
      Self::Text(text) => text,
      Self::Muted(_) | Self::Paused(_) | Self::Frame { .. } => self.state_message().to_string(),
    }
  }

  fn state_message(&self) -> &'static str {
    match self {
      Self::Muted(true) => "Muted",
      Self::Muted(false) => "Unmuted",
      Self::Paused(true) => "Paused",
      Self::Paused(false) => "Playing",
      Self::Frame { forward: true } => "Next frame",
      _ => "Previous frame",
    }
  }
}

/// Whole numbers without decimals, otherwise at most two (1.25, 0.5).
fn number(value: f64) -> String {
  let text = format!("{value:.2}");
  text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// "+0.1 s", "-1.5 s" and "0 s" for a delay in milliseconds.
fn delay(milliseconds: i32) -> String {
  let seconds = f64::from(milliseconds) / 1000.0;
  if milliseconds == 0 {
    "0 s".to_string()
  } else {
    format!("{} s", signed(seconds))
  }
}

fn signed(value: f64) -> String {
  let sign = if value < 0.0 { '-' } else { '+' };
  format!("{sign}{}", number(value.abs()))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn seeks_show_sign_and_seconds() {
    assert_eq!(Outcome::Seek(30.0).message(), "+30 s");
    assert_eq!(Outcome::Seek(-5.0).message(), "-5 s");
    assert_eq!(Outcome::Seek(2.5).message(), "+2.5 s");
    assert_eq!(Outcome::Seek(600.0).message(), "+600 s");
  }

  #[test]
  fn speed_shows_the_factor() {
    assert_eq!(Outcome::Speed(1.25).message(), "1.25x");
    assert_eq!(Outcome::Speed(1.0).message(), "1x");
    assert_eq!(Outcome::Speed(0.25).message(), "0.25x");
    assert_eq!(Outcome::Speed(4.0).message(), "4x");
    assert_eq!(Outcome::Speed(0.5).message(), "0.5x");
  }

  #[test]
  fn volume_shows_percent() {
    assert_eq!(Outcome::Volume(70.0).message(), "Volume 70 %");
    assert_eq!(Outcome::Volume(0.0).message(), "Volume 0 %");
  }

  #[test]
  fn toggles_and_frames() {
    assert_eq!(Outcome::Muted(true).message(), "Muted");
    assert_eq!(Outcome::Muted(false).message(), "Unmuted");
    assert_eq!(Outcome::Paused(true).message(), "Paused");
    assert_eq!(Outcome::Paused(false).message(), "Playing");
    assert_eq!(Outcome::Frame { forward: true }.message(), "Next frame");
    assert_eq!(
      Outcome::Frame { forward: false }.message(),
      "Previous frame"
    );
  }

  #[test]
  fn text_is_shown_as_it_is() {
    assert_eq!(
      Outcome::Text("Subtitles off".into()).message(),
      "Subtitles off"
    );
  }

  #[test]
  fn delays_show_sign_and_seconds() {
    assert_eq!(
      Outcome::SubtitleDelay(100).message(),
      "Subtitle delay +0.1 s"
    );
    assert_eq!(
      Outcome::SubtitleDelay(-1500).message(),
      "Subtitle delay -1.5 s"
    );
    assert_eq!(Outcome::AudioDelay(200).message(), "Audio delay +0.2 s");
    assert_eq!(Outcome::AudioDelay(0).message(), "Audio delay 0 s");
  }
}
