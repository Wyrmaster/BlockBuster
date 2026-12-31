"""FR-19 to FR-21 scenario (T-67): a 200-entry playlist keeps its scroll position (double click far down, Next and
Previous, hide and show, remove, reorder by dragging), scrolls an off-screen current entry into view, F6 toggles the
panel from the focus of the seek bar and of a row, and the window title names the current video on desktop and phone
width. File drops from a file manager cannot be injected by the harness; they are covered by unit tests.

The current entry is found on screenshots as the blue (accent) row text; rows are 38 px high, the first at +117.

Run: GUI_TEST_TIMEOUT=400 RELEASE=1 tools/gui-test.sh tools/gui-test/playlistscroll_scenario.py [screenshot dir]
"""
import os
import shutil
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403

COUNT = 200
ROW_H = 38
FIRST_ROW = 117      # centre of the first row below the window's top edge
LIST_TOP, LIST_BOTTOM = 100, 420   # visible rows (centres) from the window's top edge at 1000x640


def make_folder():
  folder = os.path.join(os.environ['TMPDIR'], 'long')
  os.makedirs(folder)
  first = os.path.join(folder, 'clip001.mp4')
  shutil.copyfile(MEDIA + '/folder/v10.mp4', first)
  for number in range(2, COUNT + 1):
    os.link(first, os.path.join(folder, f'clip{number:03d}.mp4'))
  return folder


def accent_clusters(s, box, img=None):
  """The accent coloured text lines in the panel as (centre y relative to the window top, pixel count)."""
  img = img or s.image()
  px = img.load()
  rows = {}
  for y in range(box[1] + 100, box[3] - 5):
    count = sum(1 for x in range(box[2] - 250, box[2] - 130, 2) if px[x, y][2] > px[x, y][0] + 70 and px[x, y][2] > 120)
    if count:
      rows[y] = count
  clusters, current = [], []
  for y in sorted(rows):
    if current and y - current[-1] > 4:
      clusters.append(current)
      current = []
    current.append(y)
  if current:
    clusters.append(current)
  return [((c[0] + c[-1]) / 2 - box[1], sum(rows[y] for y in c)) for c in clusters]


def accent_y(s, box, img=None):
  """The centre y of the accent coloured row text (the biggest cluster), or None."""
  clusters = accent_clusters(s, box, img)
  return max(clusters, key=lambda c: c[1])[0] if clusters else None


def panel_open(s, box):
  return brightness(s, box[2] - 120, box[3] - 200) > 150


def near(value, wanted, tolerance=8):
  return value is not None and abs(value - wanted) <= tolerance


def title(app):
  lines = [line.split('title ', 1)[1].strip() for line in app.log if ' title ' in line]
  return lines[-1] if lines else None


def drag_row(s, x, y0, y1):
  """A slow drag: press, wait, move in steps, wait, release (a fast one may not start a drag on a loaded machine)."""
  s.move(x, y0)
  s.button(True)
  time.sleep(0.3)
  steps = 14
  for step in range(1, steps + 1):
    s.move(x, y0 + (y1 - y0) * step / steps)
    time.sleep(0.05)
  time.sleep(0.3)
  s.button(False)


def settle(s, app, box):
  """Waits until no more clips start (the keys of a burst are handled late on a loaded machine) and the accent row
  stands still."""
  last = (len(app.played()), accent_y(s, box))
  stable = 0
  while stable < 3:
    time.sleep(0.7)
    now = (len(app.played()), accent_y(s, box))
    stable = stable + 1 if now == last else 0
    last = now


def row_y(box, index_in_view):
  return box[1] + FIRST_ROW + ROW_H * index_in_view


def open_panel(s, box):
  focus(s, box)
  press(s, 'F6')
  eventually(lambda: panel_open(s, box), 3)
  time.sleep(0.6)


def scroll_far(s, box):
  s.move(box[2] - 200, box[1] + 400)
  s.wheel(40)
  time.sleep(0.8)


