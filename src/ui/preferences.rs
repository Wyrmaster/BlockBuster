//! The preferences window (Ctrl+,): seek steps (AC-2.2), decoding (AC-6.3), subtitle size (AC-4.5) and resume
//! (AC-5.5). Every change is applied at once and saved to `config.json`.

use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gio, glib};

use super::{keys, session};
use crate::keymap::{self, SeekStep, SeekSteps};
use crate::player::engine::Engine;
use crate::player::hwdec::HwDecoding;
use crate::player::subtitle_settings::SubtitleSettings;
use crate::store::config::Config;
use crate::store::resume::{MAX_FORGET_DAYS, MAX_WATCHED_PERCENT, MIN_WATCHED_PERCENT};

const LOG_DOMAIN: &str = "blockbuster";

/// Applies the stored preferences that are not engine start options (call once after the engine exists).
fn apply_stored(engine: &Engine) {
  let config = Config::load();
  keymap::set_seek_steps(config.seek_steps);
  keys::apply_shortcuts(config.shortcuts);
  session::set_folder_siblings(config.load_folder_siblings);
  report(engine.set_subtitle_settings(config.subtitles));
  report(engine.set_loudness_normalization(config.normalize_loudness));
}

/// Adds `win.preferences` (menu item; the key comes from the key map) and applies the stored preferences to the engine.
pub fn install(window: &adw::ApplicationWindow, engine: &Rc<Engine>) {
  match window.application() {
    Some(app) => keys::bind_application(app.upcast_ref()),
    None => glib::g_warning!(LOG_DOMAIN, "the window has no application: no accelerators"),
  }
  apply_stored(engine);
  let action = gio::SimpleAction::new("preferences", None);
  let (parent, engine) = (window.clone(), engine.clone());
  action.connect_activate(move |_, _| show(&parent, &engine));
  window.add_action(&action);
}

/// Opens the preferences window over `parent`.
pub fn show(parent: &adw::ApplicationWindow, engine: &Rc<Engine>) {
  if parent.visible_dialog().is_some() {
    return;
  }
  let config = Config::load();
  let page = adw::PreferencesPage::builder()
    .title("Settings")
    .icon_name("preferences-system-symbolic")
    .build();
  page.add(&seek_group(&config));
  page.add(&playback_group(&config, engine));
  page.add(&resume_group(&config));
  page.add(&general_group(&config));
  let dialog = adw::PreferencesDialog::builder()
    .title("Preferences")
    .search_enabled(false)
    .build();
  dialog.add(&page);
  dialog.add(&super::shortcuts_page::page());
  let window = parent.downgrade();
  dialog.connect_closed(move |_| {
    // Focus would return to the header menu button, where Space opens the menu instead of pausing.
    let window = window.clone();
    glib::idle_add_local_once(move || {
      if let Some(window) = window.upgrade() {
        gtk::prelude::GtkWindowExt::set_focus(&window, None::<&gtk::Widget>);
      }
    });
  });
  dialog.present(Some(parent));
}

/// Reloads the config, applies the change and saves it, so two open dialogs cannot overwrite each other's fields. A
/// failed save is logged and the change stays live for this session.
pub(super) fn update(change: impl FnOnce(&mut Config)) {
  let mut config = Config::load();
  change(&mut config);
  if let Err(error) = config.save() {
    glib::g_warning!(LOG_DOMAIN, "could not save the preferences: {error}");
  }
}

fn report<E: std::fmt::Debug>(result: Result<(), E>) {
  if let Err(error) = result {
    glib::g_warning!(LOG_DOMAIN, "could not apply a preference: {error:?}");
  }
}

fn seek_group(config: &Config) -> adw::PreferencesGroup {
  let group = adw::PreferencesGroup::builder()
    .title("Seek steps")
    .description("Arrow keys, Shift and Ctrl+arrows, and the seek bar wheel")
    .build();
  let steps = config.seek_steps;
  let rows = [
    ("Small step (seconds)", SeekStep::Small),
    ("Medium step, Shift (seconds)", SeekStep::Medium),
    ("Large step, Ctrl (seconds)", SeekStep::Large),
  ];
  for (title, step) in rows {
    let row = adw::SpinRow::with_range(SeekSteps::MIN, SeekSteps::MAX, 1.0);
    row.set_title(title);
    row.set_value(steps.seconds(step));
    row.set_digits(0);
    row.connect_value_notify(move |row| {
      update(|config| {
        config.seek_steps = with_step(config.seek_steps, step, row.value().round());
        keymap::set_seek_steps(config.seek_steps);
      });
    });
    group.add(&row);
  }
  group
}

