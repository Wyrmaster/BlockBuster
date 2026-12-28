"""Shared helpers of the FR-4/FR-12/FR-13/FR-16 scenarios (buttons, shortcuts, folder, trackkeys): app start with a
private data/config dir and a debug log, checks, screenshots, window geometry. Run only inside tools/gui-test.sh."""
import json
import os
import subprocess
import sys
import tempfile
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harness  # noqa: E402
from harness import Session  # noqa: E402

# more keys than the harness knows (evdev codes)
harness.KEYCODES.update({'BackSpace': 14, 'Tab': 15, 'Delete': 111, 'Alt_L': 56, 'Super_L': 125, 'F6': 64, 'F1': 59,
                         'F11': 87, 'comma': 51, 'Shift_R': 54, 'Control_R': 97, 'Page_Up': 104, 'Page_Down': 109, 'F4': 62})
harness.KEYSYMS.update({'BackSpace': 0xFF08, 'Tab': 0xFF09})

SHOTS = os.environ['BB_SHOTS']
MEDIA = os.path.expanduser('~/.cache/bb-tester-new')
START = time.time()
results = []


def check(name, ok, detail=''):
  results.append(bool(ok))
  print(f'[{time.time() - START:6.1f}s] ' + ('PASS ' if ok else 'FAIL ') + name + (f'  ({detail})' if detail else ''), flush=True)
  return ok


def eventually(condition, timeout=8.0, step=0.25):
  end = time.time() + timeout
  while True:
    result = condition()
    if result or time.time() >= end:
      return result
    time.sleep(step)


def finish():
  failed = results.count(False)
  print(f'{len(results) - failed} passed, {failed} failed; screenshots in {SHOTS}', flush=True)
  sys.exit(1 if failed else 0)


def press(s, *names):
  """Chord: modifiers first, last name is the key."""
  *mods, last = names
  for m in mods:
    harness._press(s, m, True)
  s.key(last)
  for m in reversed(mods):
    harness._press(s, m, False)
  time.sleep(0.1)


