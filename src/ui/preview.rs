//! The preview card over the seek bar: the picture of the video at the time under the pointer and that time under it.
//! It is a plain overlay child that never takes pointer or keyboard input. The `Thumbnails` worker lives here: it is
//! created on the first file, told about every later one, and dropped with the window.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;

use gtk::prelude::*;
use gtk::{gdk, glib, graphene};

use super::css;
use super::preview_math::{self, PreviewState};
use crate::player::engine::Engine;
use crate::player::thumbs::{ThumbResult, Thumbnails};
use crate::player::thumbs_math::THUMB_WIDTH;
use crate::player::timefmt::format_time;

const CSS: &str = "
.preview-card { background-color: rgba(0, 0, 0, 0.8); color: white; border-radius: 8px; padding: 4px; }
.preview-card picture { border-radius: 4px; }";
/// Padding of the card on each side, matching the style sheet.
const PADDING: i32 = 4;
/// Distance kept between the card and the window edge, and between the card and the bar.
const EDGE_MARGIN: f64 = 8.0;
const BAR_GAP: f64 = 20.0;

pub struct Preview {
  card: gtk::Box,
  picture: gtk::Picture,
  caption: gtk::Label,
  engine: Weak<Engine>,
  thumbs: RefCell<Option<Thumbnails>>,
  state: RefCell<PreviewState>,
  hover_time: Cell<f64>,
  /// False for streams and URLs: only local files get previews.
  enabled: Cell<bool>,
  /// When the request the card waits for went out, for the debug log.
  requested_at: Cell<Option<Instant>>,
}

impl Preview {
  pub fn new(engine: &Rc<Engine>) -> Rc<Self> {
    css::load_once(CSS);
    let preview = Rc::new(Self::build(engine));
    let weak = Rc::downgrade(&preview);
    engine.on_load(move |path| {
      if let Some(preview) = weak.upgrade() {
        preview.load(path);
      }
    });
    preview
  }

  fn build(engine: &Rc<Engine>) -> Self {
    let picture = gtk::Picture::new();
    picture.set_visible(false);
    let caption = gtk::Label::new(Some("0:00"));
    caption.add_css_class("numeric");
    caption.add_css_class("caption");
    let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
    card.add_css_class("preview-card");
    card.set_size_request(THUMB_WIDTH as i32 + 2 * PADDING, -1);
    card.set_halign(gtk::Align::Start);
    card.set_valign(gtk::Align::End);
    card.set_can_target(false);
    card.set_focusable(false);
    card.set_visible(false);
    card.append(&picture);
    card.append(&caption);
    Self {
      card,
      picture,
      caption,
      engine: Rc::downgrade(engine),
      thumbs: RefCell::new(None),
      state: RefCell::new(PreviewState::default()),
      hover_time: Cell::new(0.0),
      enabled: Cell::new(false),
      requested_at: Cell::new(None),
    }
  }

  /// The card, to be added as an overlay child.
  pub fn widget(&self) -> &gtk::Box {
    &self.card
  }

  /// A new file: forgets everything shown and lets the worker open it (creating the worker for the first file).
  fn load(self: &Rc<Self>, path: &str) {
    self.hide();
    self.enabled.set(preview_math::is_local_path(path));
    if !self.enabled.get() {
      return;
    }
    let mut thumbs = self.thumbs.borrow_mut();
    if let Some(thumbs) = thumbs.as_ref() {
      thumbs.load(path);
      self.warm(thumbs);
      return;
    }
    let weak = Rc::downgrade(self);
    let created = Thumbnails::new(move |result| {
      if let Some(preview) = weak.upgrade() {
        preview.show_result(&result);
      }
    });
    match created {
      Ok(created) => {
        created.load(path);
        self.warm(&created);
        *thumbs = Some(created);
      }
      Err(error) => glib::g_warning!("blockbuster", "no seek bar previews: {error}"),
    }
  }

  /// Fetches the bucket at the playback position right after a file is opened, so the first hover near it finds the
  /// preview cached. Nobody waits for the result: the card only takes results for what the pointer asked for.
  fn warm(&self, thumbs: &Thumbnails) {
    let position = self.engine.upgrade().and_then(|engine| engine.position());
    thumbs.request(position.unwrap_or(0.0));
  }

