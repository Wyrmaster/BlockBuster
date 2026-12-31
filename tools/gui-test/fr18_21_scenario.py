"""Scenario for FR-18 to FR-21 (T-61 to T-68): odd file names in the title bar, a 5000 entry playlist (speed,
memory, scrolling), key and F6 spam while the panel rebuilds, keys with a menu popover open, key auto repeat of Space,
Shift/Ctrl variants of the player keys on a focused control. The app has to stay alive and responsive.
State comes from MPRIS and the debug log ("title ..." lines of the session). BB_PART=titles,keys,big selects parts.

Run: RELEASE=1 tools/gui-test.sh tools/gui-test/fr18_21_scenario.py [screenshot dir]
"""
import os
import shutil
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403
import harness  # noqa: E402

CLIP = MEDIA + '/folder/v10.mp4'
LONG_NAME = 'x' * 200


def title(app):
  lines = [line.split('title ', 1)[1].strip() for line in app.log if ' title ' in line]
  return lines[-1] if lines else None


def volume():
  for _ in range(5):
    value = mpris('Volume')
    if isinstance(value, float):
      return value
    time.sleep(0.4)
  return -1.0


def rss_mb(app):
  try:
    with open(f'/proc/{app.proc.pid}/status') as src:
      for line in src:
        if line.startswith('VmRSS'):
          return int(line.split()[1]) / 1024
  except OSError:
    pass
  return -1


