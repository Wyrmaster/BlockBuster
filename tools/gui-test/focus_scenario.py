"""D9 regression: initial keyboard focus must not sit on a transport button. First Space after opening pauses (no key
sent first), Space after clicking Previous/Next/Stop, after closing Preferences and in fullscreen, and Tab still
reaches the buttons (focus ring); since FR-18 the player's keys (Space, Enter) win over the focused button.

Run: GUI_TEST_TIMEOUT=400 RELEASE=1 tools/gui-test.sh tools/gui-test/focus_scenario.py [screenshot dir]  (about 130 s)
"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403

FOLDER = MEDIA + '/folder'
DESK = {'prev': 40, 'back': 76, 'play': 112, 'fwd': 148, 'next': 184, 'stop': 220}


def click_btn(s, box, name):
  wake(s)
  s.click(box[0] + DESK[name], box[3] - 34)
  time.sleep(0.6)


def ring_cols(s, box, base):
  """x offsets (from the window's left edge) of pixels in the bar row that differ from the baseline image."""
  img = s.image()
  y0, y1 = box[3] - 56, box[3] - 12
  cols = set()
  for x in range(box[0], box[0] + 400):
    for y in range(y0, y1, 2):
      if sum(abs(p - q) for p, q in zip(img.getpixel((x, y))[:3], base.getpixel((x, y))[:3])) > 30:
        cols.add(x - box[0])
        break
  return sorted(cols)


def fresh(tag, *args):
  app = App(tag, 1000, 640).start(*args)
  check(f'{tag}: playing', eventually(lambda: status() == 'Playing', 10), str(status()))
  time.sleep(2)
  return app


def run(s):
  # 1. nothing sent first, no click: first Space pauses
  app = fresh('f-a', FOLDER + '/v2.mp4')
  try:
    box = window_box(s)
    press(s, 'space')
    check('A: first Space with no prior key or click pauses', eventually(lambda: status() == 'Paused', 3), str(status()))
    s.shot('focus-A')
    if status() == 'Playing':
      press(s, 'space')
      print('INFO A: after a second Space:', eventually(lambda: status() == 'Paused', 3) and 'Paused' or status(), flush=True)
  finally:
    app.stop()
  # 1b. a lone Shift first (the harness quirk: the first key may be lost), then Space; and pointer motion then Space
  for tag, prep in (('A2 lone Shift first', lambda s, box: press(s, 'Shift_L')),
                    ('A3 pointer motion first', lambda s, box: wake(s))):
    app = fresh('f-a2', FOLDER + '/v2.mp4')
    try:
      box = window_box(s)
      prep(s, box)
      time.sleep(0.3)
      press(s, 'space')
      check(f'{tag}: then Space pauses', eventually(lambda: status() == 'Paused', 3), str(status()))
    finally:
      app.stop()
  # 2. only a click on the header, then Space
  app = fresh('f-b', FOLDER + '/v2.mp4')
  try:
    box = window_box(s)
    s.click(box[0] + 100, box[1] + 22)
    time.sleep(0.4)
    press(s, 'space')
    check('B: click on header then first Space pauses', eventually(lambda: status() == 'Paused', 3), str(status()))
    press(s, 'space')
    check('B: second Space resumes', eventually(lambda: status() == 'Playing', 3), str(status()))
    # buttons then Space
    for name in ('next', 'prev'):
      click_btn(s, box, name)
      time.sleep(1.5)
      before = status()
      press(s, 'space')
      time.sleep(0.6)
      after = status()
      check(f'B: Space after clicking {name} toggles pause (not activates {name})',
            before != after,
            f'{before}->{after}, played={app.played()}')
      if after == 'Paused':
        press(s, 'space')
        time.sleep(0.6)
    n_played = len(app.played())
    press(s, 'space')
    time.sleep(0.6)
    check('B: Space after Previous/Next did not change track', len(app.played()) == n_played, str(app.played()))
    if status() == 'Paused':
      press(s, 'space')
      time.sleep(0.6)
    click_btn(s, box, 'stop')
    check('B: Stop -> MPRIS Paused at 0', eventually(lambda: status() == 'Paused' and (position() or 0.0) < 1.0, 3), f'{status()} {position()}')
    press(s, 'space')
    check('B: Space after Stop plays again (focus is not on the Stop button)', eventually(lambda: status() == 'Playing', 3), str(status()))
    check('B: Space after Stop does not crash or hang the app', app.alive())
    app.handover(FOLDER + '/v2.mp4')
    check('B: reopening after Stop plays', eventually(lambda: status() == 'Playing', 8), str(status()))
    time.sleep(2)
    s.click(box[0] + 100, box[1] + 22)
    time.sleep(0.3)
    # preferences
    open_prefs(s, box, page=0)
    check('B: preferences open', prefs_open(s))
    close_prefs(s)
    time.sleep(0.5)
    check('B: preferences closed', not prefs_open(s))
    before = status()
    press(s, 'space')
    time.sleep(0.6)
    check('B: Space after closing Preferences pauses', before == 'Playing' and status() == 'Paused', f'{before}->{status()}')
    press(s, 'space')
    time.sleep(0.6)
    # 3. fullscreen
    press(s, 'Return')
    time.sleep(2)
    s.shot('focus-fs')
    check('B: still playing in fullscreen', status() == 'Playing', str(status()))
    press(s, 'space')
    check('B: Space in fullscreen pauses', eventually(lambda: status() == 'Paused', 3), str(status()))
    press(s, 'space')
    time.sleep(0.5)
    press(s, 'Escape')
    time.sleep(1.5)
    box = window_box(s)
    found = tab_tests(s, app, box)
    activate(s, app, box, found)
  finally:
    app.stop()


def tab_tests(s, app, box):
  s.click(box[0] + 100, box[1] + 22)
  time.sleep(0.3)
  if status() == 'Playing':
    press(s, 'space')       # paused: the bar stays visible
    time.sleep(0.6)
  wake(s)
  time.sleep(0.3)
  base = s.image()
  found = {}
  for i in range(1, 9):
    press(s, 'Tab')
    time.sleep(0.4)
    cols = ring_cols(s, box, base)
    # ring on one button: contiguous cluster near a DESK offset
    centre = (cols[0] + cols[-1]) / 2 if cols else None
    near = [n for n, off in DESK.items() if centre is not None and abs(centre - off) < 12]
    print(f'Tab {i}: diff cols {cols[:3]}..{cols[-3:]} ({len(cols)}), near {near}', flush=True)
    s.shot(f'focus-tab{i}')
    if near and len(near) == 1 and near[0] not in found:
      found[near[0]] = i
    if len(found) == 6:
      break
  print('found', found, flush=True)
  check('Tab reaches transport buttons with a visible focus ring', len(found) >= 4, str(found))
  return found


def activate(s, app, box, found):
  # Tab back to the play button from a clean state
  if 'play' not in found:
    check('Tab: play button reachable', False)
    return
  # focus is on Stop after the last Tab (8): Shift+Tab three times reaches Play
  for _ in range(3):
    press(s, 'Shift_L', 'Tab')
    time.sleep(0.3)
  s.shot('focus-on-play')
  before = status()
  press(s, 'space')
  time.sleep(0.6)
  check('Tab to Play, Space toggles pause (the player takes the key, FR-18)', before != status(), f'{before}->{status()}')
  mid = status()
  windowed = window_box(s)
  press(s, 'Return')
  time.sleep(1.5)
  check('Enter on the focused Play button is the fullscreen key, not a click (FR-18.5)',
        status() == mid and window_box(s) != windowed, f'{mid}->{status()}')
  s.shot('focus-after-enter')
  press(s, 'Return')
  time.sleep(1.0)


def main():
  s = Session(SHOTS)
  try:
    run(s)
  finally:
    s.close()
  finish()


main()
