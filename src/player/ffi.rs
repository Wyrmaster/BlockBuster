//! The only unsafe code of the player: C library glue that no safe crate covers.

use std::ffi::{c_char, c_int, c_void, CStr, CString, OsStr};
use std::mem;
use std::os::unix::ffi::OsStrExt;
use std::rc::Rc;

use gtk::glib::object::ObjectExt;
use gtk::glib::prelude::ObjectType;
use libloading::Library;
use libmpv2::render::{OpenGLInitParams, RenderContext, RenderParam, RenderParamApiType};
use libmpv2::Mpv;

use super::error::{PlayerError, Result};

const LC_NUMERIC: c_int = 1;
const GL_FRAMEBUFFER_BINDING: u32 = 0x8CA6;

extern "C" {
  fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
}

type GetProcAddress = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type GetIntegerv = unsafe extern "C" fn(u32, *mut i32);

/// mpv refuses to start unless `LC_NUMERIC` is "C", and GTK sets the user's locale.
pub fn force_c_numeric_locale() {
  // SAFETY: the argument is a valid NUL-terminated string; only called from the main thread.
  unsafe {
    setlocale(LC_NUMERIC, c"C".as_ptr());
  }
}

/// Resolves OpenGL entry points through EGL, which GTK uses on Wayland and (by default) on X11.
pub(super) struct GlLoader {
  _library: Library,
  get_proc_address: GetProcAddress,
  get_integerv: GetIntegerv,
}

impl GlLoader {
  /// Must be called with the GTK GL context current.
  pub(super) fn new() -> Result<Self> {
    // SAFETY: loading libEGL runs only its (benign) initializers; the symbol type matches the EGL spec.
    let (library, get_proc_address) = unsafe {
      let library = Library::new("libEGL.so.1").map_err(loader_error)?;
      let symbol = library
        .get::<GetProcAddress>(b"eglGetProcAddress\0")
        .map_err(loader_error)?;
      let get_proc_address = *symbol;
      (library, get_proc_address)
    };
    let get_integerv = resolve_get_integerv(get_proc_address)?;
    Ok(Self {
      _library: library,
      get_proc_address,
      get_integerv,
    })
  }

  fn proc_address(&self, name: &str) -> *mut c_void {
    let Ok(name) = std::ffi::CString::new(name) else {
      return std::ptr::null_mut();
    };
    // SAFETY: valid NUL-terminated name; a GL context is current while mpv resolves functions.
    unsafe { (self.get_proc_address)(name.as_ptr()) }
  }

  /// The framebuffer GTK bound for the current `render` signal.
  pub(super) fn current_framebuffer(&self) -> i32 {
    let mut fbo: i32 = 0;
    // SAFETY: a GL context is current inside the render signal and `fbo` is a valid out pointer.
    unsafe { (self.get_integerv)(GL_FRAMEBUFFER_BINDING, &mut fbo) };
    fbo
  }
}

fn loader_error(error: libloading::Error) -> PlayerError {
  PlayerError::GlLibrary(error.to_string())
}

fn resolve_get_integerv(get_proc_address: GetProcAddress) -> Result<GetIntegerv> {
  let name: &CStr = c"glGetIntegerv";
  // SAFETY: valid NUL-terminated name.
  let pointer = unsafe { get_proc_address(name.as_ptr()) };
  if pointer.is_null() {
    return Err(PlayerError::GlLibrary(
      "glGetIntegerv not found".to_string(),
    ));
  }
  // SAFETY: glGetIntegerv has exactly this signature on every GL and GLES version.
  Ok(unsafe { mem::transmute::<*mut c_void, GetIntegerv>(pointer) })
}

fn gl_proc_address(loader: &Rc<GlLoader>, name: &str) -> *mut c_void {
  loader.proc_address(name)
}

/// The native display connection behind a GDK display, which mpv needs to open VA-API (`vaGetDisplay*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NativeDisplay {
  Wayland(*const c_void),
  X11(*const c_void),
  /// Neither (a broadway display, say): mpv falls back to its DRM probing.
  None,
}

type GetNativeDisplay = unsafe extern "C" fn(*mut c_void) -> *mut c_void;

/// Which native display a GDK display type is, by its GObject type name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DisplayKind {
  Wayland,
  X11,
}

fn display_kind(type_name: &str) -> Option<DisplayKind> {
  match type_name {
    "GdkWaylandDisplay" => Some(DisplayKind::Wayland),
    "GdkX11Display" => Some(DisplayKind::X11),
    _ => None,
  }
}

