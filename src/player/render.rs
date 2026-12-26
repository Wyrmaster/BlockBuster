use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use libmpv2::render::RenderContext;
use libmpv2::Mpv;

use super::error::Result;
use super::ffi::{self, GlLoader};

const LOG_DOMAIN: &str = "blockbuster";

/// Field order matters: the render context must drop before the mpv handle it was created from.
struct Renderer {
  context: RenderContext<'static>,
  loader: Rc<GlLoader>,
  _mpv: Rc<Mpv>,
}

impl Drop for Renderer {
  /// Replacing the update callback makes mpv wait for a running one, and libmpv2 frees the old callback
  /// only afterwards. Runs with the GL context current (see `connect_unrealize`).
  fn drop(&mut self) {
    self.context.set_update_callback(|| {});
  }
}

type SharedRenderer = Rc<RefCell<Option<Renderer>>>;

impl Renderer {
  fn new(mpv: &Rc<Mpv>, area: &gtk::GLArea) -> Result<Self> {
    let loader = Rc::new(GlLoader::new()?);
    let display = ffi::native_display(&area.display());
    let mut context = ffi::create_render_context(mpv, loader.clone(), display)?;
    let (sender, receiver) = async_channel::bounded::<()>(1);
    context.set_update_callback(move || {
      let _ = sender.try_send(());
    });
    spawn_redraw_task(receiver, area);
    Ok(Self {
      context,
      loader,
      _mpv: mpv.clone(),
    })
  }

  fn draw(&self, width: i32, height: i32) -> Result<()> {
    let fbo = self.loader.current_framebuffer();
    self.context.render::<()>(fbo, width, height, true)?;
    Ok(())
  }
}

/// The mpv update callback runs on an mpv thread, so it only signals a channel;
/// `queue_render` is called here on the GLib main context.
fn spawn_redraw_task(receiver: async_channel::Receiver<()>, area: &gtk::GLArea) {
  let weak = area.downgrade();
  glib::spawn_future_local(async move {
    while receiver.recv().await.is_ok() {
      let Some(area) = weak.upgrade() else {
        break;
      };
      area.queue_render();
    }
  });
}

/// Creates the video widget and ties the mpv render context to the GL context lifetime.
pub fn video_area(mpv: &Rc<Mpv>) -> gtk::GLArea {
  let area = gtk::GLArea::new();
  area.set_hexpand(true);
  area.set_vexpand(true);
  area.set_has_depth_buffer(false);
  area.set_has_stencil_buffer(false);
  let renderer: SharedRenderer = Rc::new(RefCell::new(None));
  crate::bench::probe::attach(&area, mpv);
  connect_realize(&area, mpv, &renderer);
  connect_render(&area, &renderer);
  connect_unrealize(&area, &renderer);
  area
}

fn connect_realize(area: &gtk::GLArea, mpv: &Rc<Mpv>, renderer: &SharedRenderer) {
  // Weak, so the closure does not keep mpv alive and `Engine::drop` sees the last strong handle.
  let mpv = Rc::downgrade(mpv);
  let renderer = renderer.clone();
  area.connect_realize(move |area| {
    let Some(mpv) = mpv.upgrade() else {
      return;
    };
    area.make_current();
    if let Some(error) = area.error() {
      glib::g_critical!(LOG_DOMAIN, "GL context failed: {error}");
      return;
    }
    match Renderer::new(&mpv, area) {
      Ok(created) => *renderer.borrow_mut() = Some(created),
      Err(error) => glib::g_critical!(LOG_DOMAIN, "render context failed: {error}"),
    }
  });
}

fn connect_render(area: &gtk::GLArea, renderer: &SharedRenderer) {
  let renderer = renderer.clone();
  let first_frame = Cell::new(true);
  area.connect_render(move |area, _| {
    let width = area.width() * area.scale_factor();
    let height = area.height() * area.scale_factor();
    if let Some(renderer) = renderer.borrow().as_ref() {
      log_first_frame(&first_frame);
      if let Err(error) = renderer.draw(width, height) {
        glib::g_warning!(LOG_DOMAIN, "render failed: {error}");
      }
      crate::bench::probe::on_render_done();
    }
    glib::Propagation::Stop
  });
}

/// Feeds the first-frame timing of the T-7 benchmark.
fn log_first_frame(first_frame: &Cell<bool>) {
  if first_frame.replace(false) {
    glib::g_debug!(LOG_DOMAIN, "first render callback");
  }
}

/// The render context needs the GL context current to release its GL objects.
fn connect_unrealize(area: &gtk::GLArea, renderer: &SharedRenderer) {
  let renderer = renderer.clone();
  area.connect_unrealize(move |area| {
    area.make_current();
    let taken = renderer.borrow_mut().take();
    drop(taken);
  });
}
