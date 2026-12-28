"""T-14 scenario: the seek-bar preview card (picture and timestamp) on hover and drag, see tools/gui-test.sh.

Run: tools/gui-test.sh tools/gui-test/preview_scenario.py [screenshot dir]

The clip is one uniform grey whose brightness grows with the time (black at 0 s, white at 120 s), so the picture on the
card tells which time it shows. The video itself stays dark for the first seconds, so the bright card stands out.
"""
import os
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import Session  # noqa: E402

SHOTS = os.environ['BB_SHOTS']
DURATION = 120.0
DIFFER = 30  # card pixels differ from the video grey by more than this
G = {}  # window geometry, measured from the first screenshot (see measure())
results = []
ENV = dict(os.environ)
START = time.time()


def check(name, ok, detail=''):
  results.append(ok)
  print(f'[{time.time() - START:6.1f}s] ' + ('PASS ' if ok else 'FAIL ') + name + (f'  ({detail})' if detail else ''), flush=True)


def make_clip(path, inverted=False):
  """Uniform grey growing with the time, or (inverted) falling with it."""
  if os.path.exists(path):
    return
  lum = f'235-219*T/{int(DURATION)}' if inverted else f'16+219*T/{int(DURATION)}'
  subprocess.run(
    ['ffmpeg', '-v', 'error', '-y', '-f', 'lavfi', '-i',
     f"color=c=black:s=640x360:r=25:d={int(DURATION)},geq=lum='{lum}':cb=128:cr=128",
     '-f', 'lavfi', '-i', f'sine=f=440:d={int(DURATION)}', '-c:v', 'libx264', '-preset', 'ultrafast', '-g', '25',
     '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-shortest', path], check=True)


def desktop(pixel):
  """The desktop behind the window is a blue gradient."""
  return pixel[2] > pixel[0] + 25


def measure(s):
  """Window rectangle and seek bar geometry from a screenshot; the bar sits at fixed offsets inside the window."""
  img = s.image()
  row = [x for x in range(1920) if not desktop(img.getpixel((x, 540)))]
  col = [y for y in range(1080) if not desktop(img.getpixel((960, y)))]
  G['left'], G['right'], G['top'], G['bottom'] = row[0], row[-1], col[0], col[-1]
  G['bar_y'] = G['bottom'] - 34
  G['track'] = (G['left'] + 297, G['right'] - 238)
  print(f"note: window {G['left']},{G['top']} to {G['right']},{G['bottom']}, bar y {G['bar_y']}", flush=True)


def card(img):
  """Bounding box (x0, y0, x1, y1) of what differs from the video above the bar (picture, caption, card), or None.
  The video is one grey, so a sample at the left edge is its colour."""
  px = img.load()
  background = px[G['left'] + 30, G['bottom'] - 164][0]
  xs, ys = [], []
  for y in range(G['bottom'] - 304, G['bottom'] - 60, 2):
    for x in range(G['left'] + 20, G['right'] - 10, 2):
      if abs(px[x, y][0] - background) > DIFFER:
        xs.append(x)
        ys.append(y)
  if len(xs) < 20:
    return None
  return min(xs), min(ys), max(xs), max(ys)


