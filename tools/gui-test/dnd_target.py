"""Drop target probe for dnd_scenario.py: a window whose DropTarget takes the same types as the player's playlist
panel, in the order given by the arguments (string, filelist, file), and prints the type of the value it receives.
Development only."""
import sys

import gi
gi.require_version('Gtk', '4.0')
gi.require_version('Gdk', '4.0')
from gi.repository import Gdk, Gio, GObject, Gtk  # noqa: E402

TYPES = {'string': str, 'filelist': Gdk.FileList, 'file': Gio.File}
order = [TYPES[name] for name in sys.argv[1:]]


def on_drop(_target, value, _x, _y):
  print('drop value type', value.g_type_name if hasattr(value, 'g_type_name') else type(value), repr(value)[:80],
        file=sys.stderr, flush=True)
  return True


def on_activate(app):
  window = Gtk.ApplicationWindow(application=app, default_width=300, default_height=200)
  box = Gtk.Box(hexpand=True, vexpand=True)
  css = Gtk.CssProvider()
  css.load_from_string('box { background: #00ff00; }')
  box.get_style_context().add_provider(css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
  target = Gtk.DropTarget(actions=Gdk.DragAction.COPY)
  target.set_gtypes(order)
  target.connect('drop', on_drop)
  box.add_controller(target)
  window.set_child(box)
  window.present()


app = Gtk.Application(application_id='test.dnd.target')
app.connect('activate', on_activate)
app.run([])