/// Asks libgtk-4 for the `wl_display` or X11 `Display` of `display`; there is no safe crate for it in the dependency set.
pub(super) fn native_display(display: &gtk::gdk::Display) -> NativeDisplay {
  let Some(kind) = display_kind(display.type_().name()) else {
    return NativeDisplay::None;
  };
  let symbol: &[u8] = match kind {
    DisplayKind::Wayland => b"gdk_wayland_display_get_wl_display\0",
    DisplayKind::X11 => b"gdk_x11_display_get_xdisplay\0",
  };
  // SAFETY: the library and symbol are the GTK ones already loaded into this process; the signature matches
  // `struct wl_display *gdk_wayland_display_get_wl_display (GdkDisplay *)` and `Display *gdk_x11_display_get_xdisplay`.
  let pointer = unsafe {
    let library = libloading::os::unix::Library::this();
    let Ok(function) = library.get::<GetNativeDisplay>(symbol) else {
      return NativeDisplay::None;
    };
    function(display.as_ptr().cast())
  };
  match (pointer.is_null(), kind) {
    (true, _) => NativeDisplay::None,
    (false, DisplayKind::Wayland) => NativeDisplay::Wayland(pointer.cast_const()),
    (false, DisplayKind::X11) => NativeDisplay::X11(pointer.cast_const()),
  }
}

/// Creates the mpv render context. The returned context borrows the handle only by contract:
/// the caller must keep `mpv` alive (and drop the context first), which `Renderer` enforces.
/// `display` is handed to mpv so that zero-copy VA-API can open the GPU through the same connection as GTK.
pub(super) fn create_render_context(
  mpv: &Mpv,
  loader: Rc<GlLoader>,
  display: NativeDisplay,
) -> Result<RenderContext<'static>> {
  let mut params = vec![
    RenderParam::ApiType(RenderParamApiType::OpenGl),
    RenderParam::InitParams(OpenGLInitParams {
      get_proc_address: gl_proc_address,
      ctx: loader,
    }),
  ];
  match display {
    NativeDisplay::Wayland(pointer) => params.push(RenderParam::WaylandDisplay(pointer)),
    NativeDisplay::X11(pointer) => params.push(RenderParam::X11Display(pointer)),
    NativeDisplay::None => {}
  }
  let context = mpv.create_render_context(params)?;
  // SAFETY: only the lifetime marker is erased; see the function documentation for the contract.
  Ok(unsafe { mem::transmute::<RenderContext<'_>, RenderContext<'static>>(context) })
}

/// Queues an mpv command without waiting for the core to run it; the outcome arrives as a `CommandReply` event.
pub(super) fn command_async(mpv: &Mpv, userdata: u64, name: &str, args: &[&str]) -> Result<()> {
  let strings = std::iter::once(name)
    .chain(args.iter().copied())
    .map(CString::new)
    .collect::<std::result::Result<Vec<_>, _>>()
    .map_err(|_| libmpv2::Error::Null)?;
  let mut pointers: Vec<*const c_char> = strings.iter().map(|text| text.as_ptr()).collect();
  pointers.push(std::ptr::null());
  // SAFETY: the handle is valid, `pointers` is a NULL-terminated array of NUL-terminated strings that outlive
  // the call, and mpv copies the arguments before returning.
  let code =
    unsafe { libmpv2_sys::mpv_command_async(mpv.ctx.as_ptr(), userdata, pointers.as_mut_ptr()) };
  if code < 0 {
    return Err(libmpv2::Error::Raw(code).into());
  }
  Ok(())
}

/// Runs an mpv command and waits for it, with arguments that are raw bytes (a file name need not be UTF-8).
pub(super) fn command_os(mpv: &Mpv, name: &str, args: &[&OsStr]) -> Result<()> {
  let mut strings = vec![CString::new(name).map_err(|_| libmpv2::Error::Null)?];
  for arg in args {
    strings.push(CString::new(arg.as_bytes()).map_err(|_| libmpv2::Error::Null)?);
  }
  let mut pointers: Vec<*const c_char> = strings.iter().map(|text| text.as_ptr()).collect();
  pointers.push(std::ptr::null());
  // SAFETY: the handle is valid, `pointers` is a NULL-terminated array of NUL-terminated strings that outlive
  // the call, and mpv copies the arguments before returning.
  let code = unsafe { libmpv2_sys::mpv_command(mpv.ctx.as_ptr(), pointers.as_mut_ptr()) };
  if code < 0 {
    return Err(libmpv2::Error::Raw(code).into());
  }
  Ok(())
}