def desktop(s):
  folder = make_folder()
  app = App('pls', 1000, 640).start(folder)
  try:
    check('playing the first clip', eventually(lambda: app.played()[:1] == ['clip001.mp4'], 15), str(app.played()))
    check('title names the first clip', eventually(lambda: title(app) == 'clip001 \u2014 BlockBuster', 3), str(title(app)))
    time.sleep(2)
    box = stable_box(s)
    open_panel(s, box)
    check('F6 shows the panel', panel_open(s, box))
    check('the first clip is the accent row at the top', near(accent_y(s, box), FIRST_ROW), str(accent_y(s, box)))
    scroll_far(s, box)
    s.shot('pls-1-scrolled')
    check('far down the current entry is out of view', accent_y(s, box) is None)
    # FR-21: double click an entry far down: it plays and the list stays
    at = row_y(box, 6)
    s.click(box[2] - 230, at, count=2)
    check('double click starts that entry', eventually(lambda: app.played()[-1:] != ['clip001.mp4'] and len(app.played()) == 2, 6),
          str(app.played()))
    time.sleep(1.2)
    s.shot('pls-2-after-doubleclick')
    first = app.played()[-1]
    first_y = accent_y(s, box)
    check('the list stayed where it was: the new entry is the accent row under the pointer',
          near(first_y, at - box[1], 19), f'{first} {first_y} clicked {at - box[1]}')
    check('title follows the double click', title(app) == first.replace('.mp4', '') + ' \u2014 BlockBuster', str(title(app)))
    # Next / Previous inside the view do not scroll; at the edge the list scrolls just far enough
    press(s, 'n')
    time.sleep(1.0)
    s.shot('pls-2b-next')
    check('Next inside the view: the marker moves one row, no scroll', near(accent_y(s, box), first_y + ROW_H),
          str(accent_clusters(s, box)))
    for _ in range(8):
      press(s, 'n')
      time.sleep(0.5)
    settle(s, app, box)
    s.shot('pls-3-next-at-bottom')
    y = accent_y(s, box)
    check('Next past the bottom scrolls the new entry into view (fully visible)', y is not None and 480 < y <= 640, str(y))
    for _ in range(14):
      press(s, 'p')
      time.sleep(0.5)
    settle(s, app, box)
    y = accent_y(s, box)
    check('Previous past the top scrolls the entry into view', y is not None and y > LIST_TOP - 10, str(y))
    before = accent_y(s, box)
    # off-screen current: scroll away, then Next scrolls it into view
    scroll_far(s, box)
    off = accent_y(s, box)
    press(s, 'n')
    time.sleep(1.2)
    s.shot('pls-4-next-from-offscreen')
    check('Next with the current entry off screen reveals the new current entry', off is None and accent_y(s, box) is not None,
          f'{off} -> {accent_y(s, box)}')
    # F6 from the focus of the seek bar keeps the scroll position when the panel is shown again
    marker = accent_y(s, box)
    wake(s)
    s.click(box[0] + 300, box[3] - 34)
    press(s, 'F6')
    time.sleep(0.8)
    check('F6 hides the panel with the focus on the seek bar', not panel_open(s, box))
    press(s, 'F6')
    time.sleep(1.0)
    check('F6 shows it again', panel_open(s, box))
    check('hiding and showing keeps the scroll position (AC-21.4)', near(accent_y(s, box), marker), f'{marker} -> {accent_y(s, box)}')
    for _ in range(6):
      press(s, 'n')
      time.sleep(0.5)
    settle(s, app, box)
    # remove an entry above the current one: the list does not jump
    marker = accent_y(s, box)
    played = len(app.played())
    s.click(box[2] - 31, box[1] + marker - 2 * ROW_H)
    time.sleep(1.2)
    s.shot('pls-5-removed')
    check('removing a row above keeps the scroll: the current row moved up by one row only',
          near(accent_y(s, box), marker - ROW_H), f'{marker} -> {accent_y(s, box)}')
    check('removing another row did not restart playback', len(app.played()) == played, f'{played} {len(app.played())}')
    # reorder by dragging: the row two above the current goes below the current row
    marker = accent_y(s, box)
    played = len(app.played())
    wanted = marker - ROW_H
    drag_row(s, box[2] - 250, box[1] + marker - 2 * ROW_H, box[1] + marker + 12)
    # The drop is handled once the button is up. Only when nothing at all happened within 5 s is it tried once more;
    # a second drag never starts while the first one could still land.
    if not eventually(lambda: not near(accent_y(s, box), marker, 4), 5):
      print('  INFO the first drag did nothing; dragging again', flush=True)
      drag_row(s, box[2] - 250, box[1] + marker - 2 * ROW_H, box[1] + marker + 12)
      eventually(lambda: not near(accent_y(s, box), marker, 4), 5)
    time.sleep(1.5)
    s.shot('pls-6-dragged')
    check('dragging a row above the current one below it keeps playback running', len(app.played()) == played and status() == 'Playing',
          f'{played} {len(app.played())} {status()}')
    check('after the drag the current row moved up one row and the list did not jump',
          near(accent_y(s, box), marker - ROW_H), f'{marker} -> {accent_y(s, box)}')
    check('title unchanged by the reorder', title(app) == first_after(app), str(title(app)))
    press(s, 'n')
    time.sleep(1.0)
    check('Next follows the new order (a clip plays, the app lives)', app.alive() and len(app.played()) == played + 1, str(app.played()[-3:]))
  finally:
    print(app.tail(), flush=True)
    app.stop()


def first_after(app):
  """The title the last played file should have."""
  return app.played()[-1].replace('.mp4', '') + ' \u2014 BlockBuster'


def phone(s):
  folder = os.path.join(os.environ['TMPDIR'], 'long')
  app = App('pls-phone', 360, 640).start(folder + '/clip003.mp4')
  try:
    check('phone: playing', eventually(lambda: app.played()[:1] == ['clip003.mp4'], 15), str(app.played()))
    time.sleep(2)
    box = stable_box(s)
    wake(s)
    s.shot('pls-phone-title')
    check('phone: the window title names the video', title(app) == 'clip003 \u2014 BlockBuster', str(title(app)))
    focus(s, box)
    press(s, 'n')
    check('phone: Next changes the title', eventually(lambda: title(app) == 'clip004 \u2014 BlockBuster', 4), str(title(app)))
    press(s, 'F6')
    time.sleep(1.0)
    s.shot('pls-phone-panel')
  finally:
    print(app.tail(), flush=True)
    app.stop()


s = Session(SHOTS)
try:
  desktop(s)
  phone(s)
finally:
  s.close()
finish()