class App:
  """The player under test, with its own data and config dir (so resume, config and window state are private)."""

  def __init__(self, tag, width=1000, height=640, config=None, extra_env=None):
    self.home = tempfile.mkdtemp(prefix=f'bb-{tag}-', dir=os.environ.get('TMPDIR', '/tmp'))
    self.config_dir = os.path.join(self.home, 'config', 'blockbuster')
    self.data_dir = os.path.join(self.home, 'data')
    os.makedirs(self.config_dir, exist_ok=True)
    os.makedirs(self.data_dir, exist_ok=True)
    self.set_window(width, height)
    if config is not None:
      self.write_config(config)
    self.log = []
    self.proc = None
    self.extra_env = extra_env or {}
    self.width, self.height = width, height

  def set_window(self, width, height):
    self.width, self.height = width, height
    with open(os.path.join(self.config_dir, 'window.json'), 'w') as out:
      json.dump({'width': width, 'height': height, 'maximized': False}, out)

  def write_config(self, config):
    with open(os.path.join(self.config_dir, 'config.json'), 'w') as out:
      out.write(config if isinstance(config, str) else json.dumps(config))

  def read_config(self):
    try:
      with open(os.path.join(self.config_dir, 'config.json')) as src:
        return json.load(src)
    except (OSError, ValueError):
      return None

  def start(self, *args):
    env = dict(os.environ, GTK_A11Y='none', G_MESSAGES_DEBUG='blockbuster', GDK_DEBUG='no-portals',
               XDG_DATA_HOME=self.data_dir, XDG_CONFIG_HOME=os.path.join(self.home, 'config'), **self.extra_env)
    self.proc = subprocess.Popen([os.environ['BB_BINARY'], *map(str, args)], env=env, stdout=subprocess.PIPE,
                                 stderr=subprocess.STDOUT, text=True, errors='replace')
    proc = self.proc
    threading.Thread(target=lambda: [self.log.append(line) for line in proc.stdout], daemon=True).start()
    return self

  def env(self):
    return dict(os.environ, GTK_A11Y='none', G_MESSAGES_DEBUG='blockbuster', GDK_DEBUG='no-portals',
                XDG_DATA_HOME=self.data_dir, XDG_CONFIG_HOME=os.path.join(self.home, 'config'), **self.extra_env)

  def handover(self, *args):
    """A second start: hands the paths over to the running window and exits."""
    return subprocess.run([os.environ['BB_BINARY'], *map(str, args)], env=self.env(), timeout=30,
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

  def alive(self):
    return self.proc is not None and self.proc.poll() is None

  def stop(self):
    if self.proc and self.proc.poll() is None:
      self.proc.terminate()
      try:
        self.proc.wait(10)
      except subprocess.TimeoutExpired:
        self.proc.kill()
    time.sleep(2.5)  # single instance: the next start must not hand off to this one

  def played(self):
    return [os.path.basename(line.split('playing ')[1].strip()) for line in self.log if 'playing ' in line]

  def count(self, text):
    return sum(1 for line in self.log if text in line)

  def resume(self):
    """The resume entries by file name."""
    out = {}
    for root, _, files in os.walk(self.data_dir):
      for name in files:
        if name.startswith('resume') and name.endswith('.json'):
          try:
            with open(os.path.join(root, name)) as src:
              data = json.load(src)
          except (OSError, ValueError):
            continue
          entries = data.get('entries', data) if isinstance(data, dict) else data
          for entry in entries if isinstance(entries, list) else []:
            out[os.path.basename(entry.get('path', ''))] = entry
    return out

  def tail(self, n=1500):
    return ''.join(l for l in self.log if 'DEBUG' not in l)[-n:]


def window_box(s):
  """(left, top, right, bottom) of the app window on the 1920x1080 monitor, found as non-desktop pixels."""
  def desktop(p):
    return p[2] > p[0] + 25
  for _ in range(40):
    px = s.image().load()
    row = [x for x in range(1920) if not desktop(px[x, 540])]
    col = [y for y in range(1080) if not desktop(px[960, y])]
    if row and col:
      return row[0], col[0], row[-1], col[-1]
    time.sleep(0.25)
  raise RuntimeError('no app window on the monitor')


def stable_box(s):
  """`window_box` once two measurements in a row agree: right after the window opens mutter still animates it, and
  a box taken then puts clicks beside the buttons."""
  last = window_box(s)
  for _ in range(40):
    time.sleep(0.15)
    box = window_box(s)
    if box == last:
      return box
    last = box
  return last


def wake(s):
  s.move(960, 500)
  s.move(975, 515)
  time.sleep(0.3)


# -- MPRIS (the private session bus): playback status, position, can-go flags
def _gio():
  import gi
  gi.require_version('Gio', '2.0')
  from gi.repository import Gio, GLib
  return Gio, GLib


def mpris_name():
  Gio, GLib = _gio()
  bus = Gio.bus_get_sync(Gio.BusType.SESSION)
  names = bus.call_sync('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'ListNames', None,
                        None, Gio.DBusCallFlags.NONE, 3000).unpack()[0]
  found = [n for n in names if n.startswith('org.mpris.MediaPlayer2.')]
  return found[0] if found else None


def mpris(prop=None, method=None, args=None):
  Gio, GLib = _gio()
  bus = Gio.bus_get_sync(Gio.BusType.SESSION)
  name = mpris_name()
  if not name:
    return None
  try:
    if method:
      return bus.call_sync(name, '/org/mpris/MediaPlayer2', 'org.mpris.MediaPlayer2.Player', method, args, None,
                           Gio.DBusCallFlags.NONE, 3000).unpack()
    return bus.call_sync(name, '/org/mpris/MediaPlayer2', 'org.freedesktop.DBus.Properties', 'Get',
                         GLib.Variant('(ss)', ('org.mpris.MediaPlayer2.Player', prop)), None,
                         Gio.DBusCallFlags.NONE, 3000).unpack()[0]
  except GLib.Error as error:
    return f'ERR {error.message}'


def status():
  return mpris('PlaybackStatus')


def position():
  p = mpris('Position')
  return p / 1e6 if isinstance(p, int) else None


# -- preferences dialog (1000x640 window: the dialog is 640x600 at (640,240) on the monitor)
ROW0, ROW_STEP = 376, 55          # first row of the shortcuts page (Play or pause), then Faster, Slower, ...
ROW = {'pause': 376, 'faster': 431, 'slower': 486, 'normal': 541, 'frame_next': 596, 'frame_prev': 651, 'stop': 706}
X_TITLE, X_REMOVE_LAST, X_ADD, X_RESET = 760, 1109, 1152, 1194


def brightness(s, x, y, img=None):
  p = (img or s.image()).getpixel((x, y))
  return sum(p[:3]) / 3


def prefs_open(s):
  """The preferences dialog corners: background (250,250,251), or (215,215,217) while a modal dialog dims it; the clip's
  white (255) and black tiles differ."""
  img = s.image()
  return all(img.getpixel(p)[:3] in ((250, 250, 251), (249, 249, 250), (251, 251, 252), (215, 215, 217))
             for p in ((650, 830), (1270, 830), (660, 250)))


def dimmed(s):
  """A modal (capture or question) dialog is open over the preferences: the page behind is greyed."""
  b = brightness(s, 700, 500)
  return 150 < b < 236


def error_text(s):
  """Red pixels of the error label of the capture dialog."""
  img = s.image()
  px = img.load()
  return sum(1 for x in range(800, 1120, 2) for y in range(420, 600, 2) if px[x, y][0] > 150 and px[x, y][1] < 100 and px[x, y][2] < 100)


def open_prefs(s, box, page=1):
  wake(s)
  s.click(box[0] + 862, box[1] + 22)
  time.sleep(0.8)
  s.click(box[0] + 842, box[1] + 137)
  time.sleep(1.2)
  if page:
    s.click(box[0] + 588, box[1] + 42)
    time.sleep(0.8)


def close_prefs(s):
  s.click(1257, 263)
  time.sleep(0.6)


def rate():
  return mpris('Rate')


def focus(s, box):
  """Clicks the empty header (window focus) and sends a lone Shift: the very first key after a start is lost."""
  s.click(box[0] + 100, box[1] + 22)
  time.sleep(0.3)
  s.key('Shift_L')
  time.sleep(0.2)