/// `steps` with one step replaced (the value is clamped by `SeekSteps::new`).
fn with_step(steps: SeekSteps, step: SeekStep, seconds: f64) -> SeekSteps {
  let pick = |which: SeekStep| {
    if which == step {
      seconds
    } else {
      steps.seconds(which)
    }
  };
  SeekSteps::new(
    pick(SeekStep::Small),
    pick(SeekStep::Medium),
    pick(SeekStep::Large),
  )
}

fn playback_group(config: &Config, engine: &Rc<Engine>) -> adw::PreferencesGroup {
  let group = adw::PreferencesGroup::builder().title("Playback").build();
  group.add(&hwdec_row(config, engine));
  group.add(&subtitle_row(config, engine));
  group.add(&normalize_row(config, engine));
  group
}

fn hwdec_row(config: &Config, engine: &Rc<Engine>) -> adw::ComboRow {
  let labels: Vec<&str> = HwDecoding::ALL.iter().map(|mode| mode.label()).collect();
  let row = adw::ComboRow::builder()
    .title("Hardware decoding")
    .subtitle(
      "Automatic: NVIDIA hardware, otherwise software. Hardware also tries VA-API. \
       Applies to the next file or seek",
    )
    .model(&gtk::StringList::new(&labels))
    .build();
  let current = config.effective_hwdec();
  row.set_selected(hwdec_index(current));
  let engine = engine.clone();
  row.connect_selected_notify(move |row| {
    let mode = hwdec_at(row.selected());
    update(|config| config.hwdec = Some(mode));
    report(engine.set_hwdec(mode));
  });
  row
}

fn hwdec_index(mode: HwDecoding) -> u32 {
  HwDecoding::ALL
    .iter()
    .position(|candidate| *candidate == mode)
    .unwrap_or(0) as u32
}

fn hwdec_at(index: u32) -> HwDecoding {
  HwDecoding::ALL
    .get(index as usize)
    .copied()
    .unwrap_or_default()
}

fn subtitle_row(config: &Config, engine: &Rc<Engine>) -> adw::SpinRow {
  let row = adw::SpinRow::with_range(
    f64::from(SubtitleSettings::MIN_PERCENT),
    f64::from(SubtitleSettings::MAX_PERCENT),
    5.0,
  );
  row.set_title("Subtitle size (percent)");
  row.set_value(f64::from(config.subtitles.size_percent));
  let engine = engine.clone();
  row.connect_value_notify(move |row| {
    let settings = SubtitleSettings::new(row.value().round() as u32);
    update(|config| config.subtitles = settings);
    report(engine.set_subtitle_settings(settings));
  });
  row
}

fn normalize_row(config: &Config, engine: &Rc<Engine>) -> adw::SwitchRow {
  let row = adw::SwitchRow::builder()
    .title("Normalize loudness")
    .subtitle("Makes quiet videos louder; turn off for the original dynamics")
    .active(config.normalize_loudness)
    .build();
  let engine = engine.clone();
  row.connect_active_notify(move |row| {
    let normalize = row.is_active();
    update(|config| config.normalize_loudness = normalize);
    report(engine.set_loudness_normalization(normalize));
  });
  row
}

fn resume_group(config: &Config) -> adw::PreferencesGroup {
  let group = adw::PreferencesGroup::builder().title("Resume").build();
  let switch = adw::SwitchRow::builder()
    .title("Resume where you left off")
    .subtitle("Remember the position of each file")
    .active(config.resume)
    .build();
  switch.connect_active_notify(move |row| {
    update(|config| config.resume = row.is_active());
  });
  group.add(&switch);
  group.add(&forget_days_row(config));
  group.add(&watched_percent_row(config));
  group.add(&clean_row());
  group.add(&clear_row());
  group
}

