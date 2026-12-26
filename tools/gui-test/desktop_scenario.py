"""T-28/T-29/T-30 scenario: a second start hands its file to the running window (AC-9.3), MPRIS controls and reports
the player (AC-9.5), and the idle inhibit is taken while playing and released on pause (AC-9.4; a fake
org.freedesktop.ScreenSaver records Inhibit and Uninhibit). Uses the debug log lines "playing <path>".

Run: tools/gui-test.sh tools/gui-test/desktop_scenario.py [screenshot dir]
"""
import os
import subprocess
import sys
import tempfile
import threading
import time

import gi
gi.require_version('Gio', '2.0')
from gi.repository import Gio, GLib  # noqa: E402

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import Session  # noqa: E402

SHOTS = os.environ['BB_SHOTS']
results = []
START = time.time()
LOG = []
INHIBITS = []  # 'inhibit' and 'uninhibit' in order
MPRIS = 'org.mpris.MediaPlayer2.io.github.wyrmaster.BlockBuster'

SESSION_XML = '''<node><interface name="org.freedesktop.ScreenSaver">
<method name="Inhibit"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="u" direction="out"/></method>
<method name="UnInhibit"><arg type="u" direction="in"/></method>
</interface></node>'''


def check(name, ok, detail=''):
  results.append(ok)
  print(f'[{time.time() - START:6.1f}s] ' + ('PASS ' if ok else 'FAIL ') + name + (f'  ({detail})' if detail else ''), flush=True)


def played():
  return [os.path.basename(line.split('playing ')[1].strip()) for line in LOG if 'playing ' in line]


def eventually(condition, timeout=10.0):
  end = time.time() + timeout
  while True:
    result = condition()
    if result or time.time() >= end:
      return result
    time.sleep(0.3)


def make_clip(path, seconds):
  subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'lavfi', '-i', f'color=c=black:s=320x180:r=10:d={seconds}',
                  '-f', 'lavfi', '-i', f'sine=f=440:d={seconds}', '-shortest', '-c:v', 'libx264', '-preset', 'ultrafast',
                  '-pix_fmt', 'yuv420p', '-c:a', 'aac', path], check=True)


def fake_session_manager():
  """Owns org.freedesktop.ScreenSaver on its own thread's main context so the app's inhibit calls are recorded."""
  def run():
    context = GLib.MainContext.new()
    context.push_thread_default()

    def on_call(_c, _s, _p, _i, method, params, invocation):
      INHIBITS.append(method.lower())
      invocation.return_value(GLib.Variant('(u)', (7,)) if method == 'Inhibit' else None)

    def on_bus(connection, _name):
      connection.register_object('/org/freedesktop/ScreenSaver', Gio.DBusNodeInfo.new_for_xml(SESSION_XML).interfaces[0], on_call, None, None)

    Gio.bus_own_name(Gio.BusType.SESSION, 'org.freedesktop.ScreenSaver', Gio.BusNameOwnerFlags.NONE, on_bus, None, None)
    GLib.MainLoop(context).run()
  threading.Thread(target=run, daemon=True).start()


def get(name):
  bus = Gio.bus_get_sync(Gio.BusType.SESSION)
  reply = bus.call_sync(MPRIS, '/org/mpris/MediaPlayer2', 'org.freedesktop.DBus.Properties', 'Get',
                        GLib.Variant('(ss)', ('org.mpris.MediaPlayer2.Player', name)), None, Gio.DBusCallFlags.NONE, 3000, None)
  return reply.unpack()[0]


def call(method, args=None):
  bus = Gio.bus_get_sync(Gio.BusType.SESSION)
  bus.call_sync(MPRIS, '/org/mpris/MediaPlayer2', 'org.mpris.MediaPlayer2.Player', method, args, None, Gio.DBusCallFlags.NONE, 3000, None)