  /// The pointer is at `x` (in the coordinates of `bar`) over the seek bar, also while it is dragged.
  pub fn hover(&self, bar: &gtk::Scale, x: f64) {
    if !self.enabled.get() {
      return;
    }
    let track = bar.range_rect();
    let duration = self.engine.upgrade().and_then(|engine| engine.duration());
    let Some(seconds) =
      preview_math::time_at(x, f64::from(track.x()), f64::from(track.width()), duration)
    else {
      return;
    };
    self.hover_time.set(seconds);
    let wanted = self.state.borrow_mut().hover(seconds);
    if wanted.is_some() {
      if let Some(thumbs) = self.thumbs.borrow().as_ref() {
        self.requested_at.set(Some(Instant::now()));
        glib::g_debug!(
          "blockbuster",
          "preview: request {seconds:.1} s (bucket {})",
          wanted.unwrap_or_default()
        );
        thumbs.request(seconds);
      }
    }
    self.refresh_caption();
    self.place(bar, x);
    self.card.set_visible(true);
  }

  /// The pointer left the bar: the card goes and the pending request is withdrawn.
  pub fn leave(&self) {
    self.hide();
    if let Some(thumbs) = self.thumbs.borrow().as_ref() {
      thumbs.cancel();
    }
  }

  /// Hides the card, drops its picture (so the next show never starts with an old frame, not even one of the previous
  /// file) and forgets the preview state (the bar hid, the pointer left or the file changed).
  pub fn hide(&self) {
    self.card.set_visible(false);
    self.picture.set_paintable(None::<&gdk::Paintable>);
    self.picture.set_visible(false);
    self.state.borrow_mut().reset();
  }

  fn refresh_caption(&self) {
    let time = self.state.borrow().caption_time(self.hover_time.get());
    self.caption.set_text(&format_time(time));
  }

  /// Centres the card above the pointer, inside the window. The position is worked out on each pointer event, so a
  /// resize is picked up by the next one (the card only shows while the pointer moves over the bar). Right-to-left
  /// layouts are out of scope: the card is placed in absolute window coordinates.
  fn place(&self, bar: &gtk::Scale, x: f64) {
    let Some(overlay) = self.card.parent() else {
      return;
    };
    let Some(point) = bar.compute_point(&overlay, &graphene::Point::new(x as f32, 0.0)) else {
      return;
    };
    let card_width = f64::from(THUMB_WIDTH) + f64::from(2 * PADDING);
    let left = preview_math::card_left(
      f64::from(point.x()),
      card_width,
      f64::from(overlay.width()),
      EDGE_MARGIN,
    );
    let bottom = f64::from(overlay.height()) - f64::from(point.y()) + BAR_GAP;
    self.card.set_margin_start(left as i32);
    self.card.set_margin_bottom(bottom as i32);
  }

  fn show_result(&self, result: &ThumbResult) {
    let thumbnail = &result.thumbnail;
    if !self.state.borrow_mut().ready(result.bucket, thumbnail.time) {
      return;
    }
    let (width, height) = (thumbnail.width as usize, thumbnail.height as usize);
    if width == 0 || height == 0 || thumbnail.rgba.len() != width * height * 4 {
      return;
    }
    let bytes = glib::Bytes::from(&thumbnail.rgba[..]);
    let texture = gdk::MemoryTexture::new(
      thumbnail.width as i32,
      thumbnail.height as i32,
      gdk::MemoryFormat::R8g8b8a8,
      &bytes,
      width * 4,
    );
    self.picture.set_paintable(Some(&texture));
    self
      .picture
      .set_size_request(thumbnail.width as i32, thumbnail.height as i32);
    self.picture.set_visible(true);
    self.refresh_caption();
    let waited = self.requested_at.get().map(|at| at.elapsed().as_millis());
    glib::g_debug!(
      "blockbuster",
      "preview: shown bucket {} after {waited:?} ms",
      result.bucket
    );
  }
}
