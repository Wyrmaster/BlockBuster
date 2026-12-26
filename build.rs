use std::process::Command;

// Keep the dev fallback in sync with version.rs.
const FALLBACK: &str = "0.0.0-dev";

fn from_env() -> Option<String> {
  std::env::var("BLOCKBUSTER_VERSION")
    .ok()
    .filter(|value| !value.trim().is_empty())
}

fn from_git() -> Option<String> {
  let output = Command::new("git")
    .args([
      "describe",
      "--tags",
      "--abbrev=0",
      "--match",
      "v[0-9]*.[0-9]*.[0-9]*",
    ])
    .output()
    .ok()?;
  if !output.status.success() {
    return None;
  }
  let tag = String::from_utf8(output.stdout).ok()?;
  Some(tag.trim().to_string()).filter(|value| !value.is_empty())
}

fn git_dir() -> Option<String> {
  let output = Command::new("git")
    .args(["rev-parse", "--git-dir"])
    .output()
    .ok()?;
  if !output.status.success() {
    return None;
  }
  let dir = String::from_utf8(output.stdout).ok()?;
  Some(dir.trim().to_string()).filter(|value| !value.is_empty())
}

fn main() {
  println!("cargo:rerun-if-env-changed=BLOCKBUSTER_VERSION");
  if let Some(dir) = git_dir() {
    println!("cargo:rerun-if-changed={dir}/HEAD");
    println!("cargo:rerun-if-changed={dir}/refs/tags");
    println!("cargo:rerun-if-changed={dir}/packed-refs");
  }
  let raw = from_env()
    .or_else(from_git)
    .unwrap_or_else(|| FALLBACK.to_string());
  let version = raw.strip_prefix('v').unwrap_or(&raw);
  println!("cargo:rustc-env=BLOCKBUSTER_VERSION={version}");
}
