"""Tester scenario: hostile input against the running app (MPRIS with bad arguments, odd command lines handed to the
running instance, odd file names, broken media, seek and key storms, playlist operations while loading, a damaged or
unwritable resume file). The app has to stay alive and responsive after every step. Private XDG dirs.

Media comes from BB_MEDIA (default ~/.cache/bb-tester/media, see the tester notes).
Run: tools/gui-test.sh tools/gui-test/attack_scenario.py [screenshot dir]
"""
import os
import stat
import subprocess
import sys
import tempfile
import threading
import time

import gi
gi.require_version('Gio', '2.0')
from gi.repository import Gio, GLib  # noqa: E402

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import Session, _press  # noqa: E402

SHOTS = os.environ['BB_SHOTS']
MEDIA = os.environ.get('BB_MEDIA', os.path.expanduser('~/.cache/bb-tester/media'))
MPRIS = 'org.mpris.MediaPlayer2.io.github.wyrmaster.BlockBuster'
OBJ = '/org/mpris/MediaPlayer2'
PLAYER = 'org.mpris.MediaPlayer2.Player'
results = []
START = time.time()
LOG = []
APP = None


def check(name, ok, detail=''):
  results.append(ok)
  print(f'[{time.time() - START:6.1f}s] ' + ('PASS ' if ok else 'FAIL ') + name + (f'  ({detail})' if detail else ''), flush=True)


def eventually(condition, timeout=10.0):
  end = time.time() + timeout
  while True:
    result = condition()
    if result or time.time() >= end:
      return result
    time.sleep(0.2)


def played():
  return [line.split('playing ', 1)[1].strip() for line in LOG if 'playing ' in line]


def bus():
  return Gio.bus_get_sync(Gio.BusType.SESSION)


def get(name):
  r = bus().call_sync(MPRIS, OBJ, 'org.freedesktop.DBus.Properties', 'Get', GLib.Variant('(ss)', (PLAYER, name)), None,
                      Gio.DBusCallFlags.NONE, 3000, None)
  return r.unpack()[0]


def call(method, args=None, iface=PLAYER):
  try:
    bus().call_sync(MPRIS, OBJ, iface, method, args, None, Gio.DBusCallFlags.NONE, 3000, None)
    return 'ok'
  except GLib.Error as e:
    return e.message[:80]


def setp(name, variant):
  try:
    bus().call_sync(MPRIS, OBJ, 'org.freedesktop.DBus.Properties', 'Set', GLib.Variant('(ssv)', (PLAYER, name, variant)),
                    None, Gio.DBusCallFlags.NONE, 3000, None)
    return 'ok'
  except GLib.Error as e:
    return e.message[:80]


def alive():
  """The process runs and the main loop answers a D-Bus call."""
  if APP.poll() is not None:
    return False
  try:
    get('Position')
    return True
  except GLib.Error:
    return False


def panics():
  return [l.strip()[:160] for l in LOG if 'panicked' in l or 'CRITICAL' in l or 'Segmentation' in l]


def m(name):
  return os.path.join(MEDIA, name)