def run(clips, env):
  a, b, c = clips
  check('command line file plays', eventually(lambda: played()[:1] == ['a.mp4'], 20), str(played()))
  subprocess.run([os.environ['BB_BINARY'], b, c], env=env, timeout=20)
  check('second start hands its file to the running window', eventually(lambda: played()[-1:] == ['b.mp4']), str(played()))
  check('inhibit taken while playing', eventually(lambda: INHIBITS[:1] == ['inhibit'], 5), str(INHIBITS))
  check('mpris name is on the bus', eventually(lambda: bool(Gio.bus_get_sync(Gio.BusType.SESSION).call_sync(
    'org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'NameHasOwner', GLib.Variant('(s)', (MPRIS,)),
    None, Gio.DBusCallFlags.NONE, 3000, None).unpack()[0]), 5))
  check('PlaybackStatus is Playing', eventually(lambda: get('PlaybackStatus') == 'Playing'), get('PlaybackStatus'))
  metadata = get('Metadata')
  check('Metadata has title url and length', metadata.get('xesam:url', '').endswith('b.mp4') and metadata.get('mpris:length', 0) > 30_000_000, str(metadata))
  changes = []
  Gio.bus_get_sync(Gio.BusType.SESSION).signal_subscribe(MPRIS, 'org.freedesktop.DBus.Properties', 'PropertiesChanged', '/org/mpris/MediaPlayer2',
                                                         None, Gio.DBusSignalFlags.NONE, lambda *a: changes.append(a[5].unpack()))
  call('Pause')
  ctx = GLib.MainContext.default()
  check('PropertiesChanged reports PlaybackStatus Paused', eventually(lambda: ctx.iteration(False) or any(
    c[1].get('PlaybackStatus') == 'Paused' for c in changes), 5), str(changes))
  check('Pause pauses', eventually(lambda: get('PlaybackStatus') == 'Paused'), get('PlaybackStatus'))
  check('inhibit released on pause', eventually(lambda: INHIBITS[-1:] == ['uninhibit'], 5), str(INHIBITS))
  call('PlayPause')
  check('PlayPause resumes', eventually(lambda: get('PlaybackStatus') == 'Playing'), get('PlaybackStatus'))
  check('inhibit taken again on resume', eventually(lambda: INHIBITS[-1:] == ['inhibit'], 5), str(INHIBITS))
  call('SetPosition', GLib.Variant('(ox)', ('/org/mpris/MediaPlayer2/Track/1', 20_000_000)))
  check('SetPosition seeks', eventually(lambda: 19_000_000 <= get('Position') <= 25_000_000), str(get('Position')))
  call('Seek', GLib.Variant('(x)', (5_000_000,)))
  check('Seek moves relative', eventually(lambda: get('Position') >= 24_000_000), str(get('Position')))
  bus = Gio.bus_get_sync(Gio.BusType.SESSION)
  bus.call_sync(MPRIS, '/org/mpris/MediaPlayer2', 'org.freedesktop.DBus.Properties', 'Set',
                GLib.Variant('(ssv)', ('org.mpris.MediaPlayer2.Player', 'Volume', GLib.Variant('d', 0.4))), None, Gio.DBusCallFlags.NONE, 3000, None)
  check('Volume can be set', eventually(lambda: abs(get('Volume') - 0.4) < 0.01), str(get('Volume')))
  call('Next')
  check('Next plays the following item', eventually(lambda: played()[-1:] == ['c.mp4']), str(played()))
  call('Previous')
  check('Previous plays the item before', eventually(lambda: played()[-1:] == ['b.mp4']), str(played()))


def main():
  folder = tempfile.mkdtemp(prefix='bb-desk-', dir=os.environ.get('TMPDIR', '/tmp'))
  clips = [os.path.join(folder, n) for n in ('a.mp4', 'b.mp4', 'c.mp4')]
  for clip in clips:
    make_clip(clip, 60)
  fake_session_manager()
  s = Session(SHOTS)
  data = tempfile.mkdtemp(prefix='bb-data-')
  env = dict(os.environ, GTK_A11Y='none', G_MESSAGES_DEBUG='blockbuster', GDK_DEBUG='no-portals', XDG_DATA_HOME=data, XDG_CONFIG_HOME=data)
  app = subprocess.Popen([os.environ['BB_BINARY'], clips[0]], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
  threading.Thread(target=lambda: [LOG.append(line) for line in app.stdout], daemon=True).start()
  try:
    run(clips, env)
  finally:
    print(''.join(l for l in LOG if 'DEBUG' not in l)[-1500:], flush=True)
    app.terminate()
    s.close()
  failed = results.count(False)
  print(f'{len(results) - failed} passed, {failed} failed; screenshots in {SHOTS}', flush=True)
  sys.exit(1 if failed else 0)


main()
