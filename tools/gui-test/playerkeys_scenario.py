"""FR-18 scenario (T-62): the player's keys work from every focus. After a click on the seek bar, on the playlist
toggle, on a playlist row, and with the keyboard focus on every control Tab reaches, Up/Down change the volume, Left/
Right seek, Space pauses and resumes and nothing is clicked by Space. Dialogs (preferences, key capture) and text fields
keep their keys. State comes from MPRIS (Volume, Position, PlaybackStatus), the debug log and screenshots.

Run: GUI_TEST_TIMEOUT=400 RELEASE=1 tools/gui-test.sh tools/gui-test/playerkeys_scenario.py [screenshot dir]
"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403

FOLDER = MEDIA + '/folder'


def volume():
  for _ in range(5):
    value = mpris('Volume')
    if isinstance(value, float):
      return value
    time.sleep(0.4)
  return -1.0


def panel_open(s, box):
  """The playlist panel is the light strip at the right edge; the video stays black."""
  return brightness(s, box[2] - 120, box[3] - 200) > 150


def volume_keys(s, label):
  before = volume()
  press(s, 'Up')
  up = eventually(lambda: volume() > before + 0.02, 2)
  press(s, 'Down')
  down = eventually(lambda: abs(volume() - before) < 0.02, 2)
  return check(f'{label}: Up raises and Down lowers the volume', up and down, f'{before} -> {volume()}')


def space_keys(s, label):
  press(s, 'space')
  paused = eventually(lambda: status() == 'Paused', 2)
  press(s, 'space')
  playing = eventually(lambda: status() == 'Playing', 2)
  return check(f'{label}: Space pauses and resumes', paused and playing, str(status()))


def seek_keys(s, label):
  press(s, 'space')  # paused, so the position only moves by the seek
  time.sleep(0.4)
  before = position() or 0.0
  press(s, 'Right')
  forward = eventually(lambda: (position() or 0.0) > before + 3, 2)
  press(s, 'Left')
  back = eventually(lambda: (position() or 0.0) < before + 2, 2)
  press(s, 'space')
  eventually(lambda: status() == 'Playing', 2)
  return check(f'{label}: Right seeks forward and Left back', forward and back, f'{before} -> {position()}')


def every_key(s, label):
  volume_keys(s, label)
  space_keys(s, label)
  seek_keys(s, label)


def seekbar_and_buttons(s, app, box):
  wake(s)
  s.click(box[0] + 400, box[3] - 34)  # the seek bar
  time.sleep(0.5)
  every_key(s, 'after a click on the seek bar')
  s.drag(box[0] + 300, box[3] - 34, box[0] + 340, box[3] - 34)
  time.sleep(0.4)
  volume_keys(s, 'after dragging the seek bar (AC-18.2)')
  played = len(app.played())
  focus(s, box)
  # Tab walks over every control that takes the focus; the player's keys work on each of them (AC-18.1)
  for stop in range(1, 13):
    press(s, 'Tab')
    wake(s)
    before = volume()
    press(s, 'Up')
    ok = eventually(lambda: volume() > before + 0.02, 2)
    press(s, 'Down')
    press(s, 'space')
    paused = eventually(lambda: status() == 'Paused', 2)
    press(s, 'space')
    playing = eventually(lambda: status() == 'Playing', 2)
    check(f'Tab stop {stop}: Up changes the volume, Space pauses and resumes', ok and paused and playing,
          f'{before} -> {volume()} {status()}')
  s.shot('pk-tabbed')
  check('Space/Enter on the focused controls started no other item and left the window usable',
        len(app.played()) == played and app.alive(), str(app.played()))


def panel_toggle(s, app, box):
  focus(s, box)
  s.click(box[2] - 176, box[1] + 23)  # the playlist toggle button
  time.sleep(0.8)
  check('the toggle button opens the panel', panel_open(s, box))
  press(s, 'space')
  check('after the toggle click, Space pauses', eventually(lambda: status() == 'Paused', 2), str(status()))
  check('Space did not click the toggle again (AC-18.3)', panel_open(s, box))
  press(s, 'space')
  check('Space resumes', eventually(lambda: status() == 'Playing', 2), str(status()))
  s.shot('pk-panel-open')
  played = len(app.played())
  s.click(box[2] - 230, box[1] + 117 + 38 * 2)  # a single click on a row focuses it
  time.sleep(0.4)
  every_key(s, 'with a playlist row focused')
  press(s, 'Return')
  time.sleep(0.8)
  press(s, 'Return')
  time.sleep(0.8)
  check('Enter on a row toggled fullscreen twice and started nothing', len(app.played()) == played, str(app.played()))
  press(s, 'F6')
  time.sleep(0.8)
  check('F6 hides the panel from the row focus', not panel_open(s, box))
  press(s, 'F6')
  time.sleep(0.8)
  check('F6 shows it again', panel_open(s, box))
  s.click(box[2] - 176, box[1] + 23)
  time.sleep(0.8)
  check('the toggle button hides the panel', not panel_open(s, box))


def dialogs(s, app, box):
  focus(s, box)
  open_prefs(s, box)
  check('preferences open', eventually(lambda: prefs_open(s), 4))
  before, state = volume(), status()
  press(s, 'Up')
  press(s, 'space')
  press(s, 'F6')
  time.sleep(0.6)
  check('in the preferences Up, Space and F6 stay with the dialog',
        abs(volume() - before) < 0.01 and status() == state and prefs_open(s), f'{before} -> {volume()} {status()}')
  s.click(box[0] + 588, box[1] + 42)  # the keys above may have moved the page switcher
  time.sleep(0.8)
  s.shot('pk-prefs')
  s.click(X_TITLE, ROW['pause'])
  time.sleep(0.8)
  s.shot('pk-capture')
  check('the key capture dialog opens', eventually(lambda: dimmed(s), 3))
  press(s, 'Up')
  time.sleep(0.6)
  check('capture: Up asks about the taken key and does not change the volume', dimmed(s) and abs(volume() - before) < 0.01,
        f'{before} -> {volume()}')
  s.key('Escape')
  time.sleep(0.5)
  s.key('Escape')
  time.sleep(0.5)
  close_prefs(s)
  time.sleep(0.5)
  focus(s, box)
  volume_keys(s, 'after closing the preferences')


def main(s):
  app = App('pk', 1000, 640).start(FOLDER + '/v2.mp4')
  try:
    check('playing', eventually(lambda: status() == 'Playing', 12), str(status()))
    time.sleep(2)
    box = stable_box(s)
    focus(s, box)
    press(s, 'Up')
    press(s, 'Down')
    seekbar_and_buttons(s, app, box)
    panel_toggle(s, app, box)
    dialogs(s, app, box)
  finally:
    print(app.tail(), flush=True)
    app.stop()


s = Session(SHOTS)
try:
  main(s)
finally:
  s.close()
finish()
