use crate::app::{APP_ID, APP_NAME, AUTHOR};
use crate::version;
use adw::prelude::*;

pub fn show(parent: &impl IsA<gtk::Widget>) {
  let dialog = adw::AboutDialog::builder()
    .application_name(APP_NAME)
    .application_icon(APP_ID)
    .developer_name(AUTHOR)
    .developers([AUTHOR])
    .version(version::display_version())
    .build();
  dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
  use std::path::Path;

  const ICONS: [(&str, &str); 2] = [
    (
      "scalable/apps/io.github.wyrmaster.BlockBuster.svg",
      "0 0 128 128",
    ),
    (
      "symbolic/apps/io.github.wyrmaster.BlockBuster-symbolic.svg",
      "0 0 16 16",
    ),
  ];

  /// Without an XML crate: checks the declaration, the root element, the viewBox and that tags are balanced.
  fn assert_well_formed(text: &str, view_box: &str) {
    assert!(text.starts_with("<?xml"), "missing XML declaration");
    assert!(
      text.contains("<svg xmlns=\"http://www.w3.org/2000/svg\""),
      "missing svg root with namespace"
    );
    assert!(
      text.contains(&format!("viewBox=\"{view_box}\"")),
      "viewBox {view_box} not found"
    );
    assert!(!text.contains("href="), "external reference");
    let (mut open, mut close, mut selfclosed) = (0, 0, 0);
    for tag in text
      .split('<')
      .skip(1)
      .map(|part| part.split('>').next().unwrap_or(""))
    {
      if tag.starts_with('?') || tag.starts_with('!') {
        continue;
      }
      if tag.starts_with('/') {
        close += 1;
      } else if tag.ends_with('/') {
        selfclosed += 1;
      } else {
        open += 1;
      }
    }
    assert_eq!(open, close, "unbalanced tags ({selfclosed} self-closing)");
  }

  #[test]
  fn icon_files_exist_and_are_well_formed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/icons/hicolor");
    for (path, view_box) in ICONS {
      let text =
        std::fs::read_to_string(root.join(path)).unwrap_or_else(|error| panic!("{path}: {error}"));
      assert_well_formed(&text, view_box);
    }
  }
}
