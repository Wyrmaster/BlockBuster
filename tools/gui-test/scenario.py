"""Default scenario: keys, mouse, auto-hide and fullscreen against the real app (see tools/gui-test.sh)."""
import os
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import Session  # noqa: E402

SHOTS = os.environ['BB_SHOTS']
PLAY_BUTTON = (522, 830)
PLAY_CENTER = (523, 830)  # the gap between the two bars of the pause icon, filled in the play triangle
VOLUME_TRACK = (1409, 1474, 830)
VIDEO_LEFT, VIDEO_WIDTH = 410, 1100  # the default window, centred; the clip fills its width

results = []


def check(name, ok, detail=''):
  results.append(ok)
  print(('PASS ' if ok else 'FAIL ') + name + (f'  ({detail})' if detail else ''), flush=True)


def position(s):
  """Whole seconds of the playback position, read from the binary tiles of the test clip (320 px wide, scaled)."""
  img = s.image()
  scale = VIDEO_WIDTH / 320
  bits = [img.getpixel((round(VIDEO_LEFT + (40 * k + 20) * scale), 540))[0] > 128 for k in range(8)]
  return sum(1 << k for k, bit in enumerate(bits) if bit)


def playing(s):
  """By the video: the position moves within 2.2 s (works in fullscreen too)."""
  first = position(s)
  time.sleep(2.2)
  return position(s) != first


def paused(s):
  """By the play button (shows a triangle while paused); a small mouse move first so the bar is visible."""
  s.move(905, 505)
  s.move(900, 500)
  time.sleep(0.5)
  return s.image().getpixel(PLAY_CENTER)[0] > 150


def bar_visible(s):
  """The volume slider (light grey) sits over the clip's top bit tile, which is black for the whole 120 s."""
  img = s.image()
  x0, x1, y = VOLUME_TRACK
  return max(img.getpixel((x, y + j))[0] for x in range(x0 + 40, x1) for j in range(-4, 5)) > 150


def volume_knob(s):
  """X of the right end of the light volume slider (the knob), roughly proportional to the volume."""
  s.move(905, 505)
  s.move(900, 500)
  for _ in range(3):
    time.sleep(0.4)
    img = s.image()
    x0, x1, y = VOLUME_TRACK
    xs = [x for x in range(x0 + 40, x1) if img.getpixel((x, y))[0] > 150]
    if xs:
      return max(xs)
    s.move(910, 505)
    s.move(900, 500)
  return None


def eventually(condition, timeout=5.0):
  """Polls: reactions take a moment, longer on a loaded machine. Returns the last result."""
  end = time.time() + timeout
  while True:
    result = condition()
    if result or time.time() >= end:
      return result
    time.sleep(0.3)


def set_paused(s, wanted):
  """Setup helper: Space until the play button shows the wanted state (a key can be lost on a loaded machine)."""
  for attempt in range(3):
    if paused(s) == wanted:
      return True
    if attempt:
      print('note: Space sent again', flush=True)
    s.key('space')
    time.sleep(0.5)
  return paused(s) == wanted


def fullscreen_is(s, wanted):
  return eventually(lambda: fullscreen(s) == wanted)


def seeked_by(s, before, low, high):
  """Delta in whole seconds once the position is within [low, high], else the last delta."""
  delta = [0]

  def reached():
    delta[0] = position(s) - before
    return low <= delta[0] <= high

  eventually(reached)
  return delta[0]


def fullscreen(s):
  img = s.image()
  return img.getpixel((5, 5))[2] < 20 and img.getpixel((1915, 1075))[2] < 20


def wait_for_window(s):
  for _ in range(40):
    if s.image().getpixel((960, 540))[2] < 20 and s.image().getpixel((100, 100))[2] > 40:
      return True
    time.sleep(0.5)
  return False