def picture_grey(img, box):
  """Red channel in the middle of the picture (the top of the box) of a bright card."""
  return img.getpixel(((box[0] + box[2]) // 2, box[1] + 40))[0]


def at(fraction):
  """X of a point on the seek track."""
  return round(G['track'][0] + fraction * (G['track'][1] - G['track'][0]))


def expected_grey(fraction, inverted=False):
  grey = 255 * fraction
  return 255 - grey if inverted else grey


def centre():
  return (G['left'] + G['right']) // 2, (G['top'] + G['bottom']) // 2


def idle_spot(s):
  """Pointer over the video, away from the bar (it moves a little so the bar shows)."""
  x, y = centre()
  s.move(x + 5, y + 5)
  s.move(x, y)


def is_paused(s):
  """The play button shows a triangle while paused (the bar must be visible)."""
  return s.image().getpixel((G['left'] + 112, G['bar_y']))[0] > 150


def set_paused(s, wanted):
  for _ in range(3):
    idle_spot(s)
    time.sleep(0.4)
    if is_paused(s) == wanted:
      return True
    s.key('space')
    time.sleep(0.5)
  return is_paused(s) == wanted


def settle(s, x):
  s.move(x - 6, G['bar_y'])
  s.move(x, G['bar_y'])


def eventually_card(s, timeout=3.0, nudge=None):
  """Seconds from now until a screenshot shows the card, and that screenshot (None after the timeout). With `nudge`
  (an x on the bar) the pointer moves a pixel between attempts, so a slow machine cannot auto-hide the bar meanwhile."""
  start = time.time()
  attempt = 0
  while time.time() - start < timeout:
    img = s.image()
    box = card(img)
    if box:
      return time.time() - start, img, box
    attempt += 1
    if nudge is not None:
      s.move(nudge + attempt % 2, G['bar_y'])
  return None, None, None


def knob_x(img):
  """X of the slider knob: the white pixels on the bar's row (the pointer tip is near it, which is fine)."""
  xs = [x for x in range(G['track'][0], G['track'][1] + 10)
        if min(img.getpixel((x, G['bar_y']))[:3]) > 225]
  return sum(xs) / len(xs) if xs else None


def test_hover(s):
  x = at(0.35)
  settle(s, x)
  delay, img, box = eventually_card(s)
  check('card appears when the pointer rests on the bar', delay is not None,
        f'first screenshot with the card after {delay:.2f} s (includes the 0.1 s move wait and the screenshot)'
        if delay else '')
  if not delay:
    return
  s.shot('p1-hover')
  grey = picture_grey(img, box)
  middle = (box[0] + box[2]) / 2
  check('card is centred above the pointer', abs(middle - x) <= 14, f'centre {middle}, pointer {x}')
  check('picture shows the time under the pointer (brightness)', abs(grey - expected_grey(0.35)) <= 25,
        f'grey {grey}, expected about {expected_grey(0.35):.0f}')
  below = sum(1 for px in range(box[0], box[2]) for py in range(box[1] + 94, box[1] + 112)
              if img.getpixel((px, py))[0] > 150)
  check('timestamp text sits under the picture', below > 20, f'{below} bright pixels')
  check('card is above the bar', box[3] < G['bar_y'] - 6, f"bottom {box[3]}")

  x2 = at(0.73)
  settle(s, x2)
  time.sleep(0.5)
  img = s.image()
  box = card(img)
  check('card follows the pointer to the right', bool(box) and abs((box[0] + box[2]) / 2 - x2) <= 14, f'box {box}')
  if box:
    s.shot('p2-hover-right')
    check('picture changed with the time', picture_grey(img, box) > grey + 40,
          f'grey {picture_grey(img, box)} after {grey}')

  x3 = at(0.99)
  settle(s, x3)
  time.sleep(0.5)
  box = card(s.image())
  check('card at the right end stays inside the window', bool(box) and box[2] <= G['right'] - 8, f'box {box}')
  s.shot('p3-hover-end')

  idle_spot(s)
  time.sleep(0.6)
  check('card is gone when the pointer leaves the bar', card(s.image()) is None)


def test_drag(s):
  x0, x1 = at(0.22), at(0.60)
  s.move(x0, G['bar_y'])
  s.button(True)
  for x in range(x0, x1 + 1, 50):
    s.move(x, G['bar_y'])
  s.move(x1, G['bar_y'])
  time.sleep(0.5)
  box = card(s.image())
  s.shot('p4-drag')
  check('card follows the pointer during a drag', bool(box) and abs((box[0] + box[2]) / 2 - x1) <= 14,
        f'box {box}')
  idle_spot(s)  # released outside the bar
  s.button(False)
  time.sleep(0.8)
  s.shot('p4b-drag-released')
  check('card is gone after the drag ends outside the bar', card(s.image()) is None)


def test_autohide(s):
  check('setup: playing', set_paused(s, False))  # the auto-hide check needs a playing video
  settle(s, at(0.35))
  check('card shows again', eventually_card(s, 6.0, at(0.35))[0] is not None)
  time.sleep(4.0)
  check('card is gone when the bar auto-hides', card(s.image()) is None)
  s.shot('p5-autohide')
  settle(s, at(0.36))
  check('card returns with the bar', eventually_card(s, 6.0, at(0.36))[0] is not None)


def test_hold(s):
  """Holding the button still on the bar for over 3 s while playing: the bar stays and the thumb stays put."""
  x = at(0.5)
  settle(s, x)
  s.button(True)
  time.sleep(3.8)
  img = s.image()
  s.shot('p6-hold')
  knob = knob_x(img)
  check('bar is still visible after holding the button for over 3 s', knob is not None)
  check('thumb stays under the pointer while the button is held', knob is not None and abs(knob - x) <= 16,
        f'knob {knob}, pointer {x}')
  s.button(False)
  idle_spot(s)
  time.sleep(0.6)


def test_file_change(s, second):
  """A second file opened in the running app: the old picture must not come back on the card."""
  x = at(0.35)
  settle(s, x)
  check('setup: card shows the first file', eventually_card(s, 6.0, x)[0] is not None)
  subprocess.run([os.environ['BB_BINARY'], second], env=ENV, timeout=30, check=False)
  time.sleep(2.0)
  # Accepted behaviour (D-4): the pointer still rests on the bar, so the card may come back at once for the new
  # file. What must never happen is the old file's picture showing on it.
  img = s.image()
  box = card(img)
  if box:
    grey = picture_grey(img, box)
    check('a card shown right after the file change is not of the old file',
          abs(grey - expected_grey(0.35)) > 25 or abs(grey - expected_grey(0.35, inverted=True)) <= 25,
          f'grey {grey}, old file about {expected_grey(0.35):.0f}, new file about {expected_grey(0.35, inverted=True):.0f}')
  settle(s, x + 3)
  delay, img, box = eventually_card(s, 3.0, x + 3)
  check('card shows again for the second file', delay is not None)
  if not delay:
    return
  s.shot('p7-second-file')
  grey = picture_grey(img, box)
  want = expected_grey(0.35, inverted=True)
  check('first picture is of the new file, not the old one', abs(grey - want) <= 25,
        f'grey {grey}, new file about {want:.0f}, old file about {expected_grey(0.35):.0f}')


def run(s, second):
  time.sleep(4)
  measure(s)
  x, y = centre()
  s.click(x - 200, G['top'] + 22)  # a click on the title bar gives the window the keyboard focus
  time.sleep(0.5)
  # Paused, the video stays dark (the clip gets brighter with time) and the bar stays visible.
  check('setup: paused', set_paused(s, True))
  idle_spot(s)
  time.sleep(0.6)
  check('no card before the pointer is on the bar', card(s.image()) is None)
  t0 = time.time()
  s.image('_probe')
  print(f'note: one screenshot takes {time.time() - t0:.2f} s', flush=True)
  test_hover(s)
  test_drag(s)
  test_autohide(s)
  test_hold(s)
  test_file_change(s, second)


def main():
  s = Session(SHOTS)
  clip = os.path.join(SHOTS, 'preview-clip.mp4')
  second = os.path.join(SHOTS, 'preview-clip-inverted.mp4')
  make_clip(clip)
  make_clip(second, inverted=True)
  # Private XDG dirs (the real resume file and window state stay untouched) and the stored 1100 x 650 window the pixel
  # coordinates of this scenario were measured on.
  home = tempfile.mkdtemp(prefix='bb-prv-')
  os.makedirs(os.path.join(home, 'blockbuster'))
  with open(os.path.join(home, 'blockbuster', 'window.json'), 'w') as out:
    out.write('{"width":1100,"height":650,"maximized":false}')
  ENV.update(GTK_A11Y='none', G_MESSAGES_DEBUG='blockbuster', GDK_DEBUG='no-portals', XDG_CONFIG_HOME=home, XDG_DATA_HOME=home)
  app = subprocess.Popen([os.environ['BB_BINARY'], clip], env=ENV)
  try:
    run(s, second)
  finally:
    app.terminate()
    s.close()
  failed = results.count(False)
  print(f'{len(results) - failed} passed, {failed} failed; screenshots in {SHOTS}', flush=True)
  sys.exit(1 if failed else 0)


main()
