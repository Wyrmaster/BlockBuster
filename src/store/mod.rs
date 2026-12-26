//! Persistence: JSON files in the XDG dirs, written atomically. No GTK types.

#[allow(dead_code, reason = "used by the config and resume stores")]
pub mod atomic;
pub mod config;
pub mod json;
pub mod resume;
pub mod resume_cache;
pub mod window_state;

#[cfg(test)]
mod attack_tests;
