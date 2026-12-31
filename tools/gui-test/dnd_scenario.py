"""Scenario for FR-19 (T-64/T-65): real drops on the playlist panel. A second small GTK window (dnd_source.py)
stands in for a file manager and drags a GdkFileList, URIs as text, or a forged BlockBuster row payload onto the panel
of the running player. Checks the order of the playlist through the titles that Next walks through.

Run: GUI_TEST_TIMEOUT=400 RELEASE=1 tools/gui-test.sh tools/gui-test/dnd_scenario.py [screenshot dir]
"""
import os
import shutil
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403

CLIP = MEDIA + '/folder/v10.mp4'
HERE = os.path.dirname(os.path.abspath(__file__))
TMP = os.environ['TMPDIR']


def title(app):
  lines = [line.split('title ', 1)[1].strip() for line in app.log if ' title ' in line]
  return lines[-1] if lines else None


def clip(path):
  os.makedirs(os.path.dirname(path), exist_ok=True)
  shutil.copyfile(CLIP, path)
  return path


def source(mode, *args):
  env = dict(os.environ, GTK_A11Y='none', GDK_DEBUG='no-portals')
  return subprocess.Popen([sys.executable, '-I', HERE + '/dnd_source.py', mode, *args], env=env,
                          stdout=subprocess.DEVNULL, stderr=open(TMP + '/dnd-source.err', 'a'))


def red_box(s, green=False):
  for _ in range(20):
    px = s.image().load()
    xs, ys = [], []
    for x in range(0, 1920, 4):
      for y in range(0, 1080, 4):
        if (px[x, y][1] > 240 and px[x, y][0] < 20 and px[x, y][2] < 20) if green else (px[x, y][0] > 240 and px[x, y][1] < 20 and px[x, y][2] < 20):
          xs.append(x)
          ys.append(y)
    if xs:
      return min(xs), min(ys), max(xs), max(ys)
    time.sleep(0.4)
  return None


def drag_to(s, src, dst, hold=0.3, shot=None):
  s.move(*src)
  s.button(True)
  time.sleep(hold)
  steps = 15
  for step in range(1, steps + 1):
    s.move(src[0] + (dst[0] - src[0]) * step / steps, src[1] + (dst[1] - src[1]) * step / steps)
    time.sleep(0.05)
  time.sleep(hold)
  if shot:
    s.shot(shot)  # the drop line is visible while the pointer is still down
  s.button(False)
  time.sleep(1.0)


def walk(s, app, count):
  """The titles Next walks through, starting from the current one."""
  seen = [title(app)]
  for _ in range(count):
    press(s, 'n')
    time.sleep(0.9)
    seen.append(title(app))
  return seen


def names(seen):
  return [(t or '').split(' \u2014')[0] for t in seen]


def show_err():
  try:
    print('  source stderr:', open(TMP + '/dnd-source.err').read()[-600:], flush=True)
  except OSError:
    pass


