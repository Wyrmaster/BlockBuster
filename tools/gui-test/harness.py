"""Input injection and screenshots for a private headless mutter session (development only).

Input goes through org.gnome.Mutter.RemoteDesktop, frames through org.gnome.Mutter.ScreenCast (PipeWire) and are
saved by gst-launch-1.0. Run it only inside tools/gui-test.sh, which sets up the private session.
"""
import os
import subprocess
import time

import gi

gi.require_version('Gio', '2.0')
from gi.repository import Gio, GLib  # noqa: E402

BTN_LEFT = 0x110
KEYSYMS = {
  'space': 0x20, 'Return': 0xFF0D, 'Escape': 0xFF1B, 'Left': 0xFF51, 'Up': 0xFF52, 'Right': 0xFF53, 'Down': 0xFF54,
  'Shift_L': 0xFFE1, 'Control_L': 0xFFE3, 'Home': 0xFF50, 'End': 0xFF57,
}


# evdev key codes: layout independent, used for the named keys (keysyms only for single characters)
KEYCODES = {
  'space': 57, 'Return': 28, 'Escape': 1, 'Left': 105, 'Up': 103, 'Right': 106, 'Down': 108, 'Shift_L': 42,
  'Control_L': 29, 'Home': 102, 'End': 107,
}


def keysym(name):
  return KEYSYMS.get(name) or ord(name)


def _press(session, name, down):
  if name in KEYCODES:
    session._rd('NotifyKeyboardKeycode', GLib.Variant('(ub)', (KEYCODES[name], down)))
  else:
    session._rd('NotifyKeyboardKeysym', GLib.Variant('(ub)', (keysym(name), down)))


class Session:
  """One RemoteDesktop session linked with one ScreenCast monitor stream."""

  def __init__(self, shots_dir):
    self.shots_dir = shots_dir
    os.makedirs(shots_dir, exist_ok=True)
    self.bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    self.rd_path = self._call('RemoteDesktop', '/org/gnome/Mutter/RemoteDesktop', 'CreateSession', None)[0]
    session_id = self._get('RemoteDesktop', self.rd_path, 'org.gnome.Mutter.RemoteDesktop.Session', 'SessionId')
    sc_path = self._call('ScreenCast', '/org/gnome/Mutter/ScreenCast', 'CreateSession',
                         GLib.Variant('(a{sv})', ({'remote-desktop-session-id': GLib.Variant('s', session_id)},)))[0]
    self.stream_path = self._call('ScreenCast', sc_path, 'RecordMonitor',
                                  GLib.Variant('(sa{sv})', ('Meta-0', {'cursor-mode': GLib.Variant('u', 1)})), iface='org.gnome.Mutter.ScreenCast.Session')[0]
    self.node = None
    loop = GLib.MainLoop()

    def on_added(_c, _s, _p, _i, _sig, params):
      self.node = params[0]
      loop.quit()

    self.bus.signal_subscribe('org.gnome.Mutter.ScreenCast', 'org.gnome.Mutter.ScreenCast.Stream', 'PipeWireStreamAdded',
                              self.stream_path, None, Gio.DBusSignalFlags.NONE, on_added)
    GLib.timeout_add_seconds(10, loop.quit)
    self._call('RemoteDesktop', self.rd_path, 'Start', None, iface='org.gnome.Mutter.RemoteDesktop.Session')
    loop.run()
    if self.node is None:
      raise RuntimeError('no PipeWire node from mutter')

  # -- D-Bus plumbing
  def _call(self, name, path, method, args, iface=None):
    iface = iface or 'org.gnome.Mutter.' + name
    reply = self.bus.call_sync('org.gnome.Mutter.' + name, path, iface, method, args, None, Gio.DBusCallFlags.NONE, 10000)
    return reply.unpack()

  def _get(self, name, path, iface, prop):
    reply = self.bus.call_sync('org.gnome.Mutter.' + name, path, 'org.freedesktop.DBus.Properties', 'Get',
                               GLib.Variant('(ss)', (iface, prop)), None, Gio.DBusCallFlags.NONE, 10000)
    return reply.unpack()[0]

  def _rd(self, method, args):
    self._call('RemoteDesktop', self.rd_path, method, args, iface='org.gnome.Mutter.RemoteDesktop.Session')

  # -- input
  def key(self, name, hold=0.05):
    _press(self, name, True)
    time.sleep(hold)
    _press(self, name, False)
    time.sleep(0.15)

  def key_chord(self, modifier, name):
    _press(self, modifier, True)
    self.key(name)
    _press(self, modifier, False)

  def move(self, x, y):
    self._rd('NotifyPointerMotionAbsolute', GLib.Variant('(sdd)', (self.stream_path, float(x), float(y))))
    time.sleep(0.1)

  def move_by(self, dx, dy):
    self._rd('NotifyPointerMotionRelative', GLib.Variant('(dd)', (float(dx), float(dy))))
    time.sleep(0.1)

  def button(self, down, button=BTN_LEFT):
    self._rd('NotifyPointerButton', GLib.Variant('(ib)', (button, down)))

  def click(self, x=None, y=None, count=1, gap=0.08):
    if x is not None:
      self.move(x, y)
    for _ in range(count):
      self.button(True)
      time.sleep(0.04)
      self.button(False)
      time.sleep(gap)

  def drag(self, x0, y0, x1, y1, steps=10):
    self.move(x0, y0)
    self.button(True)
    for i in range(1, steps + 1):
      self.move(x0 + (x1 - x0) * i / steps, y0 + (y1 - y0) * i / steps)
    self.button(False)

  def wheel(self, steps):
    """Positive steps scroll down (wheel towards the user)."""
    self._rd('NotifyPointerAxisDiscrete', GLib.Variant('(ui)', (0, steps)))
    time.sleep(0.15)

  # -- screenshots
  def shot(self, name):
    """Saves a PNG of the whole monitor and returns its path; returns a PIL image through shot_image()."""
    path = os.path.join(self.shots_dir, name + '.png')
    subprocess.run(
      ['gst-launch-1.0', '-q', 'pipewiresrc', f'path={self.node}', 'num-buffers=1', 'keepalive-time=200', '!',
       'video/x-raw,format=BGRx', '!', 'videoconvert', '!', 'pngenc', '!', 'filesink', f'location={path}'],
      check=True, timeout=20)
    return path

  def image(self, name='_tmp'):
    from PIL import Image
    return Image.open(self.shot(name)).convert('RGB')

  def close(self):
    try:
      self._call('RemoteDesktop', self.rd_path, 'Stop', None, iface='org.gnome.Mutter.RemoteDesktop.Session')
    except GLib.Error:
      pass
