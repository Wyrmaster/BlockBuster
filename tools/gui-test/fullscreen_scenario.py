"""AC-7.4 scenario: in fullscreen the pointer and the controls hide after 3 s without movement and come back on
movement. The harness embeds the pointer in the screenshots (ScreenCast cursor-mode 1), so a pointer that stays
visible shows as a difference around its position. The video is paused (static picture) so that the only changes
between two screenshots are the pointer and the controls. Private XDG dirs.

Run: tools/gui-test.sh tools/gui-test/fullscreen_scenario.py [screenshot dir]
"""
import os
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import Session  # noqa: E402

SHOTS = os.environ['BB_SHOTS']
results = []


def check(name, ok, detail=''):
  results.append(ok)
  print(('PASS ' if ok else 'FAIL ') + name + (f'  ({detail})' if detail else ''), flush=True)


def diff(a, b, box):
  """Number of pixels in `box` that differ clearly between two images."""
  x0, y0, x1, y1 = box
  count = 0
  for y in range(y0, y1):
    for x in range(x0, x1):
      if sum(abs(p - q) for p, q in zip(a.getpixel((x, y))[:3], b.getpixel((x, y))[:3])) > 60:
        count += 1
  return count


def run(s):
  time.sleep(4)
  s.click(760, 237)
  time.sleep(0.5)
  s.key('Shift_L')
  time.sleep(0.5)
  s.key('Return')  # fullscreen
  time.sleep(2)
  s.key('space')  # pause: static picture
  time.sleep(1)
  s.move(1000, 600)
  s.move(1010, 610)
  shown = s.image('fs-shown')
  s.shot('fs-shown')
  time.sleep(4.5)
  hidden = s.image('fs-hidden')
  s.shot('fs-hidden')
  pointer = (1000, 600, 1030, 640)
  bar = (0, 960, 1920, 1080)
  top = (0, 0, 1920, 80)
  check('fullscreen: shown state differs from the idle state at the pointer (pointer hid)', diff(shown, hidden, pointer) > 20,
        f'{diff(shown, hidden, pointer)} px')
  check('fullscreen: control bar hid after 3 s', diff(shown, hidden, bar) > 200, f'{diff(shown, hidden, bar)} px')
  check('fullscreen: no header at the top while hidden', diff(shown, hidden, top) < 50, f'{diff(shown, hidden, top)} px')
  s.move(1100, 650)
  s.move(1110, 655)
  back = s.image('fs-back')
  s.shot('fs-back')
  check('fullscreen: movement brings the pointer back', diff(hidden, back, (1100, 650, 1130, 690)) > 20,
        f'{diff(hidden, back, (1100, 650, 1130, 690))} px')
  check('fullscreen: movement brings the bar back', diff(hidden, back, bar) > 200, f'{diff(hidden, back, bar)} px')
  time.sleep(4.5)
  s.key('Escape')
  time.sleep(1.5)
  s.move(900, 500)
  s.move(905, 505)
  out = s.image('fs-out')
  s.shot('fs-out')
  check('leaving fullscreen: window with title area is back (not black corners)', out.getpixel((100, 100))[2] > 40,
        str(out.getpixel((100, 100))))


def main():
  s = Session(SHOTS)
  home = tempfile.mkdtemp(prefix='bb-fs-')
  os.makedirs(os.path.join(home, 'blockbuster'))
  with open(os.path.join(home, 'blockbuster', 'window.json'), 'w') as out:
    out.write('{"width":1100,"height":680,"maximized":false}')
  env = dict(os.environ, GTK_A11Y='none', GDK_DEBUG='no-portals', XDG_CONFIG_HOME=home, XDG_DATA_HOME=home)
  app = subprocess.Popen([os.environ['BB_BINARY'], os.environ['BB_CLIP']], env=env)
  try:
    run(s)
  finally:
    app.terminate()
    s.close()
  failed = results.count(False)
  print(f'{len(results) - failed} passed, {failed} failed; screenshots in {SHOTS}', flush=True)
  sys.exit(1 if failed else 0)


main()
