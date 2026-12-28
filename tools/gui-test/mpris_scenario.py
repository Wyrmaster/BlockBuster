"""MPRIS transport scenario (Stop behaves like the Stop button: Paused at position 0, file stays loaded; Play / PlayPause resume from 0;
CanGoNext / CanGoPrevious at the list ends and with repeat all; Next / Previous at the edges do not crash).
Needs ~/.cache/bb-tester-new/folder (v1..v5, v10).
Run: RELEASE=1 tools/gui-test.sh tools/gui-test/mpris_scenario.py [screenshot dir]
"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403

FOLDER = MEDIA + '/folder'


def call(method):
  return mpris(method=method, args=None)


def flags():
  return mpris('CanGoPrevious'), mpris('CanGoNext')


def start_screen(s, box):
  """True when the window shows no video: the clip tiles are black/white, the start screen is the light theme."""
  img = s.image()
  return brightness(s, box[0] + 500, box[1] + 300, img) > 200


def run(s):
  app = App('mpris', 1000, 640).start(FOLDER + '/v2.mp4')
  try:
    box = window_box(s)
    s.move(box[0] + 300, box[1] + 300)
    check('v2 plays first, Playing', eventually(lambda: app.played()[:1] == ['v2.mp4'] and status() == 'Playing', 15),
          f'{app.played()} {status()}')
    time.sleep(1.5)
    check('flags in the middle of the list: previous and next', flags() == (True, True), str(flags()))
    # pause / resume with a file loaded
    call('PlayPause')
    check('PlayPause pauses', eventually(lambda: status() == 'Paused'), str(status()))
    call('PlayPause')
    check('PlayPause resumes', eventually(lambda: status() == 'Playing'), str(status()))
    call('Pause')
    check('Pause pauses', eventually(lambda: status() == 'Paused'), str(status()))
    call('Play')
    check('Play resumes', eventually(lambda: status() == 'Playing'), str(status()))
    n = len(app.played())
    call('Play')
    time.sleep(1)
    check('Play while playing: still the same item, Playing', status() == 'Playing' and len(app.played()) == n,
          f'{status()} {app.played()}')
    # Stop
    call('Pause')
    eventually(lambda: status() == 'Paused')
    call('Stop')
    check('Stop: PlaybackStatus Paused (file stays loaded)', eventually(lambda: status() == 'Paused', 4), str(status()))
    check('Stop: Position is back at 0', eventually(lambda: (mpris('Position') or 0) < 500000, 4), str(mpris('Position')))
    time.sleep(1.5)
    check('Stop: still Paused after 1.5 s, nothing restarted', status() == 'Paused' and app.alive(), str(status()))
    s.shot('mpris-stopped')
    check('Stop: the app did not load another file', app.played() == ['v2.mp4'], str(app.played()))
    check('Stop: the playlist is untouched (flags unchanged)', flags() == (True, True), str(flags()))
    call('Stop')
    time.sleep(0.5)
    check('Stop twice: still Paused, alive', status() == 'Paused' and app.alive(), str(status()))
    # Play after Stop resumes the same item from 0
    call('Play')
    check('Play after Stop plays the same item from 0', eventually(lambda: status() == 'Playing', 5) and app.played() == ['v2.mp4'] and (mpris('Position') or 0) < 6000000,
          f'{app.played()} {status()} {mpris("Position")}')
    call('Next')
    check('Next after Play goes to v3', eventually(lambda: app.played()[-1:] == ['v3.mp4'] and status() == 'Playing', 10), str(app.played()))
    call('Stop')
    eventually(lambda: status() == 'Paused')
    time.sleep(1)
    call('PlayPause')
    check('PlayPause after Stop resumes from 0 without a new load', eventually(lambda: status() == 'Playing') and app.played()[-1:] == ['v3.mp4'] and len(app.played()) == 2,
          f'{app.played()} {status()}')
    call('Previous')
    check('Previous: v2', eventually(lambda: app.played()[-1:] == ['v2.mp4'], 8), str(app.played()))
    for _ in range(2):
      call('Previous')
      time.sleep(0.8)
    check('Previous at the start: no crash', app.alive(), str(app.played()))
    # walk to the end
    for _ in range(8):
      call('Next')
      time.sleep(0.8)
    check('Next x8: last item is v10', app.played()[-1:] == ['v10.mp4'], str(app.played()[-4:]))
    time.sleep(1)
    check('flags at the last item: previous, no next', flags() == (True, False), str(flags()))
    n = len(app.played())
    call('Next')
    call('Next')
    time.sleep(1)
    check('Next at the end (repeat off): no crash, nothing loaded', app.alive() and len(app.played()) == n and status() == 'Playing',
          f'{status()} {app.played()[-3:]}')
    # repeat all via the playlist panel
    s.move(600, 300)
    time.sleep(0.5)
    right, top = box[2], box[1]
    s.click(right - 176, top + 23)
    time.sleep(1)
    s.shot('mpris-panel')
    s.click(right - 63, top + 70)  # repeat one
    s.click(right - 63, top + 70)  # repeat all
    time.sleep(1)
    check('repeat all at the last item: CanGoNext true', eventually(lambda: mpris('CanGoNext') is True), str(flags()))
    call('Next')
    check('Next at the last item with repeat all wraps to v1', eventually(lambda: app.played()[-1:] == ['v1.mp4'], 8), str(app.played()[-3:]))
    time.sleep(1)
    check('repeat all at the first item: CanGoPrevious true', flags()[0] is True, str(flags()))
    call('Previous')
    check('Previous at the first item with repeat all wraps to v10', eventually(lambda: app.played()[-1:] == ['v10.mp4'], 8), str(app.played()[-3:]))
    # Stop and flags with repeat all
    call('Stop')
    check('Stop with repeat all: Paused', eventually(lambda: status() == 'Paused'), str(status()))
    call('Next')
    check('Next after Stop plays the next item', eventually(lambda: app.played()[-1:] == ['v1.mp4'] and status() == 'Playing', 8), f'{status()} {app.played()[-2:]}')
    check('alive', app.alive())
    check('no panic in the log', not any('panic' in l.lower() for l in app.log), app.tail(400))
  finally:
    app.stop()


s = Session(SHOTS)
try:
  run(s)
finally:
  s.close()
finish()
