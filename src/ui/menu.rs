use gtk::gio;

/// Primary menu shown from the header bar.
pub fn primary_menu() -> gio::Menu {
  let menu = gio::Menu::new();
  menu.append(Some("Open Files…"), Some("win.open-files"));
  menu.append(Some("Open Folder…"), Some("win.open-folder"));
  menu.append(Some("Preferences"), Some("win.preferences"));
  menu.append(Some("About BlockBuster"), Some("win.about"));
  menu
}