fn forget_days_row(config: &Config) -> adw::SpinRow {
  let row = adw::SpinRow::with_range(0.0, f64::from(MAX_FORGET_DAYS), 1.0);
  row.set_title("Forget positions after N days");
  row.set_subtitle("0 keeps them until they are cleared");
  row.set_digits(0);
  row.set_value(f64::from(config.resume_forget_days));
  row.connect_value_notify(move |row| {
    update(|config| config.resume_forget_days = row.value().round() as u32);
  });
  row
}

fn watched_percent_row(config: &Config) -> adw::SpinRow {
  let row = adw::SpinRow::with_range(
    f64::from(MIN_WATCHED_PERCENT),
    f64::from(MAX_WATCHED_PERCENT),
    1.0,
  );
  row.set_title("Treat as watched at P %");
  row.set_subtitle("Positions at or beyond this part of the video are forgotten");
  row.set_digits(0);
  row.set_value(f64::from(config.resume_watched_percent));
  row.connect_value_notify(move |row| {
    update(|config| config.resume_watched_percent = row.value().round() as u32);
  });
  row
}

/// The subtitle of the clean-up row after a run.
fn removed_text(removed: usize) -> String {
  match removed {
    1 => "1 saved position removed".to_string(),
    count => format!("{count} saved positions removed"),
  }
}

fn clean_row() -> adw::ActionRow {
  let button = gtk::Button::builder()
    .label("Clean up saved positions now")
    .valign(gtk::Align::Center)
    .build();
  let row = adw::ActionRow::builder()
    .title("Clean up")
    .subtitle("Apply both limits to the saved positions at once")
    .build();
  row.add_suffix(&button);
  row.set_activatable_widget(Some(&button));
  let target = row.clone();
  button.connect_clicked(move |_| target.set_subtitle(&removed_text(session::clean_resume())));
  row
}

fn general_group(config: &Config) -> adw::PreferencesGroup {
  let group = adw::PreferencesGroup::builder().title("General").build();
  let switch = adw::SwitchRow::builder()
    .title("Load other videos from the same folder")
    .subtitle("Opening one video queues the other videos of its folder.")
    .active(config.load_folder_siblings)
    .build();
  switch.connect_active_notify(move |row| {
    session::set_folder_siblings(row.is_active());
    update(|config| config.load_folder_siblings = row.is_active());
  });
  group.add(&switch);
  group
}

fn clear_row() -> adw::ActionRow {
  let button = gtk::Button::builder()
    .label("Clear")
    .valign(gtk::Align::Center)
    .css_classes(["destructive-action"])
    .build();
  let row = adw::ActionRow::builder()
    .title("Saved positions")
    .subtitle("Forget where every file was left")
    .build();
  row.add_suffix(&button);
  row.set_activatable_widget(Some(&button));
  button.connect_clicked(move |button| {
    session::clear_resume();
    button.set_label("Cleared");
    button.set_sensitive(false);
    let button = button.clone();
    glib::timeout_add_local_once(Duration::from_secs(2), move || {
      button.set_label("Clear");
      button.set_sensitive(true);
    });
  });
  row
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_clean_up_result_is_worded_for_one_and_many() {
    assert_eq!(removed_text(0), "0 saved positions removed");
    assert_eq!(removed_text(1), "1 saved position removed");
    assert_eq!(removed_text(12), "12 saved positions removed");
  }

  #[test]
  fn replacing_one_step_keeps_the_others() {
    let steps = SeekSteps::new(5.0, 30.0, 60.0);
    let changed = with_step(steps, SeekStep::Medium, 45.0);
    assert_eq!(changed, SeekSteps::new(5.0, 45.0, 60.0));
  }

  #[test]
  fn a_replaced_step_stays_in_range() {
    let changed = with_step(SeekSteps::default(), SeekStep::Large, 9999.0);
    assert_eq!(changed.seconds(SeekStep::Large), SeekSteps::MAX);
  }

  #[test]
  fn every_decoding_mode_has_a_row_index_and_back() {
    for mode in HwDecoding::ALL {
      assert_eq!(hwdec_at(hwdec_index(mode)), mode);
    }
    assert_eq!(hwdec_at(99), HwDecoding::default());
  }
}
