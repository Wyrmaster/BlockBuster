use std::fmt;

#[derive(Debug)]
pub enum PlayerError {
  Mpv(libmpv2::Error),
  GlLibrary(String),
  Thread(String),
}

pub type Result<T> = std::result::Result<T, PlayerError>;

impl fmt::Display for PlayerError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Mpv(error) => write!(f, "mpv error: {error:?}"),
      Self::GlLibrary(message) => write!(f, "OpenGL loader error: {message}"),
      Self::Thread(message) => write!(f, "thumbnail worker error: {message}"),
    }
  }
}

impl std::error::Error for PlayerError {}

impl From<libmpv2::Error> for PlayerError {
  fn from(error: libmpv2::Error) -> Self {
    Self::Mpv(error)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn display_names_the_cause() {
    let error = PlayerError::GlLibrary("missing".to_string());
    assert!(error.to_string().contains("missing"));
  }
}