/// A string property as raw bytes (mpv does not promise UTF-8 for file names); `None` when it is not available.
pub(super) fn property_bytes(mpv: &Mpv, name: &str) -> Option<Vec<u8>> {
  let name = CString::new(name).ok()?;
  // SAFETY: the handle and the name are valid; a non-NULL result is a NUL-terminated string owned by mpv, which is
  // copied and freed with `mpv_free` right here.
  unsafe {
    let value = libmpv2_sys::mpv_get_property_string(mpv.ctx.as_ptr(), name.as_ptr());
    if value.is_null() {
      return None;
    }
    let bytes = CStr::from_ptr(value).to_bytes().to_vec();
    libmpv2_sys::mpv_free(value.cast());
    Some(bytes)
  }
}

/// One raw frame from `screenshot-raw`: `stride` bytes per row, pixels in mpv's `format` (for example "rgba").
pub(super) struct RawFrame {
  pub width: usize,
  pub height: usize,
  pub stride: usize,
  pub format: String,
  pub data: Vec<u8>,
}

fn string_node(text: &CStr) -> libmpv2_sys::mpv_node {
  libmpv2_sys::mpv_node {
    u: libmpv2_sys::mpv_node__bindgen_ty_1 {
      string: text.as_ptr().cast_mut(),
    },
    format: libmpv2_sys::mpv_format_MPV_FORMAT_STRING,
  }
}

/// Takes a screenshot of the decoded video (after the video filters, without subtitles and OSD) as raw pixels.
/// Blocks until the core has produced it, so call it from a worker thread.
pub(super) fn screenshot_raw(mpv: &Mpv, format: &str) -> Result<RawFrame> {
  let format = CString::new(format).map_err(|_| libmpv2::Error::Null)?;
  let mut items = [
    string_node(c"screenshot-raw"),
    string_node(c"video"),
    string_node(&format),
  ];
  let mut list = libmpv2_sys::mpv_node_list {
    num: 3,
    values: items.as_mut_ptr(),
    keys: std::ptr::null_mut(),
  };
  let mut args = libmpv2_sys::mpv_node {
    u: libmpv2_sys::mpv_node__bindgen_ty_1 { list: &mut list },
    format: libmpv2_sys::mpv_format_MPV_FORMAT_NODE_ARRAY,
  };
  let mut result = mem::MaybeUninit::<libmpv2_sys::mpv_node>::uninit();
  // SAFETY: the handle is valid; `args` is a well-formed node array that outlives the call (mpv copies what it
  // needs and never writes to it); `result` is only read after the call reported success.
  let code =
    unsafe { libmpv2_sys::mpv_command_node(mpv.ctx.as_ptr(), &mut args, result.as_mut_ptr()) };
  if code < 0 {
    return Err(libmpv2::Error::Raw(code).into());
  }
  // SAFETY: success means mpv initialised `result`; it is freed exactly once, after the copy below.
  unsafe {
    let mut node = result.assume_init();
    let frame = read_frame(&node);
    libmpv2_sys::mpv_free_node_contents(&mut node);
    frame
  }
}

fn bad_frame() -> PlayerError {
  libmpv2::Error::Raw(libmpv2_sys::mpv_error_MPV_ERROR_PROPERTY_FORMAT).into()
}

/// Copies the `screenshot-raw` result map (w, h, stride, format, data) out of mpv's memory. Every field is checked
/// for its node format and for null pointers before it is read.
///
/// # Safety
/// `node` must be a node returned by mpv (or built like one) that has not been freed.
unsafe fn read_frame(node: &libmpv2_sys::mpv_node) -> Result<RawFrame> {
  if node.format != libmpv2_sys::mpv_format_MPV_FORMAT_NODE_MAP || node.u.list.is_null() {
    return Err(bad_frame());
  }
  let list = &*node.u.list;
  let count = usize::try_from(list.num).unwrap_or(0);
  if count > 0 && (list.keys.is_null() || list.values.is_null()) {
    return Err(bad_frame());
  }
  let mut frame = RawFrame {
    width: 0,
    height: 0,
    stride: 0,
    format: String::new(),
    data: Vec::new(),
  };
  for index in 0..count {
    let key = *list.keys.add(index);
    if !key.is_null() {
      read_field(
        &mut frame,
        CStr::from_ptr(key).to_bytes(),
        &*list.values.add(index),
      )?;
    }
  }
  check_frame(frame)
}

fn check_frame(frame: RawFrame) -> Result<RawFrame> {
  let needed = frame.stride.checked_mul(frame.height);
  if frame.width == 0 || frame.height == 0 || needed.is_none_or(|size| size > frame.data.len()) {
    return Err(bad_frame());
  }
  Ok(frame)
}

