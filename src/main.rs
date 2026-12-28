mod app;
mod bench;
mod keymap;
mod media_files;
mod mpris;
mod player;
mod playlist;
mod store;
mod ui;
mod version;

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use player::engine::Engine;

type EngineSlot = Rc<RefCell<Option<Rc<Engine>>>>;

fn main() -> glib::ExitCode {
  // Opening a video from the file manager can start the app with this set; libadwaita then ignores the desktop's
  // dark/light setting (it comes through the settings portal) and the dialogs turn light on a dark desktop.
  // Still single-threaded here, which `remove_var` needs.
  std::env::remove_var("ADW_DISABLE_PORTAL");
  // `std::env::args` would panic on a file name that is not UTF-8.
  let os_args: Vec<std::ffi::OsString> = std::env::args_os().collect();
  let args: Vec<String> = os_args
    .iter()
    .map(|arg| arg.to_string_lossy().into_owned())
    .collect();
  match bench::parse_args(&args) {
    Ok((rest, config)) => run(&keep_rest(&os_args, &rest), config),
    Err(message) => {
      eprintln!("{message}");
      glib::ExitCode::from(2)
    }
  }
}

/// The arguments (as the OS gave them) that `parse_args` left over: it works on text, so they are matched in order.
fn keep_rest(os_args: &[std::ffi::OsString], rest: &[String]) -> Vec<std::ffi::OsString> {
  let mut wanted = rest.iter().peekable();
  let mut kept = Vec::new();
  for arg in os_args {
    if wanted
      .next_if(|text| **text == arg.to_string_lossy())
      .is_some()
    {
      kept.push(arg.clone());
    }
  }
  kept
}

fn run(args: &[std::ffi::OsString], bench_config: Option<bench::BenchConfig>) -> glib::ExitCode {
  let app = adw::Application::builder()
    .application_id(app::APP_ID)
    .flags(gio::ApplicationFlags::HANDLES_OPEN)
    .build();
  let slot: EngineSlot = Rc::new(RefCell::new(None));
  let on_activate = slot.clone();
  app.connect_startup(|_| {
    // GTK has just set the user's locale for the whole process; mpv needs "C" for numbers.
    player::ffi::force_c_numeric_locale();
    ui::window::load_css();
    ui::window::register_icon();
  });
  app.connect_activate(move |app| {
    let engine = ensure_window(app, &on_activate);
    if let (Some(engine), Some(config)) = (engine, bench_config.clone()) {
      spawn_bench(engine, config);
    }
  });
  app.connect_open(move |app, files, _| {
    if ensure_window(app, &slot).is_some() {
      open_files(files);
    }
  });
  app.connect_shutdown(|_| ui::session::shutdown());
  app.run_with_args_os(args)
}

/// The benchmark has printed everything; ffmpeg's nvdec can crash while a window with a running decoder is torn
/// down, which would turn the exit code into 139.
fn exit_now(code: u8) -> ! {
  let _ = std::io::Write::flush(&mut std::io::stdout());
  std::process::exit(i32::from(code));
}

/// `--bench-seek`: runs the benchmark once, then exits the process with code 1 if a limit was missed.
fn spawn_bench(engine: Rc<Engine>, config: bench::BenchConfig) {
  glib::spawn_future_local(async move {
    glib::timeout_future(std::time::Duration::from_millis(500)).await;
    let passed = bench::runner::run(engine, &config).await;
    exit_now(u8::from(!passed));
  });
}

/// Creates the window on first use; a later activation or open raises the existing one.
fn ensure_window(app: &adw::Application, slot: &EngineSlot) -> Option<Rc<Engine>> {
  if let Some(window) = app.active_window() {
    window.present();
    if let Some(engine) = slot.borrow().as_ref() {
      return Some(engine.clone());
    }
  }
  match ui::window::present(app) {
    Ok(engine) => {
      *slot.borrow_mut() = Some(engine.clone());
      Some(engine)
    }
    Err(error) => {
      glib::g_critical!("blockbuster", "cannot start the player: {error}");
      app.quit();
      None
    }
  }
}

/// The files and folders of the command line (or a file manager) become the playlist.
fn open_files(files: &[gio::File]) {
  let paths: Vec<std::path::PathBuf> = files.iter().map(open_path).collect();
  ui::session::open(&paths);
}

/// Local files by path; anything else (a URL) is kept as the URI text for mpv.
fn open_path(file: &gio::File) -> std::path::PathBuf {
  file
    .path()
    .unwrap_or_else(|| std::path::PathBuf::from(file.uri().as_str()))
}

#[cfg(test)]
mod tests {
  use std::ffi::OsString;
  use std::os::unix::ffi::OsStringExt;

  use super::keep_rest;

  #[test]
  fn arguments_that_are_not_utf8_survive_the_flag_filter() {
    let odd = OsString::from_vec(b"/a/\xff.mkv".to_vec());
    let os_args = vec![
      OsString::from("blockbuster"),
      OsString::from("--bench-seek"),
      OsString::from("clip.mkv"),
      odd.clone(),
    ];
    let rest = vec![
      "blockbuster".to_string(),
      odd.to_string_lossy().into_owned(),
    ];
    assert_eq!(
      keep_rest(&os_args, &rest),
      vec![OsString::from("blockbuster"), odd]
    );
  }
}