def drop_on_playing(s):
  base = os.path.join(TMP, 'lib')
  clip(base + '/a1.mp4')
  clip(base + '/a2.mp4')
  new = os.path.join(TMP, 'new')
  for name in ('n1.mp4', 'n2.mp4'):
    clip(new + '/' + name)
  open(new + '/notes.txt', 'w').write('x')
  open(new + '/n1.srt', 'w').write('1\n00:00:01,000 --> 00:00:02,000\nhi\n')
  clip(new + '/folder/f1.mp4')
  clip(new + '/folder/f2.mkv')
  open(new + '/folder/readme.txt', 'w').write('x')
  app = App('dnd', 1000, 640).start(base + '/a1.mp4', base + '/a2.mp4')
  helper = None
  try:
    check('dnd: playing', eventually(lambda: status() == 'Playing', 15), str(status()))
    time.sleep(2)
    box = stable_box(s)
    focus(s, box)
    press(s, 'F6')
    time.sleep(1.0)
    played = len(app.played())
    helper = source('files', new + '/notes.txt', new + '/n1.srt', new + '/n1.mp4', new + '/folder', new + '/n2.mp4')
    red = red_box(s)
    check('dnd: the source window is on the monitor', red is not None, str(red))
    if not red:
      return
    print('  red', red, 'app', box, flush=True)
    src = ((red[0] + red[2]) // 2, (red[1] + red[3]) // 2)
    # drop in the lower half of the first row: slot 1 (between a1 and a2)
    dst = (box[2] - 230, box[1] + 117 + 25)
    if os.environ.get('BB_DST') == 'video':
      dst = (box[0] + 200, box[1] + 300)
    drag_to(s, src, dst, shot='dnd-0-dropline')
    s.shot('dnd-1')
    show_err()
    check('dnd: the playing video kept playing (no restart)', len(app.played()) == played and status() == 'Playing',
          f'{played} {len(app.played())} {status()}')
    helper.terminate()  # its window holds the keyboard focus otherwise
    helper.wait()
    time.sleep(1.0)
    focus(s, box)
    seen = names(walk(s, app, 6))
    print('  order', seen, flush=True)
    check('dnd: files and folder media joined at the drop slot, others ignored',
          seen[:6] == ['a1', 'n1', 'f1', 'f2', 'n2', 'a2'], str(seen))
    check('dnd: app alive', app.alive())
  finally:
    if helper:
      helper.terminate()
    print(app.tail(500), flush=True)
    app.stop()


def drop_variants(s):
  base = os.path.join(TMP, 'lib2')
  clip(base + '/b1.mp4')
  clip(base + '/b2.mp4')
  other = os.path.join(TMP, 'other')
  clip(other + '/o1.mp4')
  app = App('dnd2', 1000, 640).start(base + '/b1.mp4', base + '/b2.mp4')
  helper = None
  try:
    check('dnd2: playing', eventually(lambda: status() == 'Playing', 15), str(status()))
    time.sleep(2)
    box = stable_box(s)
    focus(s, box)
    press(s, 'F6')
    time.sleep(1.0)
    dst = (box[2] - 230, box[1] + 117 + 25)
    for mode, args in (('text', [other + '/o1.mp4']), ('entry', ['blockbuster-entry:99:/nope']),
                       ('entry', ['blockbuster-entry:0:/wrong']), ('entry', ['hello', 'world']),
                       ('entry', ['blockbuster-entry:-1:x']), ('entry', ['blockbuster-entry:18446744073709551616:x'])):
      helper = source(mode, *args)
      red = red_box(s)
      if not red:
        check(f'dnd2 {mode}: source window', False)
        continue
      drag_to(s, ((red[0] + red[2]) // 2, (red[1] + red[3]) // 2), dst)
      helper.terminate()
      helper.wait()
      time.sleep(1.0)
      check(f'dnd2 {mode} {args[0][:30]!r}: app alive and still playing', app.alive() and status() == 'Playing')
    seen = names(walk(s, app, 3))
    print('  order after hostile drops', seen, flush=True)
    check('dnd2: a forged payload or foreign text changed nothing in the list', seen[:2] == ['b1', 'b2'], str(seen))
    print('  note: text/plain URI drop result: list is', seen, flush=True)
  finally:
    print(app.tail(500), flush=True)
    app.stop()


def drop_on_empty(s):
  base = os.path.join(TMP, 'lib3')
  clip(base + '/c1.mp4')
  clip(base + '/c2.mp4')
  app = App('dnd3', 1000, 640).start()
  helper = None
  try:
    time.sleep(3)
    box = stable_box(s)
    focus(s, box)
    press(s, 'F6')
    time.sleep(1.0)
    helper = source('files', base + '/c1.mp4')
    red = red_box(s)
    check('dnd3: the source window is on the monitor', red is not None, str(red))
    if not red:
      return
    drag_to(s, ((red[0] + red[2]) // 2, (red[1] + red[3]) // 2), (box[2] - 230, box[1] + 300))
    s.shot('dnd-empty')
    check('dnd3: a file dropped on the empty list plays', eventually(lambda: status() == 'Playing', 8), str(status()))
    time.sleep(1.0)
    check('dnd3: the title names it', title(app) == 'c1 \u2014 BlockBuster', str(title(app)))
    press(s, 'n')
    time.sleep(1.0)
    check('dnd3: no folder neighbours were queued (Next stays on c1)', title(app) == 'c1 \u2014 BlockBuster', str(title(app)))
  finally:
    if helper:
      helper.terminate()
    print(app.tail(500), flush=True)
    app.stop()


def probe(s, order):
  """Which value type a DropTarget with these types gets for a GdkFileList drag (no BlockBuster involved)."""
  err = TMP + '/dnd-target.err'
  env = dict(os.environ, GTK_A11Y='none', GDK_DEBUG='no-portals')
  target = subprocess.Popen([sys.executable, '-I', HERE + '/dnd_target.py', *order], env=env,
                            stdout=subprocess.DEVNULL, stderr=open(err, 'a'))
  time.sleep(4)
  box = red_box(s, green=True)
  if not box:
    print('  target failed:', open(err).read()[-500:] if os.path.exists(err) else '', target.poll(), flush=True)
    target.terminate()
    return
  helper = source('files', CLIP)
  red = red_box(s)
  if red:
    drag_to(s, ((red[0] + red[2]) // 2, (red[1] + red[3]) // 2), (box[0] + 12, box[1] + 100))
  time.sleep(1)
  helper.terminate()
  target.terminate()
  helper.wait()
  target.wait()
  time.sleep(2)
  text = open(err).read() if os.path.exists(err) else ''
  print(f'  probe {order}: box {box} red {red}: {[l for l in text.splitlines() if 'drop' in l]}', flush=True)
  os.remove(err) if os.path.exists(err) else None
  time.sleep(1)


s = Session(SHOTS)
try:
  if 'probe' in os.environ.get('BB_PART', ''):
    for order in (['string', 'filelist', 'file'], ['filelist', 'file'], ['filelist', 'file', 'string']):
      probe(s, order)
    finish()
  parts = os.environ.get('BB_PART', 'playing,variants,empty').split(',')
  if 'playing' in parts:
    drop_on_playing(s)
  if 'variants' in parts:
    drop_variants(s)
  if 'empty' in parts:
    drop_on_empty(s)
finally:
  s.close()
finish()
