//! "Always on top" (AC-10.1), best effort. GTK 4 has no API for it, and Wayland compositors give clients none: only
//! the user can set it, from the window menu (Alt+Space on GNOME). On X11 the window manager hint is set with
//! `wmctrl` when that is installed. It targets the active window, which is the one the user just used. Its exit
//! status is only reaped, not reported, so the messages say "requested". `wmctrl` is not in the Flatpak runtime.
//! Everywhere else the user is told how to do it by hand.

use std::process::{Command, Stdio};

use gtk::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
  /// Ask the window manager through `wmctrl`.
  Wmctrl,
  NotOnX11,
  NoWmctrl,
}

pub const HINT: &str = "Always on top: use the window menu (Alt+Space)";

pub fn plan(display_is_x11: bool, wmctrl_installed: bool) -> Plan {
  match (display_is_x11, wmctrl_installed) {
    (false, _) => Plan::NotOnX11,
    (true, false) => Plan::NoWmctrl,
    (true, true) => Plan::Wmctrl,
  }
}

/// The `wmctrl` arguments that set or clear the "above" state of the active window (the one the user just used).
pub fn wmctrl_args(on: bool) -> [&'static str; 4] {
  [
    "-r",
    ":ACTIVE:",
    "-b",
    if on { "add,above" } else { "remove,above" },
  ]
}

fn wmctrl_installed() -> bool {
  std::env::var_os("PATH")
    .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join("wmctrl").is_file()))
}

fn display_is_x11() -> bool {
  gtk::gdk::Display::default().is_some_and(|display| display.type_().name().contains("X11"))
}

/// Tries to set the state; the message for the on-screen display says what happened. `Ok` means it was requested.
pub fn set(on: bool) -> Result<&'static str, &'static str> {
  match plan(display_is_x11(), wmctrl_installed()) {
    Plan::Wmctrl => match Command::new("wmctrl")
      .args(wmctrl_args(on))
      .stdout(Stdio::null())
      .stderr(Stdio::null())
      .spawn()
    {
      Ok(mut child) => {
        std::thread::spawn(move || {
          let _ = child.wait();
        });
        Ok(if on {
          "Always on top"
        } else {
          "Not always on top"
        })
      }
      Err(_) => Err(HINT),
    },
    Plan::NotOnX11 | Plan::NoWmctrl => Err(HINT),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn only_x11_with_wmctrl_can_do_it() {
    assert_eq!(plan(true, true), Plan::Wmctrl);
    assert_eq!(plan(true, false), Plan::NoWmctrl);
    assert_eq!(plan(false, true), Plan::NotOnX11);
    assert_eq!(plan(false, false), Plan::NotOnX11);
  }

  #[test]
  fn the_arguments_add_or_remove_the_above_state() {
    assert_eq!(wmctrl_args(true)[3], "add,above");
    assert_eq!(wmctrl_args(false)[3], "remove,above");
  }
}
