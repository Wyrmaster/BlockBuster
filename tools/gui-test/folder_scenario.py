"""FR-16 scenario: opening one file queues the other media files of its folder. Order, filters, several files and a
folder unchanged, the switch, a 5,000-file folder, the second-start hand-over, an open while the listing runs, an
unreadable folder, odd file names, resume per file, end of the list.

Needs ~/.cache/bb-tester-new/{folder,big,odd,nolist} (see the Tester's notes: v1..v5, v10 (120 s), notes.txt,
.hidden.mp4, sub/inner.mp4; 5,000 hard links in big/; odd names in odd/; a folder without read permission in nolist/).
Run: RELEASE=1 tools/gui-test.sh tools/gui-test/folder_scenario.py [screenshot dir]
"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403

FOLDER = MEDIA + '/folder'
BIG, ODD, NOLIST = MEDIA + '/big', MEDIA + '/odd', MEDIA + '/nolist'
FORBIDDEN = ('notes.txt', '.hidden.mp4', 'inner.mp4')


def run_app(tag, *args, config=None):
  app = App(tag, 1000, 640, config=config).start(*args)
  eventually(lambda: status() == 'Playing', 20)
  time.sleep(1.5)
  return app


def step(app, s, key, expect_new=True, wait=2.5):
  n = len(app.played())
  press(s, key)
  eventually(lambda: len(app.played()) > n, wait if expect_new else 1.2)
  return app.played()[n:]


def siblings(s):
  app = run_app('fo-one', FOLDER + '/v3.mp4')
  try:
    box = window_box(s)
    focus(s, box)
    check('one file: it plays first', app.played()[:1] == ['v3.mp4'], str(app.played()))
    check('one file: Next -> v4', step(app, s, 'n') == ['v4.mp4'])
    check('Next -> v5', step(app, s, 'n') == ['v5.mp4'])
    check('Next -> v10 (natural order, v10 after v5)', step(app, s, 'n') == ['v10.mp4'])
    check('Next at the end does nothing', step(app, s, 'n', False) == [])
    for want in ('v5.mp4', 'v4.mp4', 'v3.mp4', 'v2.mp4', 'v1.mp4'):
      step(app, s, 'p')
    check('Previous walks back through the files before the opened one', app.played()[-5:] == ['v5.mp4', 'v4.mp4', 'v3.mp4', 'v2.mp4', 'v1.mp4'], str(app.played()))
    n = len(app.played())
    step(app, s, 'p', False)
    check('Previous at the first file: no other file is loaded', all(p == 'v1.mp4' for p in app.played()[n:]), str(app.played()[n:]))
    bad = [p for p in app.played() if p in FORBIDDEN]
    check('hidden files, other types and subfolders are never queued', not bad, str(bad))
    wake(s)
    focus(s, box)
    # panel shows the queued files
    s.click(box[0] + 822, box[1] + 22)
    time.sleep(1)
    s.shot('fo-panel')
  finally:
    print(app.tail(), flush=True)
    app.stop()


def not_changed(s):
  app = run_app('fo-several', FOLDER + '/v2.mp4', FOLDER + '/v4.mp4')
  try:
    box = window_box(s)
    focus(s, box)
    check('two files: v2 plays first', app.played()[:1] == ['v2.mp4'])
    check('two files: Next -> v4', step(app, s, 'n') == ['v4.mp4'])
    check('two files: nothing after v4 (no folder queue)', step(app, s, 'n', False) == [], str(app.played()))
  finally:
    app.stop()
  app = run_app('fo-folder', FOLDER)
  try:
    box = window_box(s)
    focus(s, box)
    check('a folder: starts with the first file', app.played()[:1] == ['v1.mp4'], str(app.played()))
    seq = [step(app, s, 'n')[0:1] for _ in range(5)]
    check('a folder: v2 v3 v4 v5 v10', [x[0] for x in seq if x] == ['v2.mp4', 'v3.mp4', 'v4.mp4', 'v5.mp4', 'v10.mp4'], str(seq))
    check('a folder: no hidden/other files', not [p for p in app.played() if p in FORBIDDEN], str(app.played()))
  finally:
    app.stop()


def switch_off(s):
  app = run_app('fo-off', FOLDER + '/v3.mp4', config={'load_folder_siblings': False})
  try:
    box = window_box(s)
    focus(s, box)
    check('switch off (config): only the opened file', step(app, s, 'n', False) == [] and app.played() == ['v3.mp4'], str(app.played()))
    check('switch off: Previous does not go to v2', step(app, s, 'p', False)[:1] in ([], ['v3.mp4']), str(app.played()))
  finally:
    app.stop()


def switch_in_prefs(s):
  """The preferences switch: find it on the Settings page, flip it, and check config.json and the effect."""
  app = run_app('fo-prefs', FOLDER + '/v3.mp4')
  try:
    box = window_box(s)
    focus(s, box)
    open_prefs(s, box, page=0)
    s.move(960, 600)
    s.wheel(60)
    time.sleep(0.8)
    s.shot('fo-prefs-bottom')
    check('default config has the switch on', (app.read_config() or {}).get('load_folder_siblings', True) is True)
    # the switch is the last row of the Settings page or near it; scan for the blue (on) switch
    img = s.image()
    px = img.load()
    blues = [(x, y) for x in range(1000, 1260, 2) for y in range(250, 840, 2) if px[x, y][2] > 180 and px[x, y][0] < 80 and px[x, y][1] < 160]
    check('an "on" switch is visible on the bottom of the page', len(blues) > 20, str(len(blues)))
    return app, box, blues
  except Exception:
    app.stop()
    raise


def prefs_flip(s, app, box, blues):
  groups = {}
  for x, y in blues:
    groups.setdefault(y // 40, []).append((x, y))
  print('blue groups (y bucket: count, mean x/y):', {k: (len(v), sum(x for x, _ in v) // len(v), sum(y for _, y in v) // len(v)) for k, v in groups.items()}, flush=True)
  # the last blue group is the lowest switch on the page
  last = groups[max(groups)]
  x = sum(x for x, _ in last) // len(last)
  y = sum(y for _, y in last) // len(last)
  s.click(x, y)
  time.sleep(1)
  s.shot('fo-prefs-flipped')
  return (app.read_config() or {}).get('load_folder_siblings')


def big_folder(s):
  t0 = time.time()
  app = App('fo-big', 1000, 640).start(BIG + '/f2500.mp4')
  try:
    ok = eventually(lambda: app.played()[:1] == ['f2500.mp4'], 10, 0.05)
    t_log = time.time() - t0
    box = window_box(s)
    st_ok = eventually(lambda: status() == 'Playing', 10, 0.05)
    t_play = time.time() - t0
    check('5,000 files: playback starts at once', ok and st_ok and t_play < 4.0, f'play log {t_log:.2f}s, Playing {t_play:.2f}s')
    # window responsive while / after the listing: pause by key and by button
    focus(s, box)
    press(s, 'space')
    check('5,000 files: window answers (Space pauses)', eventually(lambda: status() == 'Paused', 3), str(status()))
    press(s, 'space')
    time.sleep(2)
    check('5,000 files: Next -> f2501', step(app, s, 'n') == ['f2501.mp4'], str(app.played()))
    check('5,000 files: Previous x2 -> f2500, f2499', (step(app, s, 'p') + step(app, s, 'p')) == ['f2500.mp4', 'f2499.mp4'], str(app.played()))
    s.click(box[0] + 822, box[1] + 22)  # playlist panel with 5,000 rows
    t1 = time.time()
    time.sleep(2)
    s.shot('fo-big-panel')
    press(s, 'n')
    check('5,000 files: still responsive with the panel open', eventually(lambda: app.played()[-1:] == ['f2500.mp4'], 4), str(app.played()[-2:]))
    check('5,000 files: app alive', app.alive())
  finally:
    print(app.tail(400), flush=True)
    app.stop()


def handover(s):
  app = run_app('fo-hand', FOLDER + '/v2.mp4')
  try:
    box = window_box(s)
    focus(s, box)
    app.handover(FOLDER + '/v4.mp4')
    check('hand-over: the running window plays v4', eventually(lambda: app.played()[-1:] == ['v4.mp4'], 8), str(app.played()))
    check('hand-over: only one process', subprocess_count() == 1, str(subprocess_count()))
    time.sleep(1.5)
    check('hand-over: Next -> v5 (folder queued)', step(app, s, 'n') == ['v5.mp4'], str(app.played()))
    check('hand-over: Previous x2 -> v4, v3', (step(app, s, 'p') + step(app, s, 'p')) == ['v4.mp4', 'v3.mp4'], str(app.played()))
    # hand over a folder, then several files: queue replaced, not merged
    app.handover(FOLDER + '/v1.mp4', FOLDER + '/v5.mp4')
    eventually(lambda: app.played()[-1:] == ['v1.mp4'], 6)
    time.sleep(1)
    check('hand-over of two files: Next -> v5, then nothing', (step(app, s, 'n') == ['v5.mp4']) and step(app, s, 'n', False) == [], str(app.played()[-4:]))
  finally:
    print(app.tail(400), flush=True)
    app.stop()


def subprocess_count():
  import subprocess
  out = subprocess.run(['pgrep', '-xc', 'blockbuster'], capture_output=True, text=True).stdout.strip()
  return int(out or 0)


def open_while_listing(s):
  """Open another file while the 5,000-file listing may still run: the stale listing must be dropped."""
  for delay in (0.0, 0.05, 0.15, 0.4):
    app = App('fo-race', 1000, 640).start(BIG + '/f2500.mp4')
    try:
      end = time.time() + 15
      while not app.played() and time.time() < end:
        time.sleep(0.01)
      time.sleep(delay)
      app.handover(MEDIA + '/plain.mp4')
      eventually(lambda: app.played()[-1:] == ['plain.mp4'], 8)
      time.sleep(3.5)
      s_ = window_box(s)
      s.click(s_[0] + 100, s_[1] + 22); s.key("Shift_L")
      first = step(app, s, 'p')
      second = step(app, s, 'p', False)
      third = step(app, s, 'n', False)
      leaked = [p for p in app.played()[1:] if p.startswith('f')]
      check(f'open during listing (+{delay}s): playlist is the new folder only', not leaked and first in (['multi.mkv'], []), f'{app.played()} p={first} {second} n={third}')
      check(f'open during listing (+{delay}s): app alive', app.alive())
    finally:
      app.stop()


def unreadable(s):
  app = run_app('fo-nolist', NOLIST + '/solo.mp4')
  try:
    ok = app.played()[:1] == ['solo.mp4'] and status() == 'Playing'
    check('unreadable folder: the opened file plays', ok, f'{app.played()} {status()}')
    errors = [l for l in app.log if 'WARNING' in l or 'CRITICAL' in l]
    check('unreadable folder: no warning in the log', not errors, str(errors[:3]))
    box = window_box(s)
    s.shot('fo-nolist')
    focus(s, box)
    check('unreadable folder: Next does nothing', step(app, s, 'n', False) == [])
  finally:
    app.stop()


def odd_names(s):
  app = run_app('fo-odd', ODD + '/-dash.mp4')
  try:
    box = window_box(s)
    focus(s, box)
    seen = []
    for _ in range(12):
      got = step(app, s, 'n', True, 2.0)
      if not got:
        break
      seen += got
    print('odd order:', repr(seen), flush=True)
    check('odd names: the 7 files after -dash.mp4 (first in order) reachable by Next, no repeats', len(seen) == len(set(seen)) == 7 and app.alive(), repr(seen))
    check('odd names: natural order a1 a2 a10 among them', [x for x in app.played() if x.startswith('a')] == ['a1.mp4', 'a2.mp4', 'a10.mp4'], repr(app.played()))
  finally:
    app.stop()


def resume_and_end(s):
  app = run_app('fo-resume', FOLDER + '/v3.mp4')
  try:
    box = window_box(s)
    focus(s, box)
    press(s, 'Shift_L', 'Right')   # +30 s
    press(s, 'Shift_L', 'Right')   # +30 s
    time.sleep(1)
    at = position()
    step(app, s, 'n')
    n = app.count('resuming')
    step(app, s, 'p')
    check('resume works for a queued file (v3 resumes where it was left)', eventually(lambda: app.count('resuming') > n, 4) and abs(position() - at) < 8, f'left at {at}, now {position()}')
    # end of the list: v10 is last
    step(app, s, 'n'); step(app, s, 'n'); step(app, s, 'n')
    check('reached v10', app.played()[-1:] == ['v10.mp4'], str(app.played()[-3:]))
    press(s, 'Control_L', 'Right')
    press(s, 'Control_L', 'Right')
    time.sleep(1)
    press(s, 'Control_L', 'Right')
    n = len(app.played())
    time.sleep(4)
    check('end of the last file: playlist ends, nothing else loads, app alive', len(app.played()) == n and app.alive(), f'{app.played()[n:]} {status()}')
    s.shot('fo-end')
  finally:
    print(app.tail(400), flush=True)
    app.stop()


def hidden_file(s):
  """A hidden file given explicitly opens (and is the current item), the hidden file is never queued as a sibling,
  also not when the visible files are walked end to end (D-hidden regression)."""
  app = run_app('fo-hidden', FOLDER + '/.hidden.mp4')
  try:
    box = window_box(s)
    focus(s, box)
    check('hidden file given explicitly plays', app.played()[:1] == ['.hidden.mp4'] and status() == 'Playing',
          f'{app.played()} {status()}')
    first = step(app, s, 'n', False)
    print('Next after an explicit hidden file:', first, flush=True)
    check('hidden file explicit: Next never loads notes.txt / inner.mp4', not [p for p in app.played() if p in ('notes.txt', 'inner.mp4')], str(app.played()))
  finally:
    app.stop()
  app = run_app('fo-hidden2', FOLDER + '/v1.mp4')
  try:
    box = window_box(s)
    focus(s, box)
    seen = []
    for _ in range(8):
      got = step(app, s, 'n', True, 2.0)
      if not got:
        break
      seen += got
    check('folder with .hidden.mp4: Next walks v2..v10 only', seen == ['v2.mp4', 'v3.mp4', 'v4.mp4', 'v5.mp4', 'v10.mp4'], str(seen))
    seen = []
    for _ in range(8):
      got = step(app, s, 'p', True, 2.0)
      if not got:
        break
      seen += got
    check('folder with .hidden.mp4: Previous walks back without it', '.hidden.mp4' not in seen and seen[-1:] == ['v1.mp4'], str(seen))
  finally:
    app.stop()


s = Session(SHOTS)
try:
  siblings(s)
  hidden_file(s)
  not_changed(s)
  switch_off(s)
  a, b, blues = switch_in_prefs(s)
  try:
    v = prefs_flip(s, a, b, blues)
    check('flipping the switch off saves load_folder_siblings=false', v is False, str(v))
    s.key('Escape')
  finally:
    a.stop()
  # the saved choice takes effect on the next start
  a.log.clear()
  a.start(FOLDER + '/v3.mp4')
  eventually(lambda: status() == 'Playing', 15)
  box = window_box(s)
  focus(s, box)
  check('after the preference flip: opening one file plays only it', step(a, s, 'n', False) == [], str(a.played()))
  a.stop()
  big_folder(s)
  handover(s)
  open_while_listing(s)
  unreadable(s)
  odd_names(s)
  resume_and_end(s)
finally:
  s.close()
finish()