/// # Safety
/// `value` must be a live node of the map `read_frame` is reading.
unsafe fn read_field(
  frame: &mut RawFrame,
  key: &[u8],
  value: &libmpv2_sys::mpv_node,
) -> Result<()> {
  let number = match key {
    b"w" => Some(&mut frame.width),
    b"h" => Some(&mut frame.height),
    b"stride" => Some(&mut frame.stride),
    _ => None,
  };
  if let Some(number) = number {
    *number = int_of(value)?;
  } else if key == b"format" {
    frame.format = string_of(value)?;
  } else if key == b"data" {
    frame.data = bytes_of(value)?;
  }
  Ok(())
}

/// # Safety
/// `value` must be a live node.
unsafe fn int_of(value: &libmpv2_sys::mpv_node) -> Result<usize> {
  if value.format != libmpv2_sys::mpv_format_MPV_FORMAT_INT64 {
    return Err(bad_frame());
  }
  usize::try_from(value.u.int64).map_err(|_| bad_frame())
}

/// # Safety
/// `value` must be a live node.
unsafe fn string_of(value: &libmpv2_sys::mpv_node) -> Result<String> {
  if value.format != libmpv2_sys::mpv_format_MPV_FORMAT_STRING || value.u.string.is_null() {
    return Err(bad_frame());
  }
  Ok(
    CStr::from_ptr(value.u.string)
      .to_string_lossy()
      .into_owned(),
  )
}

/// # Safety
/// `value` must be a live node.
unsafe fn bytes_of(value: &libmpv2_sys::mpv_node) -> Result<Vec<u8>> {
  if value.format != libmpv2_sys::mpv_format_MPV_FORMAT_BYTE_ARRAY || value.u.ba.is_null() {
    return Err(bad_frame());
  }
  let bytes = &*value.u.ba;
  if bytes.data.is_null() {
    return if bytes.size == 0 {
      Ok(Vec::new())
    } else {
      Err(bad_frame())
    };
  }
  Ok(std::slice::from_raw_parts(bytes.data.cast::<u8>(), bytes.size).to_vec())
}

extern "C" {
  fn setpriority(which: c_int, who: u32, priority: c_int) -> c_int;
  fn gettid() -> c_int;
}

const PRIO_PROCESS: c_int = 0;

/// Makes the calling thread (not the process) nicer to the rest of the system; threads it creates afterwards
/// inherit the value. Returns whether the system accepted it (raising priority again is not allowed).
pub(super) fn set_thread_nice(nice: i32) -> bool {
  // SAFETY: plain system calls without pointers; `gettid` is the calling thread, so this affects only it.
  unsafe { setpriority(PRIO_PROCESS, gettid().unsigned_abs(), nice) == 0 }
}

#[cfg(test)]
mod frame_tests {
  use super::*;

  enum Value {
    Int(i64),
    Text(&'static str),
    Bytes(Vec<u8>),
    NullBytes(usize),
  }

  fn text_of(value: &Value) -> CString {
    match value {
      Value::Text(text) => CString::new(*text).expect("text"),
      _ => CString::default(),
    }
  }

  fn array_of(value: &Value) -> libmpv2_sys::mpv_byte_array {
    let (data, size) = match value {
      Value::Bytes(bytes) => (bytes.as_ptr().cast_mut().cast(), bytes.len()),
      Value::NullBytes(size) => (std::ptr::null_mut(), *size),
      _ => (std::ptr::null_mut(), 0),
    };
    libmpv2_sys::mpv_byte_array { data, size }
  }

  fn node_of(
    value: &Value,
    text: &CString,
    array: &mut libmpv2_sys::mpv_byte_array,
  ) -> libmpv2_sys::mpv_node {
    match value {
      Value::Int(number) => libmpv2_sys::mpv_node {
        u: libmpv2_sys::mpv_node__bindgen_ty_1 { int64: *number },
        format: libmpv2_sys::mpv_format_MPV_FORMAT_INT64,
      },
      Value::Text(_) => string_node(text),
      Value::Bytes(_) | Value::NullBytes(_) => libmpv2_sys::mpv_node {
        u: libmpv2_sys::mpv_node__bindgen_ty_1 { ba: array },
        format: libmpv2_sys::mpv_format_MPV_FORMAT_BYTE_ARRAY,
      },
    }
  }