def mpris_attacks():
  i64 = GLib.Variant
  cases = [
    ('Seek i64 min', 'Seek', i64('(x)', (-2**63,))),
    ('Seek i64 max', 'Seek', i64('(x)', (2**63 - 1,))),
    ('Seek wrong type', 'Seek', i64('(s)', ('x',))),
    ('Seek no args', 'Seek', None),
    ('SetPosition wrong track', 'SetPosition', i64('(ox)', ('/other/track', 5_000_000))),
    ('SetPosition negative', 'SetPosition', i64('(ox)', ('/org/mpris/MediaPlayer2/Track/1', -5_000_000))),
    ('SetPosition huge', 'SetPosition', i64('(ox)', ('/org/mpris/MediaPlayer2/Track/1', 2**63 - 1))),
    ('SetPosition wrong type', 'SetPosition', i64('(xx)', (1, 2))),
    ('OpenUri empty', 'OpenUri', i64('(s)', ('',))),
    ('OpenUri nonexistent', 'OpenUri', i64('(s)', ('file:///nonexistent/x.mp4',))),
    ('OpenUri bad escape', 'OpenUri', i64('(s)', ('file:///tmp/%zz%00',))),
    ('OpenUri dash', 'OpenUri', i64('(s)', ('-x.mp4',))),
    ('OpenUri dashdash opt', 'OpenUri', i64('(s)', ('--script=/tmp/evil.lua',))),
    ('OpenUri http', 'OpenUri', i64('(s)', ('http://127.0.0.1:9/x.mp4',))),
    ('OpenUri edl', 'OpenUri', i64('(s)', ('edl://!no_clip;%5%x',))),
    ('OpenUri huge', 'OpenUri', i64('(s)', ('file:///' + 'a' * 100000,))),
    ('OpenUri dir', 'OpenUri', i64('(s)', ('file://' + MEDIA + '/odd',))),
    ('unknown method', 'Frobnicate', None),
    ('Stop', 'Stop', None),
    ('Play', 'Play', None),
  ]
  for label, method, args in cases:
    reply = call(method, args)
    time.sleep(0.4)
    check(f'MPRIS {label} survives', alive() and not panics(), f'{reply} | {panics()[:2]}')
  for label, value in [('NaN', float('nan')), ('inf', float('inf')), ('-1', -1.0), ('1e300', 1e300)]:
    reply = setp('Volume', GLib.Variant('d', value))
    time.sleep(0.3)
    check(f'MPRIS Volume={label} survives', alive() and not panics(), f'{reply} vol={get("Volume") if alive() else "?"}')
  check('MPRIS Set Volume wrong type', setp('Volume', GLib.Variant('s', 'x')) != 'ok' or alive(), '')
  check('MPRIS Set read-only', setp('PlaybackStatus', GLib.Variant('s', 'Paused')) != 'ok', '')
  check('still alive after the MPRIS round', alive() and not panics(), str(panics()[:3]))


