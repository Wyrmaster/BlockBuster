"""FR-12 scenario: the transport buttons at desktop width and at 360 px phone width (every button, enabled states at
the list ends, Stop incl. a quick Stop right after opening one file, Stop rewinds to 0 and pauses), tooltips and menu entries.
State is read from the debug log ("playing <file>"), MPRIS (status, position) and the resume file.

Run: RELEASE=1 tools/gui-test.sh tools/gui-test/buttons_scenario.py [screenshot dir]
"""
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403

FOLDER = MEDIA + '/folder'
# button x offsets from the window's left edge at desktop width, and at phone width; the bar y is bottom - 34
DESK = {'prev': 40, 'back': 76, 'play': 112, 'fwd': 148, 'next': 184, 'stop': 220}
PHONE = {'prev': 35, 'play': 71, 'next': 107}


def click_btn(s, box, offsets, name):
  wake(s)
  s.click(box[0] + offsets[name], box[3] - 34)
  time.sleep(0.5)


def pos():
  return position() or 0.0


def desktop_run(s):
  app = App('btn-desk', 1000, 640).start(FOLDER + '/v2.mp4')
  try:
    check('opening v2 queues the folder, v2 plays first', eventually(lambda: app.played()[:1] == ['v2.mp4']), str(app.played()))
    time.sleep(3)
    box = window_box(s)
    wake(s)
    s.shot('btn-desk-1')
    check('playing at start', status() == 'Playing', str(status()))
    # Next / Previous through the folder (natural order: v1 v2 v3 v4 v5 v10)
    click_btn(s, box, DESK, 'next')
    check('Next button -> v3', eventually(lambda: app.played()[-1:] == ['v3.mp4']), str(app.played()))
    click_btn(s, box, DESK, 'prev')
    check('Previous button -> v2', eventually(lambda: app.played()[-1:] == ['v2.mp4']), str(app.played()))
    click_btn(s, box, DESK, 'prev')
    click_btn(s, box, DESK, 'prev')  # at v1: disabled, must do nothing
    time.sleep(0.8)
    check('Previous at list start is disabled (no further load)', app.played()[-2:] == ['v2.mp4', 'v1.mp4'], str(app.played()))
    wake(s)
    s.shot('btn-desk-first')
    # Forward / Back by 10 s
    time.sleep(2)
    p0 = pos()
    click_btn(s, box, DESK, 'fwd')
    time.sleep(0.8)
    p1 = pos()
    check('Forward 10 s button seeks about +10 s', 8.5 <= p1 - p0 <= 12.5, f'{p0:.1f} -> {p1:.1f}')
    click_btn(s, box, DESK, 'back')
    time.sleep(0.8)
    p2 = pos()
    check('Back 10 s button seeks about -10 s', 8.0 <= p1 - p2 <= 12.5, f'{p1:.1f} -> {p2:.1f}')
    # Back at the very start clamps at 0, no error
    click_btn(s, box, DESK, 'back')
    click_btn(s, box, DESK, 'back')
    time.sleep(0.5)
    check('Back near the start clamps at 0 and keeps playing', pos() < 3 and status() == 'Playing', f'{pos():.1f} {status()}')
    # Play/Pause
    click_btn(s, box, DESK, 'play')
    check('Play/Pause button pauses', eventually(lambda: status() == 'Paused'), str(status()))
    wake(s)
    s.shot('btn-desk-paused')
    click_btn(s, box, DESK, 'play')
    check('Play/Pause button plays again', eventually(lambda: status() == 'Playing'), str(status()))
    # Stop
    click_btn(s, box, DESK, 'fwd')
    click_btn(s, box, DESK, 'fwd')
    click_btn(s, box, DESK, 'fwd')
    click_btn(s, box, DESK, 'fwd')
    time.sleep(1)
    stopped_at = pos()
    click_btn(s, box, DESK, 'stop')
    time.sleep(1)
    # after Stop the file stays loaded and paused at 0: the Play button shows the Play icon and is enabled
    time.sleep(0.5)
    wake(s)
    img = s.image()
    crop = img.crop((box[0] + DESK['play'] - 14, box[3] - 34 - 14, box[0] + DESK['play'] + 14, box[3] - 34 + 14))
    crop.resize((112, 112)).save(os.path.join(SHOTS, 'btn-stopped-play-crop.png'))
    px = crop.load()
    lum = [sum(px[x, y][:3]) / 3 for x in range(crop.width) for y in range(crop.height)]
    light = [v for v in lum if v > 60]
    peak = max(lum)
    left_half = sum(1 for x in range(crop.width // 2) for y in range(crop.height) if sum(px[x, y][:3]) / 3 > 60)
    right_half = sum(1 for x in range(crop.width // 2, crop.width) for y in range(crop.height) if sum(px[x, y][:3]) / 3 > 60)
    print(f'play button after Stop: lit={len(light)} peak={peak:.0f} left={left_half} right={right_half}', flush=True)
    cols = [any(sum(px[x, y][:3]) / 3 > 60 for y in range(crop.height)) for x in range(crop.width)]
    gaps = sum(1 for i in range(1, len(cols) - 1) if cols[i - 1] and not cols[i] and any(cols[i + 1:]))
    check('after Stop the Play button shows the Play icon (a triangle, no pause bars)', gaps == 0 and len(light) > 0 or peak < 60, f'gaps={gaps} lit={len(light)}')
    check('Stop: status Paused (file stays loaded), window still there', eventually(lambda: status() == 'Paused') and app.alive(), str(status()))
    check('Stop: position is back at the very first position', eventually(lambda: pos() < 0.5), f'{pos():.2f}')
    wake(s)
    s.shot('btn-desk-stopped')
    resume = app.resume().get('v1.mp4')
    check('Stop does not keep the old position for resume', resume is None or resume['position'] < 1, f'{resume} vs {stopped_at:.1f}')
    n = len(app.played())
    click_btn(s, box, DESK, 'stop')
    check('Stop twice: still Paused at 0, nothing loaded', status() == 'Paused' and pos() < 0.5 and len(app.played()) == n, f'{status()} {pos():.2f}')
    click_btn(s, box, DESK, 'play')
    check('Play after Stop plays from 0 without a new load', eventually(lambda: status() == 'Playing') and len(app.played()) == n, f'{status()} {pos():.2f}')
    time.sleep(1.5)
    check('playing on from the start after Stop', 0.5 < pos() < 6, f'{pos():.2f}')
    s.shot('btn-desk-stopped2')
    # reopening the stopped file (second start hands over) starts it from the beginning, no resume
    click_btn(s, box, DESK, 'stop')
    before = app.count('resuming')
    subprocess.run([os.environ['BB_BINARY'], FOLDER + '/v1.mp4'], env=dict(os.environ, GTK_A11Y='none', GDK_DEBUG='no-portals', XDG_DATA_HOME=app.data_dir, XDG_CONFIG_HOME=os.path.join(app.home, 'config')), timeout=20)
    check('reopening after Stop plays from the start (no resume)', eventually(lambda: app.played()[-1:] == ['v1.mp4'] and status() == 'Playing', 8) and app.count('resuming') == before, str(app.played()[-2:]))
    time.sleep(2)
    check('after reopen the position is near the start', pos() < 8, f'{status()} {pos():.1f}')
    wake(s)
    s.shot('btn-desk-reopened')
    # last item: v10 -> Next disabled
    for _ in range(7):
      click_btn(s, box, DESK, 'next')
      time.sleep(0.6)
    check('walking Next reaches v10, last one', app.played()[-1:] == ['v10.mp4'], str(app.played()[-6:]))
    wake(s)
    s.shot('btn-desk-last')
    n = len(app.played())
    click_btn(s, box, DESK, 'next')
    time.sleep(0.8)
    check('Next at list end is disabled (no load)', len(app.played()) == n)
    # tooltips: hover and screenshot
    for name in ('prev', 'back', 'play', 'fwd', 'next', 'stop'):
      s.move(box[0] + DESK[name], box[3] - 34)
      s.move_by(1, 0)
      time.sleep(1.6)
      s.shot('btn-tip-' + name)
  finally:
    print(app.tail(), flush=True)
    app.stop()


def quick_stop(s):
  """Stop right after opening one file, before the folder listing could return: nothing may crash or restart."""
  for delay in (0.0, 0.15, 0.4):
    app = App('btn-quick', 1000, 640).start(FOLDER + '/v3.mp4')
    try:
      end = time.time() + 15
      while not app.played() and time.time() < end:
        time.sleep(0.05)
      time.sleep(delay)
      box = stable_box(s)
      wake(s)
      s.move(box[0] + DESK['stop'], box[3] - 34)
      s.move_by(1, 0)
      time.sleep(0.25)
      s.click(box[0] + DESK['stop'], box[3] - 34)
      time.sleep(2.5)
      played = app.played()
      check(f'quick Stop ({delay}s after open): alive, no restart of playback', app.alive() and played == ['v3.mp4'], str(played))
      check(f'quick Stop ({delay}s after open): status Paused at the start', eventually(lambda: status() == 'Paused') and pos() < 1, f'{status()} {pos():.4f}')
      s.shot(f'btn-quick-{delay}')
    finally:
      app.stop()


def phone_run(s):
  app = App('btn-phone', 360, 640).start(FOLDER + '/v2.mp4')
  try:
    check('phone: v2 plays', eventually(lambda: app.played()[:1] == ['v2.mp4']), str(app.played()))
    time.sleep(3)
    box = window_box(s)
    check('phone: window is 360 wide', abs((box[2] - box[0] + 1) - 360) <= 2, str(box))
    wake(s)
    s.shot('btn-phone-1')
    click_btn(s, box, PHONE, 'next')
    check('phone: Next -> v3', eventually(lambda: app.played()[-1:] == ['v3.mp4']), str(app.played()))
    click_btn(s, box, PHONE, 'prev')
    check('phone: Previous -> v2', eventually(lambda: app.played()[-1:] == ['v2.mp4']), str(app.played()))
    click_btn(s, box, PHONE, 'play')
    check('phone: Play/Pause pauses', eventually(lambda: status() == 'Paused'), str(status()))
    click_btn(s, box, PHONE, 'play')
    check('phone: Play/Pause plays', eventually(lambda: status() == 'Playing'), str(status()))
    # overflow (hamburger) menu at header x = left + 222
    wake(s)
    s.click(box[0] + 222, box[1] + 22)
    time.sleep(0.8)
    s.shot('btn-phone-menu')
    s.key('Escape')
    time.sleep(0.4)
  finally:
    print(app.tail(), flush=True)
    app.stop()


s = Session(SHOTS)
try:
  desktop_run(s)
  quick_stop(s)
  phone_run(s)
finally:
  s.close()
finish()
