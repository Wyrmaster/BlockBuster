//! Saves a widget as it is drawn, as a PNG. Used for screenshots when mpv cannot hand over the decoded frame. The
//! caller passes the video area itself, so the control bar, the header and the on-screen message (siblings in the
//! overlay) are not in the picture. The result has the size of the window area, with aspect, rotation and flips as shown.

use std::path::Path;

use gtk::graphene;
use gtk::prelude::*;

pub fn save_png(widget: &gtk::Widget, path: &Path) -> Result<(), String> {
  let (width, height) = (widget.width(), widget.height());
  if width <= 0 || height <= 0 {
    return Err("the picture has no size yet".to_string());
  }
  let paintable = gtk::WidgetPaintable::new(Some(widget));
  let snapshot = gtk::Snapshot::new();
  paintable.snapshot(&snapshot, f64::from(width), f64::from(height));
  let node = snapshot.to_node().ok_or("nothing to draw")?;
  let renderer = widget
    .native()
    .and_then(|native| native.renderer())
    .ok_or("no renderer")?;
  let bounds = graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
  let texture = renderer.render_texture(&node, Some(&bounds));
  texture.save_to_png(path).map_err(|error| error.to_string())
}
