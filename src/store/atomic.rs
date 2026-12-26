//! Atomic file writes and the quarantine of unreadable files, shared by the store files.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Writes `contents` to a temporary file next to `path`, flushes it to disk and renames it over `path`, so a reader
/// (or a crash) never sees a half-written file. Creates the parent directory when it is missing.
pub fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
  if let Some(parent) = path
    .parent()
    .filter(|parent| !parent.as_os_str().is_empty())
  {
    fs::create_dir_all(parent)?;
  }
  let temp = sibling(path, ".tmp");
  let result = write_synced(&temp, contents).and_then(|()| fs::rename(&temp, path));
  if result.is_err() {
    let _ = fs::remove_file(&temp);
  }
  result
}

fn write_synced(path: &Path, contents: &str) -> io::Result<()> {
  let mut file = File::create(path)?;
  file.write_all(contents.as_bytes())?;
  file.sync_all()
}

/// Moves an unreadable file aside to `<name>.corrupt` (replacing an older one) so the next save does not destroy it.
/// Failure is ignored: the caller carries on with defaults either way.
pub fn quarantine(path: &Path) {
  let _ = fs::rename(path, sibling(path, ".corrupt"));
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
  let mut name = path.file_name().unwrap_or_default().to_os_string();
  name.push(suffix);
  path.with_file_name(name)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn writes_and_replaces_without_leaving_a_temp_file() {
    let dir = tempdir("atomic-write");
    let path = dir.join("nested").join("file.json");
    write_atomic(&path, "one").unwrap();
    write_atomic(&path, "two").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "two");
    assert!(!sibling(&path, ".tmp").exists());
  }

  #[test]
  fn quarantine_keeps_the_bad_file_aside() {
    let dir = tempdir("atomic-quarantine");
    let path = dir.join("file.json");
    fs::write(&path, "bad").unwrap();
    quarantine(&path);
    assert!(!path.exists());
    assert_eq!(
      fs::read_to_string(sibling(&path, ".corrupt")).unwrap(),
      "bad"
    );
  }

  fn tempdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("blockbuster-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
  }
}