def run(s):
  check('window appears', wait_for_window(s))
  # Mutter does not focus a new window in a headless session; a click on the title bar gives it keyboard focus.
  s.click(760, 237)
  time.sleep(0.5)
  s.key('Shift_L')  # the first key event after the focus click is lost, so send a harmless one first
  time.sleep(0.5)
  s.move(900, 500)
  s.move(920, 520)
  time.sleep(0.3)
  check('bar shows on mouse motion', eventually(lambda: s.move_by(4, 0) or s.move_by(-4, 0) or bar_visible(s)))
  s.shot('01-bar-visible-playing')
  s.move(960, 520)  # keep the pointer moving, so the bar is still there for the next shot

  s.key('space')
  check('Space pauses', paused(s) and not playing(s))
  s.shot('02-paused')
  s.key('space')
  check('Space resumes', not paused(s) and playing(s))

  set_paused(s, True)
  before = position(s)
  s.key('Right')
  delta = seeked_by(s, before, 4, 6)
  check('Right seeks +5 s', 4 <= delta <= 6, f'{delta:+d} s')
  s.key('Left')
  delta = seeked_by(s, before, -1, 1)
  check('Left seeks back -5 s', -1 <= delta <= 1, f'net {delta:+d} s')
  s.key_chord('Shift_L', 'Right')
  delta = seeked_by(s, before, 28, 32)
  check('Shift+Right seeks +30 s', 28 <= delta <= 32, f'{delta:+d} s')
  set_paused(s, False)
  check('playing again after the seeks', playing(s))

  knob = volume_knob(s)
  s.move(960, 500)
  s.wheel(3)
  time.sleep(0.4)
  s.move(962, 502)
  lower = volume_knob(s)
  check('wheel down lowers the volume', knob is not None and lower is not None and lower < knob, f'{knob} -> {lower}')
  s.shot('03-volume-lowered')
  s.wheel(-2)
  time.sleep(0.4)
  s.move(960, 500)
  higher = volume_knob(s)
  check('wheel up raises the volume', lower is not None and higher is not None and higher > lower, f'{lower} -> {higher}')

  s.click(960, 500, count=2)
  time.sleep(1.0)
  check('double click enters fullscreen', fullscreen_is(s, True))
  s.shot('04-fullscreen')
  check('double click did not pause', playing(s))
  s.click(960, 500, count=2)
  time.sleep(1.0)
  check('double click leaves fullscreen', fullscreen_is(s, False))

  s.key('Return')
  time.sleep(1.0)
  check('Return enters fullscreen', fullscreen_is(s, True))
  s.key('Escape')
  time.sleep(1.0)
  check('Escape leaves fullscreen', fullscreen_is(s, False))

  s.click(960, 500)
  time.sleep(0.8)
  check('single click pauses (after the double click delay)', not playing(s))
  s.click(960, 500)
  time.sleep(0.8)

  s.move(900, 500)
  s.move(930, 520)
  time.sleep(0.3)
  check('bar visible before the idle time', eventually(lambda: bar_visible(s)))
  time.sleep(3.2)
  check('bar hides after 3 s idle while playing', eventually(lambda: not bar_visible(s), timeout=3.0))
  s.shot('05-bar-hidden')
  s.move(940, 500)
  time.sleep(0.3)
  check('bar returns on motion', eventually(lambda: bar_visible(s)))


def main():
  s = Session(SHOTS)
  # Private XDG dirs (the real resume file and window state stay untouched); the stored window size is the 1100 x 650
  # window the pixel coordinates above were measured on (a new window opens at the video's own size, 320 x 180 here).
  home = tempfile.mkdtemp(prefix='bb-scn-')
  os.makedirs(os.path.join(home, 'blockbuster'))
  with open(os.path.join(home, 'blockbuster', 'window.json'), 'w') as out:
    out.write('{"width":1100,"height":650,"maximized":false}')
  env = dict(os.environ, GTK_A11Y='none', G_MESSAGES_DEBUG='blockbuster', GDK_DEBUG='no-portals', XDG_CONFIG_HOME=home,
             XDG_DATA_HOME=home)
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