  /// Builds a node map the way mpv would hand it out and runs `check` on it.
  fn with_map<T>(entries: &[(&str, Value)], check: impl FnOnce(&libmpv2_sys::mpv_node) -> T) -> T {
    let keys: Vec<CString> = entries
      .iter()
      .map(|(key, _)| CString::new(*key).expect("key"))
      .collect();
    let texts: Vec<CString> = entries.iter().map(|(_, value)| text_of(value)).collect();
    let mut arrays: Vec<libmpv2_sys::mpv_byte_array> =
      entries.iter().map(|(_, value)| array_of(value)).collect();
    let mut values: Vec<libmpv2_sys::mpv_node> = Vec::new();
    for (index, (_, value)) in entries.iter().enumerate() {
      values.push(node_of(value, &texts[index], &mut arrays[index]));
    }
    let mut key_pointers: Vec<*mut c_char> =
      keys.iter().map(|key| key.as_ptr().cast_mut()).collect();
    let mut list = libmpv2_sys::mpv_node_list {
      num: i32::try_from(entries.len()).expect("count"),
      values: values.as_mut_ptr(),
      keys: key_pointers.as_mut_ptr(),
    };
    let node = libmpv2_sys::mpv_node {
      u: libmpv2_sys::mpv_node__bindgen_ty_1 { list: &mut list },
      format: libmpv2_sys::mpv_format_MPV_FORMAT_NODE_MAP,
    };
    check(&node)
  }

  fn valid() -> Vec<(&'static str, Value)> {
    vec![
      ("w", Value::Int(2)),
      ("h", Value::Int(2)),
      ("stride", Value::Int(8)),
      ("format", Value::Text("rgba")),
      ("data", Value::Bytes(vec![7; 16])),
    ]
  }

  fn read(entries: &[(&str, Value)]) -> Result<RawFrame> {
    // SAFETY: the node was built by `with_map` and lives for the call.
    with_map(entries, |node| unsafe { read_frame(node) })
  }

  fn replaced(key: &str, value: Value) -> Vec<(&'static str, Value)> {
    let mut entries = valid();
    entries
      .iter_mut()
      .find(|entry| entry.0 == key)
      .expect("known key")
      .1 = value;
    entries
  }

  #[test]
  fn a_valid_map_is_copied() {
    let frame = read(&valid()).expect("frame");
    assert_eq!((frame.width, frame.height, frame.stride), (2, 2, 8));
    assert_eq!(frame.format, "rgba");
    assert_eq!(frame.data, vec![7; 16]);
  }

  #[test]
  fn truncated_data_is_refused() {
    assert!(read(&replaced("data", Value::Bytes(vec![0; 15]))).is_err());
  }

  #[test]
  fn data_with_a_null_pointer_is_refused() {
    assert!(read(&replaced("data", Value::NullBytes(16))).is_err());
  }

  #[test]
  fn zero_size_is_refused() {
    assert!(read(&replaced("h", Value::Int(0))).is_err());
    assert!(read(&replaced("w", Value::Int(0))).is_err());
  }

  #[test]
  fn negative_numbers_are_refused() {
    assert!(read(&replaced("stride", Value::Int(-8))).is_err());
  }

  #[test]
  fn fields_of_the_wrong_node_format_are_refused() {
    assert!(read(&replaced("w", Value::Text("2"))).is_err());
    assert!(read(&replaced("format", Value::Int(1))).is_err());
    assert!(read(&replaced("data", Value::Int(1))).is_err());
  }

  #[test]
  fn a_missing_field_is_refused() {
    let entries: Vec<_> = valid()
      .into_iter()
      .filter(|(key, _)| *key != "data")
      .collect();
    assert!(read(&entries).is_err());
  }

  #[test]
  fn overflowing_sizes_are_refused() {
    let mut entries = replaced("stride", Value::Int(i64::MAX));
    entries[1].1 = Value::Int(4);
    assert!(read(&entries).is_err());
  }

  #[test]
  fn a_node_that_is_not_a_map_is_refused() {
    let node = string_node(c"x");
    // SAFETY: a valid string node.
    assert!(unsafe { read_frame(&node) }.is_err());
  }

  #[test]
  fn lowering_the_priority_of_a_thread_works() {
    std::thread::spawn(|| assert!(set_thread_nice(5)))
      .join()
      .expect("thread");
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn gdk_display_types_map_to_their_native_kind() {
    assert_eq!(
      display_kind("GdkWaylandDisplay"),
      Some(DisplayKind::Wayland)
    );
    assert_eq!(display_kind("GdkX11Display"), Some(DisplayKind::X11));
    assert_eq!(display_kind("GdkBroadwayDisplay"), None);
    assert_eq!(display_kind(""), None);
  }
}