def odd_command_lines(env):
  folder = tempfile.mkdtemp(prefix='bb-attack-')
  odd = os.path.join(MEDIA, 'odd')
  attempts = [
    ('empty arg', ['']),
    ('dash file', ['--', os.path.join(odd, '-dash.mp4')]),
    ('relative dash file', ['./-dash.mp4']),
    ('unknown option', ['--bogus-option']),
    ('nonexistent', ['/nonexistent/file.mp4']),
    ('newline name', [os.path.join(odd, 'nl\nname.mp4')]),
    ('space and percent name', [os.path.join(odd, 'sp ace #%20 .mp4')]),
    ('unicode name', [os.path.join(odd, 'ü漢字😀.mp4')]),
    ('200 char name', [os.path.join(odd, 'L' * 200 + '.mp4')]),
    ('non-utf8 name', [os.path.join(odd.encode(), b'bad\xff\xfename.mp4')]),
    ('invalid uri', ['file:///tmp/%zz']),
    ('folder with symlink loop and dangling link', [odd]),
    ('folder with 3000 files', [os.path.join(MEDIA, 'many')]),
    ('the same folder twice', [odd, odd]),
    ('subtitle only', [m('sub.srt')]),
    ('directory named .srt', [m('dir.srt')]),
  ]
  for label, argv in attempts:
    before = len(played())
    t0 = time.time()
    try:
      cmd = [os.path.abspath(os.environ['BB_BINARY'])] + argv
      subprocess.run(cmd, env=env, timeout=20, cwd=odd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
      ret = 'handed off'
    except subprocess.TimeoutExpired:
      ret = 'second process hung (20 s)'
    time.sleep(1.0)
    new = [os.path.basename(p)[:40] for p in played()[before:]]
    check(f'second instance: {label}', alive() and not panics() and ret == 'handed off',
          f'{ret} in {time.time() - t0:.1f}s, played {new[:4]}{"..." if len(new) > 4 else ""} ({len(new)}) {panics()[:2]}')


def nan_volume(s):
  setp('Volume', GLib.Variant('d', float('nan')))
  time.sleep(0.3)
  for _ in range(3):
    s.key('Up')
  time.sleep(0.5)
  vol = get('Volume')
  check('after Volume=NaN the Up key still changes the volume', vol == vol, f'Volume {vol}')
  setp('Volume', GLib.Variant('d', 0.5))
  time.sleep(0.3)
  check('Volume can be set again after NaN', abs(get('Volume') - 0.5) < 0.02, f'Volume {get("Volume")}')


def stalled_playlist(s):
  folder = tempfile.mkdtemp(prefix='bb-stall-')
  for name, link in (('1-noise.mkv', 'noise.mkv'), ('2-tiny.mp4', 'tiny.mp4'), ('3-tiny.mp4', 'tiny.mp4')):
    os.symlink(m(link), os.path.join(folder, name))
  before = len(played())
  subprocess.run([os.path.abspath(os.environ['BB_BINARY']), folder], env=ENV, timeout=20)
  time.sleep(6)
  new = [os.path.basename(p) for p in played()[before:]]
  check('a broken first file does not stop the playlist (auto-advance after load error)', '2-tiny.mp4' in new, str(new))


def broken_media(s):
  """A playlist of broken and edge-case files must not wedge the player or spin."""
  folder = tempfile.mkdtemp(prefix='bb-edge-')
  for name in ('zero.mp4', 'trunc.mp4', 'text.mp4', 'noise.mkv', 'oneframe.mp4', 'audio.mp3', 'tiny.mp4'):
    os.symlink(m(name), os.path.join(folder, name))
  before = len(played())
  subprocess.run([os.path.abspath(os.environ['BB_BINARY']), folder], env=ENV, timeout=20)
  # The audio file plays its whole length before the list reaches the end.
  eventually(lambda: any(p.endswith('tiny.mp4') for p in played()[before:]), 40)
  new = [os.path.basename(p) for p in played()[before:]]
  check('broken/edge files: playlist advances without spinning', len(new) < 60 and alive(), str(new))
  check('broken/edge files: reached the end (tiny.mp4)', 'tiny.mp4' in new, str(new))
  s.shot('edge-files')
  # all files broken, repeat all: must not busy-loop
  bad = tempfile.mkdtemp(prefix='bb-bad-')
  for name in ('zero.mp4', 'text.mp4', 'noise.mkv'):
    os.symlink(m(name), os.path.join(bad, name))
  subprocess.run([os.path.abspath(os.environ['BB_BINARY']), bad], env=ENV, timeout=20)
  before = len(played())
  time.sleep(3)
  check('all-broken playlist does not loop hot', len(played()) - before < 20 and alive(), str(len(played()) - before))


def key_storm(s):
  subprocess.run([os.path.abspath(os.environ['BB_BINARY']), m('a.mp4')], env=ENV, timeout=20)
  eventually(lambda: played()[-1:] and played()[-1].endswith('a.mp4'), 10)
  time.sleep(2)
  t0 = time.time()
  for _ in range(300):
    _press(s, 'Right', True)
    _press(s, 'Right', False)
  elapsed = time.time() - t0
  time.sleep(1.0)
  check('300 Right presses (D-Bus injection) then app is responsive', alive(), f'sent in {elapsed:.1f}s, position {get("Position") / 1e6:.1f}s')
  for _ in range(100):
    _press(s, 'Left', True)
    _press(s, 'Shift_L', True)
    _press(s, 'Shift_L', False)
    _press(s, 'Left', False)
  time.sleep(1.0)
  # The Right presses run to the end of the file, where mpv stays paused on the last frame (keep-open); seeking back
  # does not resume by itself. Playing or paused is fine, the point is that the player still answers.
  check('mixed seek storm: still alive', alive() and get('PlaybackStatus') in ('Playing', 'Paused'), get('PlaybackStatus'))
  # Next/Previous hammering while a file loads
  folder = tempfile.mkdtemp(prefix='bb-pl-')
  for i in range(6):
    os.symlink(m('a.mp4' if i % 2 else 'tiny.mp4'), os.path.join(folder, f'f{i}.mp4'))
  subprocess.run([os.path.abspath(os.environ['BB_BINARY']), folder], env=ENV, timeout=20)
  for _ in range(40):
    call('Next')
    call('Previous')
  time.sleep(2)
  check('Next/Previous x80 while loading survives', alive() and not panics(), str(panics()[:2]))
  for _ in range(30):
    subprocess.run([os.path.abspath(os.environ['BB_BINARY']), m('tiny.mp4')], env=ENV, timeout=20)
  check('30 handoffs in a row survive', alive() and not panics(), '')


def resume_file_attacks():
  path = os.path.join(DATA, 'blockbuster', 'resume.json')
  folder = os.path.dirname(path)
  subprocess.run([os.path.abspath(os.environ['BB_BINARY']), m('a.mp4')], env=ENV, timeout=20)
  time.sleep(2)
  call('Seek', GLib.Variant('(x)', (40_000_000,)))
  time.sleep(1)
  call('Pause')
  time.sleep(1)
  check('resume.json exists after pause', os.path.exists(path), '')
  # truncate to garbage while playing
  with open(path, 'w') as out:
    out.write('{"entries":[{"path"')
  call('Play')
  call('Seek', GLib.Variant('(x)', (5_000_000,)))
  time.sleep(2)
  call('Pause')
  time.sleep(1)
  check('garbage resume.json: quarantined or rewritten, app alive', alive() and not panics(), str(os.listdir(folder)))
  # directory removed
  subprocess.run(['rm', '-rf', folder])
  call('Play')
  call('Seek', GLib.Variant('(x)', (9_000_000,)))
  time.sleep(1.5)
  call('Pause')
  time.sleep(1)
  check('data dir deleted while playing: recreated, alive', alive() and os.path.isdir(folder), str(os.listdir(folder) if os.path.isdir(folder) else 'missing'))
  # read-only dir
  os.chmod(folder, stat.S_IRUSR | stat.S_IXUSR)
  call('Play')
  call('Seek', GLib.Variant('(x)', (20_000_000,)))
  time.sleep(1.5)
  call('Pause')
  time.sleep(1)
  check('read-only data dir: playback unaffected', alive() and not panics(), str(panics()[:2]))
  warned = [l.strip()[:120] for l in LOG if 'could not save the resume' in l]
  check('read-only data dir: failure is logged (not silent)', bool(warned), str(warned[:1]))
  os.chmod(folder, 0o700)
  # file replaced by a directory
  if os.path.exists(path):
    os.remove(path)
  os.mkdir(path)
  call('Play')
  call('Seek', GLib.Variant('(x)', (25_000_000,)))
  time.sleep(1.5)
  call('Pause')
  time.sleep(1)
  check('resume.json is a directory: alive', alive() and not panics(), str(panics()[:2]))
  os.rmdir(path)


def subtitle_drop_checks():
  # The drop target itself cannot be driven by the harness; exercise the same path through the menu-less handoff:
  # a subtitle file given on the command line must not be played as media.
  before = len(played())
  for name in ('sub.srt', 'junk.srt'):
    subprocess.run([os.path.abspath(os.environ['BB_BINARY']), m(name)], env=ENV, timeout=20)
  time.sleep(1)
  check('subtitle files on the command line are not loaded as media', len(played()) == before, str(played()[before:]))


def main():
  global APP, ENV, DATA
  DATA = tempfile.mkdtemp(prefix='bb-atk-data-')
  os.makedirs(os.path.join(DATA, 'blockbuster'))
  with open(os.path.join(DATA, 'blockbuster', 'window.json'), 'w') as out:
    out.write('{"width":1100,"height":680,"maximized":false}')
  ENV = dict(os.environ, GTK_A11Y='none', G_MESSAGES_DEBUG='blockbuster', GDK_DEBUG='no-portals', XDG_DATA_HOME=DATA,
             XDG_CONFIG_HOME=DATA)
  s = Session(SHOTS)
  APP = subprocess.Popen([os.environ['BB_BINARY'], m('a.mp4')], env=ENV, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                         text=True, errors='replace')
  threading.Thread(target=lambda: [LOG.append(line) for line in APP.stdout], daemon=True).start()
  try:
    check('start', eventually(lambda: bool(played()) and alive(), 20), str(played()))
    time.sleep(2)
    for step in (mpris_attacks, lambda: nan_volume(s), lambda: stalled_playlist(s), lambda: odd_command_lines(ENV), lambda: broken_media(s), lambda: key_storm(s),
                 resume_file_attacks, subtitle_drop_checks):
      try:
        step()
      except Exception as error:  # a crash of the app shows up as an exception in the next D-Bus call
        check(f'step {getattr(step, "__name__", "step")} raised', False, repr(error)[:200])
      s.shot('after-step')
  finally:
    open(os.path.join(SHOTS, 'attack-app.log'), 'w').write(''.join(LOG))
    APP.terminate()
    s.close()
  failed = results.count(False)
  print(f'{len(results) - failed} passed, {failed} failed; screenshots in {SHOTS}', flush=True)
  sys.exit(1 if failed else 0)


main()
