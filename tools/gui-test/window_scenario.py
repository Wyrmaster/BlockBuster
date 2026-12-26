"""T-23/T-24/T-26/T-31 scenario: aspect ratio, rotate, context menu, screenshot, always on top and window size memory.

Run: tools/gui-test.sh tools/gui-test/window_scenario.py [screenshot dir]

The clip is solid white (640x360), so the bright area of a screenshot is exactly the picture. Config, Pictures folder
and window state live in a private XDG tree under the screenshot dir. Position memory is not tested: GTK 4 cannot set it.
"""
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harness  # noqa: E402
from harness import Session  # noqa: E402

SHOTS = os.environ['BB_SHOTS']
START = time.time()
results = []
harness.KEYSYMS.update({'Alt_L': 0xFFE9, 'F4': 0xFFC1})
harness.KEYCODES.update({'Alt_L': 56, 'F4': 62})
HOME = os.path.join(SHOTS, 'window-home')
PICTURES = os.path.join(HOME, 'Pictures')
STATE = os.path.join(HOME, 'config', 'blockbuster', 'window.json')


def check(name, ok, detail=''):
  results.append(ok)
  print(f'[{time.time() - START:6.1f}s] ' + ('PASS ' if ok else 'FAIL ') + name + (f'  ({detail})' if detail else ''), flush=True)


def make_clip():
  clip = os.path.join(SHOTS, 'white.mp4')
  subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'lavfi', '-i', 'color=c=white:s=640x360:r=10:d=600',
                  '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', clip], check=True)
  return clip


def is_desktop(pixel):
  return pixel[2] > pixel[0] + 25


def extent(img, bright):
  """Bounding box (x0, y0, x1, y1) of the pixels that are bright (the picture) or not desktop (the window)."""
  px = img.load()
  test = (lambda p: min(p[:3]) > 200) if bright else (lambda p: not is_desktop(p))
  xs = [x for x in range(0, 1920, 2) if any(test(px[x, y]) for y in range(300, 800, 20))]
  ys = [y for y in range(0, 1080, 2) if any(test(px[x, y]) for x in range(600, 1300, 20))]
  return (xs[0], ys[0], xs[-1], ys[-1]) if xs and ys else None


def size_of(box):
  return (box[2] - box[0], box[3] - box[1])


def picture(s):
  # The pointer leaves the window and the control bar and header hide after 3 s, so they never cover the picture.
  s.move(5, 5)
  time.sleep(3.6)
  return extent(s.image(), True)


def launch(clip, extra_env=None):
  env = dict(os.environ, GTK_A11Y='none', GDK_DEBUG='no-portals', XDG_CONFIG_HOME=os.path.join(HOME, 'config'))
  env.update(extra_env or {})
  return subprocess.Popen([os.environ['BB_BINARY'], clip], env=env)


def wait_window(s):
  for _ in range(40):
    box = extent(s.image(), False)
    if box and size_of(box)[0] > 100:
      return box
    time.sleep(0.5)
  return None


def close_window(app, s):
  s.move(960, 540)
  s.key_chord('Alt_L', 'F4')
  try:
    app.wait(timeout=10)
  except subprocess.TimeoutExpired:
    app.terminate()
    app.wait()


