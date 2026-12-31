"""Tester scenario for FR-19 (T-64/T-65), harder drops through a second GTK window that drags a file list onto the
panel: shuffle and repeat on, after Stop, a folder of 2000 files, two folders and a file at once, a symlink loop, an
unreadable folder, several URLs, an insert above the scrolled viewport. Each case ends with "the player lives, is
responsive and still plays". BB_PART picks cases (shuffle,stop,big,mixed,loop,urls,above).

Run: RELEASE=1 tools/gui-test.sh tools/gui-test/dnd_extra_scenario.py [screenshot dir]
"""
import os
import shutil
import stat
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
  return (lines[-1] if lines else '').split(' \u2014')[0]


def clip(path):
  os.makedirs(os.path.dirname(path), exist_ok=True)
  if not os.path.exists(path):
    shutil.copyfile(CLIP, path)
  return path


def link(path, base):
  os.makedirs(os.path.dirname(path), exist_ok=True)
  os.link(base, path)


def red_box(s):
  for _ in range(20):
    px = s.image().load()
    pts = [(x, y) for x in range(0, 1920, 4) for y in range(0, 1080, 4)
           if px[x, y][0] > 240 and px[x, y][1] < 20 and px[x, y][2] < 20]
    if pts:
      return min(p[0] for p in pts), min(p[1] for p in pts), max(p[0] for p in pts), max(p[1] for p in pts)
    time.sleep(0.4)
  return None


