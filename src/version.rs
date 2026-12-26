//! Version string handling. The raw version comes from `build.rs` (git tag or CI).

pub const DEV_FALLBACK: &str = "0.0.0-dev";

/// Reduces a raw version (`v1.2.3`, `1.2.3.45`, `1.2.3-rc1`) to `major.minor.patch`.
/// Anything that does not start with three numeric parts yields the dev fallback.
pub fn normalize(raw: &str) -> String {
  let trimmed = raw.trim();
  if trimmed == DEV_FALLBACK {
    return DEV_FALLBACK.to_string();
  }
  let without_v = trimmed.strip_prefix('v').unwrap_or(trimmed);
  let core = without_v.split(['-', '+']).next().unwrap_or("");
  let parts: Vec<&str> = core.split('.').take(3).collect();
  if parts.len() == 3 && parts.iter().all(|part| is_number(part)) {
    parts.join(".")
  } else {
    DEV_FALLBACK.to_string()
  }
}

fn is_number(part: &str) -> bool {
  !part.is_empty() && part.chars().all(|c| c.is_ascii_digit())
}

/// The version of this build, shown to the user as `major.minor.patch`.
pub fn display_version() -> String {
  normalize(env!("BLOCKBUSTER_VERSION"))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn strips_leading_v() {
    assert_eq!(normalize("v1.2.3"), "1.2.3");
  }

  #[test]
  fn keeps_major_minor_patch() {
    assert_eq!(normalize("1.2.3"), "1.2.3");
  }

  #[test]
  fn drops_build_number() {
    assert_eq!(normalize("v1.1.0.5"), "1.1.0");
  }

  #[test]
  fn drops_prerelease_suffix() {
    assert_eq!(normalize("1.2.3-rc1"), "1.2.3");
  }

  #[test]
  fn dev_fallback() {
    assert_eq!(normalize("0.0.0-dev"), DEV_FALLBACK);
    assert_eq!(normalize(""), DEV_FALLBACK);
    assert_eq!(normalize("v1.2"), DEV_FALLBACK);
    assert_eq!(normalize("nonsense"), DEV_FALLBACK);
  }
}
