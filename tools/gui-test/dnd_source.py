"""Drag source for dnd_scenario.py: a red window that drags what its arguments say (a stand-in for a file manager).
Usage: python3 -I dnd_source.py MODE PATH...   MODE: files (GdkFileList), text (text/plain URIs only), entry (a forged
BlockBuster row payload, the PATHs are the payload text). Development only."""
import sys

import gi
gi.require_version('Gtk', '4.0')
gi.require_version('Gdk', '4.0')
from gi.repository import Gdk, Gio, GObject, Gtk  # noqa: E402

mode, args = sys.argv[1], sys.argv[2:]


def new_text(text):
  return Gdk.ContentProvider.new_for_value(GObject.Value(str, text))


def provider(_source, _x, _y):
  if mode == 'files':
    files = Gdk.FileList.new_from_array([Gio.File.new_for_uri(path) if '://' in path else Gio.File.new_for_path(path) for path in args])
    return Gdk.ContentProvider.new_for_value(GObject.Value(Gdk.FileList, files))
  if mode == 'text':
    return new_text('\n'.join(Gio.File.new_for_path(path).get_uri() for path in args))
  return new_text(' '.join(args))


def on_activate(app):
  window = Gtk.ApplicationWindow(application=app, default_width=240, default_height=160)
  box = Gtk.Box(hexpand=True, vexpand=True)
  css = Gtk.CssProvider()
  css.load_from_string('box { background: #ff0000; }')
  box.get_style_context().add_provider(css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
  source = Gtk.DragSource(actions=Gdk.DragAction.COPY)
  source.connect('prepare', provider)
  source.connect('drag-begin', lambda *a: print('drag-begin', file=sys.stderr, flush=True))
  source.connect('drag-end', lambda s, d, deleted: print('drag-end', d.get_selected_action(), file=sys.stderr, flush=True))
  source.connect('drag-cancel', lambda s, d, reason: print('drag-cancel', reason, file=sys.stderr, flush=True) or False)
  box.add_controller(source)
  window.set_child(box)
  window.present()


app = Gtk.Application(application_id='test.dnd.source')
app.connect('activate', on_activate)
app.run([])