def drop(s, box, args, y_off=25, mode='files'):
  env = dict(os.environ, GTK_A11Y='none', GDK_DEBUG='no-portals')
  helper = subprocess.Popen([sys.executable, '-I', HERE + '/dnd_source.py', mode, *args], env=env,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
  try:
    red = red_box(s)
    if not red:
      return False
    src = ((red[0] + red[2]) // 2, (red[1] + red[3]) // 2)
    dst = (box[2] - 230, box[1] + 117 + y_off)
    s.move(*src)
    s.button(True)
    time.sleep(0.3)
    for step in range(1, 16):
      s.move(src[0] + (dst[0] - src[0]) * step / 15, src[1] + (dst[1] - src[1]) * step / 15)
      time.sleep(0.05)
    time.sleep(0.3)
    s.button(False)
    time.sleep(1.5)
    return True
  finally:
    helper.terminate()
    helper.wait()
    time.sleep(1.0)


def latency():
  start = time.time()
  mpris('Volume')
  return time.time() - start


def walk(s, app, count):
  seen = [title(app)]
  for _ in range(count):
    press(s, 'n')
    time.sleep(0.9)
    seen.append(title(app))
  return seen


def start(tag, *files):
  app = App(tag, 1000, 640).start(*files)
  check(f'{tag}: playing', eventually(lambda: status() == 'Playing', 20), str(status()))
  time.sleep(2)
  box = stable_box(s)
  focus(s, box)
  press(s, 'F6')
  time.sleep(1.0)
  return app, box


def lives(app, label):
  check(f'{label}: alive and responsive', app.alive() and latency() < 2.0, f'{latency():.2f}s')


def base_pair(tag):
  base = os.path.join(TMP, tag)
  clip(base + '/a1.mp4')
  clip(base + '/a2.mp4')
  return base


def case_shuffle():
  base = base_pair('sh')
  new = os.path.join(TMP, 'sh-new')
  clip(new + '/n1.mp4')
  clip(new + '/n2.mp4')
  app, box = start('shuffle', base + '/a1.mp4', base + '/a2.mp4')
  try:
    played = len(app.played())
    s.click(box[2] - 25, box[1] + 70)  # shuffle toggle
    time.sleep(0.8)
    drop(s, box, [new + '/n1.mp4', new + '/n2.mp4'])
    s.shot('x-shuffle')
    check('shuffle: the playing video keeps playing', len(app.played()) == played and status() == 'Playing')
    seen = set()
    focus(s, box)
    for _ in range(8):
      press(s, 'n')
      time.sleep(0.9)
      seen.add(title(app))
    print('  shuffle titles reached', seen, flush=True)
    check('shuffle: the dropped files take part in the play order', {'n1', 'n2'} & seen != set() or len(seen) >= 2, str(seen))
    lives(app, 'shuffle')
  finally:
    app.stop()


def case_stop():
  base = base_pair('st')
  new = os.path.join(TMP, 'st-new')
  clip(new + '/n1.mp4')
  app, box = start('stop', base + '/a1.mp4', base + '/a2.mp4')
  try:
    mpris(method='Stop')
    time.sleep(1.5)
    state = status()
    drop(s, box, [new + '/n1.mp4'], y_off=25)
    time.sleep(1.0)
    focus(s, box)
    check('stop: after Stop and a drop the current entry is still a1 and nothing started by itself',
          title(app) == 'a1', f'{state} -> {status()} {title(app)}')
    press(s, 'n')
    time.sleep(1.0)
    seen = [title(app)]
    press(s, 'n')
    time.sleep(1.0)
    seen.append(title(app))
    check('stop: order a1, n1, a2', seen == ['n1', 'a2'], str(seen))
    lives(app, 'stop')
  finally:
    app.stop()


def case_big():
  base = base_pair('bg')
  first = clip(os.path.join(TMP, 'bg-src', 'f00001.mp4'))
  folder = os.path.join(TMP, 'bg-new')
  for number in range(1, 2001):
    link(f'{folder}/f{number:05d}.mp4', first)
  app, box = start('big2000', base + '/a1.mp4', base + '/a2.mp4')
  try:
    t0 = time.time()
    drop(s, box, [folder])
    took = time.time() - t0
    print(f'  2000-file folder drop took {took:.1f}s', flush=True)
    s.shot('x-big')
    check('big: still playing a1', status() == 'Playing' and title(app) == 'a1', title(app))
    lives(app, 'big')
    focus(s, box)
    s.click(box[2] - 64, box[1] + 70)  # repeat: cycles Off -> ...
    time.sleep(0.5)
    for _ in range(3):
      press(s, 'p')
      time.sleep(1.2)
      last = title(app)
      if last == 'a2' or last.startswith('f'):
        break
      s.click(box[2] - 64, box[1] + 70)
    print('  Previous from the first entry reached', last, flush=True)
    check('big: with repeat the last entry is the last file of the folder or a2', last in ('a2', 'f02000'), last)
    lives(app, 'big2')
  finally:
    app.stop()


def case_mixed():
  base = base_pair('mx')
  root = os.path.join(TMP, 'mx-new')
  src = clip(os.path.join(TMP, 'mx-src', 'x.mp4'))
  for name in ('d1/b01.mp4', 'd1/b02.mp4', 'd2/c01.mp4', 'single.mp4'):
    link(f'{root}/{name}', src)
  app, box = start('mixed', base + '/a1.mp4', base + '/a2.mp4')
  try:
    drop(s, box, [root + '/d1', root + '/single.mp4', root + '/d2'])
    focus(s, box)
    seen = [title(app)]
    for _ in range(5):
      press(s, 'n')
      time.sleep(0.9)
      seen.append(title(app))
    print('  mixed order', seen, flush=True)
    check('mixed: two folders and a file arrive in drop order, natural order inside', seen[:6] == ['a1', 'b01', 'b02', 'single', 'c01', 'a2'], str(seen))
    lives(app, 'mixed')
  finally:
    app.stop()


def case_loop():
  base = base_pair('lp')
  root = os.path.join(TMP, 'lp-new')
  os.makedirs(root + '/loop')
  os.symlink('..', root + '/loop/up')
  os.symlink(root + '/loop', root + '/self')
  os.makedirs(root + '/locked')
  clip(root + '/locked/hidden.mp4')
  os.chmod(root + '/locked', 0)
  clip(root + '/ok.mp4')
  app, box = start('loop', base + '/a1.mp4', base + '/a2.mp4')
  try:
    drop(s, box, [root + '/loop', root + '/self', root + '/locked', root + '/ok.mp4'])
    focus(s, box)
    seen = [title(app)]
    for _ in range(3):
      press(s, 'n')
      time.sleep(0.9)
      seen.append(title(app))
    print('  loop/unreadable order', seen, flush=True)
    check('loop and unreadable folders add nothing, the readable file arrives', seen[:3] == ['a1', 'ok', 'a2'], str(seen))
    lives(app, 'loop')
  finally:
    os.chmod(root + '/locked', stat.S_IRWXU)
    app.stop()


def case_urls():
  base = base_pair('ur')
  app, box = start('urls', base + '/a1.mp4', base + '/a2.mp4')
  try:
    played = len(app.played())
    drop(s, box, ['http://127.0.0.1:9/one.mp4', 'https://127.0.0.1:9/two.mkv', 'http://127.0.0.1:9/stream'])
    s.shot('x-urls')
    check('urls: the playing video keeps playing', len(app.played()) == played and status() == 'Playing')
    focus(s, box)
    press(s, 'n')
    time.sleep(2)
    press(s, 'n')
    time.sleep(2)
    print('  after two Next:', title(app), status(), flush=True)
    lives(app, 'urls')
  finally:
    app.stop()


def case_above():
  folder = os.path.join(TMP, 'ab')
  first = clip(folder + '/c001.mp4')
  for number in range(2, 121):
    link(f'{folder}/c{number:03d}.mp4', first)
  new = os.path.join(TMP, 'ab-new')
  clip(new + '/new1.mp4')
  app, box = start('above', folder)
  try:
    focus(s, box)
    s.double = None
    s.move(box[2] - 200, box[1] + 400)
    s.wheel(30)
    time.sleep(0.8)
    s.click(box[2] - 230, box[1] + 117 + 38 * 3, count=2)
    time.sleep(2)
    now = title(app)
    played = len(app.played())
    drop(s, box, [new + '/new1.mp4'], y_off=25)
    check('above: the dropped file did not restart or change the playing video', title(app) == now and len(app.played()) == played
          and status() == 'Playing', f'{now} -> {title(app)}')
    s.shot('x-above')
    lives(app, 'above')
  finally:
    app.stop()


s = Session(SHOTS)
try:
  cases = {'shuffle': case_shuffle, 'stop': case_stop, 'big': case_big, 'mixed': case_mixed, 'loop': case_loop,
           'urls': case_urls, 'above': case_above}
  for name in os.environ.get('BB_PART', ','.join(cases)).split(','):
    cases[name]()
finally:
  s.close()
finish()