def focus(s, box):
  s.click((box[0] + box[2]) // 2, (box[1] + box[3]) // 2 - 20)
  time.sleep(1.2)  # the first click only pauses after the double click time; click again to restore
  s.key('space')


def test_first_run(s, clip):
  app = launch(clip)
  try:
    box = wait_window(s)
    check('window appears', box is not None)
    time.sleep(2.0)
    window = extent(s.image(), False)
    check('first window has the video size (640 x 360)', 600 <= size_of(window)[0] <= 680 and 330 <= size_of(window)[1] <= 390, str(size_of(window)))
    focus(s, window)
    base = picture(s)
    check('picture is visible', base is not None and size_of(base)[0] > 100, str(base))
    test_aspect(s, base)
    test_rotate(s)
    test_menu(s, window)
    test_screenshot(s)
    s.key('t')
    time.sleep(0.5)
    s.image('ontop').save(os.path.join(SHOTS, 'ontop.png'))
    check('always on top key does not crash', app.poll() is None)
  finally:
    close_window(app, s)
  check('window.json written on close', os.path.exists(STATE))
  if os.path.exists(STATE):
    print('  state:', open(STATE).read(), flush=True)


def test_aspect(s, base):
  s.key('a')
  wide = picture(s)
  check('A cycles to 16:9 (same picture as auto for a 16:9 clip)', abs(size_of(wide)[0] - size_of(base)[0]) < 6, f'{size_of(wide)} vs {size_of(base)}')
  s.key('a')
  four_three = picture(s)
  check('4:3 makes the picture narrower', size_of(four_three)[0] < size_of(base)[0] - 10, f'{size_of(four_three)}')
  s.key('a')
  ultra = picture(s)
  check('21:9 makes the picture wider or shorter than 4:3', size_of(ultra)[0] > size_of(four_three)[0] or size_of(ultra)[1] < size_of(four_three)[1], f'{size_of(ultra)}')
  s.key('a')
  fill = picture(s)
  s.key('a')
  stretch = picture(s)
  window = extent(s.image(), False)
  check('fill covers the window height', size_of(fill)[1] >= size_of(window)[1] - 8, f'{size_of(fill)} in {size_of(window)}')
  check('stretch covers the window in both directions', size_of(stretch)[0] >= size_of(window)[0] - 8 and size_of(stretch)[1] >= size_of(window)[1] - 8, f'{size_of(stretch)} in {size_of(window)}')
  s.key('a')
  back = picture(s)
  check('auto again restores the picture', abs(size_of(back)[0] - size_of(base)[0]) < 6 and abs(size_of(back)[1] - size_of(base)[1]) < 6, f'{size_of(back)}')


def test_rotate(s):
  before = picture(s)
  s.key('r')
  turned = picture(s)
  check('rotate 90 degrees makes the picture taller than wide', size_of(turned)[1] > size_of(turned)[0] or size_of(turned)[0] < size_of(before)[0] - 10, f'{size_of(turned)}')
  for _ in range(3):
    s.key('r')
  after = picture(s)
  check('four rotations come back', abs(size_of(after)[0] - size_of(before)[0]) < 6, f'{size_of(after)}')


def test_menu(s, window):
  centre = ((window[0] + window[2]) // 2, (window[1] + window[3]) // 2)
  s.move(*centre)
  time.sleep(0.3)
  before = s.image()
  s.click(centre[0] - 40, centre[1] - 30, count=1)  # warm up
  harness_right_click(s, centre[0] - 40, centre[1] - 30)
  time.sleep(1.0)
  img = s.image('context-menu')
  changed = sum(1 for x in range(centre[0] - 40, centre[0] + 140, 4) for y in range(centre[1] - 30, centre[1] + 150, 4) if img.getpixel((x, y))[:3] != before.getpixel((x, y))[:3])
  check('right click opens a menu over the picture', changed > 300, f'{changed} changed samples')
  s.key('Escape')
  time.sleep(0.5)


def harness_right_click(s, x, y):
  s.move(x, y)
  s.button(True, 0x111)
  time.sleep(0.05)
  s.button(False, 0x111)


def test_screenshot(s):
  s.key('s')
  time.sleep(1.5)
  files = os.listdir(PICTURES) if os.path.isdir(PICTURES) else []
  check('S saves a PNG named after the video', any(f.startswith('white_') and f.endswith('.png') for f in files), str(files))
  if files:
    with open(os.path.join(PICTURES, files[0]), 'rb') as image:
      check('the file is a PNG', image.read(8) == b'\x89PNG\r\n\x1a\n')


def test_restore(s, clip):
  os.makedirs(os.path.dirname(STATE), exist_ok=True)
  with open(STATE, 'w') as out:
    json.dump({'width': 700, 'height': 420, 'maximized': False}, out)
  app = launch(clip)
  try:
    box = wait_window(s)
    time.sleep(2.0)
    window = extent(s.image(), False)
    check('stored size is restored (700 x 420)', abs(size_of(window)[0] - 700) < 20 and abs(size_of(window)[1] - 420) < 20, str(size_of(window)))
  finally:
    close_window(app, s)


def main():
  os.makedirs(PICTURES, exist_ok=True)
  os.makedirs(os.path.join(HOME, 'config'), exist_ok=True)
  with open(os.path.join(HOME, 'config', 'user-dirs.dirs'), 'w') as out:
    out.write(f'XDG_PICTURES_DIR="{PICTURES}"\n')
  if os.path.exists(STATE):
    os.remove(STATE)
  clip = make_clip()
  s = Session(SHOTS)
  try:
    test_first_run(s, clip)
    test_restore(s, clip)
  finally:
    s.close()
  failed = results.count(False)
  print(f'{len(results) - failed} passed, {failed} failed; screenshots in {SHOTS}', flush=True)
  sys.exit(1 if failed else 0)


main()