def cpu_s(app):
  try:
    with open(f'/proc/{app.proc.pid}/stat') as src:
      fields = src.read().rsplit(')', 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / os.sysconf('SC_CLK_TCK')
  except OSError:
    return -1


def latency():
  start = time.time()
  mpris('Volume')
  return time.time() - start


def make_odd_folder():
  folder = os.path.join(os.environ['TMPDIR'], 'odd')
  os.makedirs(folder)
  first = os.path.join(folder, 'a01.mp4')
  shutil.copyfile(CLIP, first)
  names = ['a02 & <b> "q" \'s\'.mp4', 'a03 line1\nline2.mp4', 'a04 \u05e9\u05dc\u05d5\u05dd \u0645\u0631\u062d\u0628\u0627.mp4',
           'a05 \U0001F3AC\U0001F3AC emoji.mp4', 'a06 ' + LONG_NAME + '.mp4', 'a07 %s %d {0} $HOME.mp4',
           'a08 <span foreground="red">x<-span>.mp4', 'a09 tab\there.mp4', 'a10 colon:in:name.mp4']
  for name in names:
    os.link(first, os.path.join(folder, name))
  return folder, ['a01'] + [name[:-4] for name in names]


def titles_scenario(s):
  folder, stems = make_odd_folder()
  app = App('odd', 1000, 640).start(folder)
  try:
    check('odd names: playing', eventually(lambda: status() == 'Playing', 15), str(status()))
    time.sleep(1.5)
    box = stable_box(s)
    focus(s, box)
    for index, stem in enumerate(stems):
      want = f'{stem} \u2014 BlockBuster'
      if '\n' in stem:  # the debug log line breaks at the newline: compare the first line only
        want = want.split('\n')[0]
      check(f'title of entry {index + 1} is the file name', eventually(lambda: title(app) == want, 4),
            repr(title(app))[:100])
      wake(s)
      s.shot(f'odd-{index + 1:02d}')
      press(s, 'n')
      time.sleep(1.0)
    check('app alive after odd names', app.alive())
  finally:
    app.stop()


def make_big_folder(count):
  folder = os.path.join(os.environ['TMPDIR'], 'big5000')
  os.makedirs(folder)
  first = os.path.join(folder, 'clip00001.mp4')
  shutil.copyfile(CLIP, first)
  for number in range(2, count + 1):
    os.link(first, os.path.join(folder, f'clip{number:05d}.mp4'))
  return folder


def big_scenario(s):
  folder = make_big_folder(5000)
  app = App('big', 1000, 640).start(folder)
  try:
    started = time.time()
    check('5000: playing', eventually(lambda: status() == 'Playing', 60), str(status()))
    print(f'  start to playing {time.time() - started:.1f}s rss {rss_mb(app):.0f} MB', flush=True)
    time.sleep(2)
    box = stable_box(s)
    focus(s, box)
    cpu0, t0 = cpu_s(app), time.time()
    press(s, 'F6')
    shown = eventually(lambda: brightness(s, box[2] - 120, box[3] - 200) > 150, 30)
    print(f'  F6 to visible {time.time() - t0:.1f}s cpu +{cpu_s(app) - cpu0:.1f}s rss {rss_mb(app):.0f} MB', flush=True)
    check('5000: panel opens within 30 s', shown)
    check('5000: app answers MPRIS quickly with the panel open', latency() < 1.0, f'{latency():.2f}s')
    s.shot('big-open')
    s.move(box[2] - 200, box[1] + 400)
    t0 = time.time()
    for _ in range(10):
      s.wheel(40)
    print(f'  10 wheel bursts {time.time() - t0:.1f}s latency {latency():.2f}s', flush=True)
    s.shot('big-scrolled')
    played = len(app.played())
    s.click(box[2] - 230, box[1] + 117 + 38 * 3, count=2)
    check('5000: double click far down starts an entry', eventually(lambda: len(app.played()) == played + 1, 8),
          str(app.played()[-2:]))
    check('5000: the title follows', eventually(lambda: title(app) and title(app) != 'clip00001 \u2014 BlockBuster', 3),
          str(title(app)))
    s.shot('big-after-dbl')
    cpu0, t0 = cpu_s(app), time.time()
    for _ in range(40):
      press(s, 'n')
    time.sleep(1.5)
    print(f'  40 x Next {time.time() - t0:.1f}s cpu +{cpu_s(app) - cpu0:.1f}s rss {rss_mb(app):.0f} MB', flush=True)
    check('5000: alive after Next spam and answers', app.alive() and latency() < 1.5, f'{latency():.2f}s')
    for _ in range(30):
      press(s, 'F6')
    time.sleep(1.0)
    check('5000: alive after F6 spam', app.alive() and latency() < 1.5)
    s.click(box[2] - 230, box[1] + 117 + 38 * 2)
    before = volume()
    for _ in range(20):
      press(s, 'Up')
    time.sleep(0.8)
    check('5000: Up on a focused row changes the volume', volume() > before + 0.02 or before >= 0.99,
          f'{before} -> {volume()}')
    cpu0, t0 = cpu_s(app), time.time()
    for _ in range(5):
      s.click(box[2] - 52, box[1] + 117 + 38 * 4)  # a row's remove button, best effort
      time.sleep(0.3)
    time.sleep(2)
    print(f'  5 removes {time.time() - t0:.1f}s cpu +{cpu_s(app) - cpu0:.1f}s rss {rss_mb(app):.0f} MB '
          f'latency {latency():.2f}s', flush=True)
    s.shot('big-removed')
    check('5000: alive after removes', app.alive() and latency() < 2.0)
  finally:
    print(app.tail(600), flush=True)
    app.stop()


def keys_scenario(s):
  folder = os.path.join(os.environ['TMPDIR'], 'keys')
  os.makedirs(folder)
  for name in ('k1.mp4', 'k2.mp4', 'k3.mp4'):
    shutil.copyfile(CLIP, os.path.join(folder, name))
  app = App('keys', 1000, 640).start(folder)
  try:
    check('keys: playing', eventually(lambda: status() == 'Playing', 15), str(status()))
    time.sleep(2)
    box = stable_box(s)
    focus(s, box)
    wake(s)
    harness._press(s, 'space', True)  # auto repeat: down again and again, one release
    for _ in range(6):
      time.sleep(0.05)
      harness._press(s, 'space', True)
    harness._press(s, 'space', False)
    time.sleep(0.6)
    check('Space auto repeat toggles once (Paused)', status() == 'Paused', str(status()))
    press(s, 'space')
    eventually(lambda: status() == 'Playing', 2)
    s.click(box[0] + 400, box[3] - 34)
    time.sleep(0.4)
    before = volume()
    press(s, 'Shift_L', 'Up')
    time.sleep(0.4)
    after_shift = volume()
    press(s, 'Control_L', 'Up')
    time.sleep(0.4)
    print(f'  volume {before} -> shift {after_shift} -> ctrl {volume()}  position {position()}', flush=True)
    press(s, 'Shift_L', 'Right')
    time.sleep(0.4)
    press(s, 'Control_L', 'Left')
    time.sleep(0.4)
    check('alive after Shift/Ctrl keys on the seek bar', app.alive() and status() in ('Playing', 'Paused'))
    wake(s)
    s.click(box[0] + 862, box[1] + 22)
    time.sleep(0.8)
    s.shot('keys-popover')
    before, state = volume(), status()
    press(s, 'Up')
    press(s, 'Down')
    time.sleep(0.4)
    check('menu popover open: Up/Down navigate the menu, volume unchanged', abs(volume() - before) < 0.01,
          f'{before} -> {volume()}')
    press(s, 'space')
    time.sleep(0.4)
    s.shot('keys-popover-space')
    check('menu popover open: Space does not pause', status() == state, f'{state} -> {status()}')
    press(s, 'Escape')
    time.sleep(0.5)
    for _ in range(20):
      press(s, 'F6')
    for _ in range(10):
      press(s, 'n')
      press(s, 'p')
    time.sleep(1.5)
    check('F6/Next/Previous spam: alive and responsive', app.alive() and latency() < 1.5)
    press(s, 'Return')
    time.sleep(1.0)
    before = volume()
    press(s, 'Up')
    time.sleep(0.4)
    check('fullscreen: Up changes the volume', volume() > before + 0.02 or before >= 0.99, f'{before} -> {volume()}')
    press(s, 'F6')
    time.sleep(0.8)
    s.shot('keys-fullscreen-f6')
    press(s, 'F6')
    press(s, 'Return')
    time.sleep(0.8)
    check('keys: alive at the end', app.alive())
  finally:
    print(app.tail(600), flush=True)
    app.stop()


s = Session(SHOTS)
try:
  parts = os.environ.get('BB_PART', 'titles,keys,big').split(',')
  if 'titles' in parts:
    titles_scenario(s)
  if 'keys' in parts:
    keys_scenario(s)
  if 'big' in parts:
    big_scenario(s)
finally:
  s.close()
finish()
