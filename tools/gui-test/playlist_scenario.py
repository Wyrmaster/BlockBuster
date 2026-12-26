"""T-17/T-18 scenario: a folder opens as a playlist (natural order), the next file starts when one ends, next and
previous keys, and the panel. Uses the debug log lines "playing <path>".

Run: tools/gui-test.sh tools/gui-test/playlist_scenario.py [screenshot dir]
"""
import os
import subprocess
import sys
import tempfile
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import Session  # noqa: E402

SHOTS = os.environ['BB_SHOTS']
results = []
START = time.time()
LOG = []


def check(name, ok, detail=''):
  results.append(ok)
  print(f'[{time.time() - START:6.1f}s] ' + ('PASS ' if ok else 'FAIL ') + name + (f'  ({detail})' if detail else ''), flush=True)


def played():
  return [os.path.basename(line.split('playing ')[1].strip()) for line in LOG if 'playing ' in line]


def eventually(condition, timeout=10.0):
  end = time.time() + timeout
  while True:
    result = condition()
    if result or time.time() >= end:
      return result
    time.sleep(0.3)


def make_folder(folder):
  os.makedirs(folder, exist_ok=True)
  for name, seconds in [('a1.mp4', 3), ('a2.mp4', 3), ('a10.mp4', 40)]:
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'lavfi', '-i', f'color=c=black:s=320x180:r=10:d={seconds}',
                    '-f', 'lavfi', '-i', f'sine=f=440:d={seconds}', '-shortest', '-c:v', 'libx264', '-preset', 'ultrafast',
                    '-pix_fmt', 'yuv420p', '-c:a', 'aac', os.path.join(folder, name)], check=True)
  open(os.path.join(folder, 'notes.txt'), 'w').close()


G = {}


def measure(s):
  """The window's right edge and top, found on a screenshot; the controls are placed relative to them."""
  img = s.image().convert('RGB')
  px = img.load()
  points = [(x, y) for x in range(0, 1920, 4) for y in range(0, 1080, 4) if px[x, y][2] <= px[x, y][0] + 25]
  G['right'] = max(x for x, _ in points)
  G['top'] = min(y for _, y in points)


def at(dx, dy):
  return G['right'] + dx, G['top'] + dy


def last():
  return played()[-1:]


def panel(s):
  s.click(*at(-107, 118 + 38 * 2))  # move a10 up: a1, a10, a2; a10 keeps playing
  time.sleep(0.5)
  s.shot('03-moved')
  s.click(*at(-138, 70))  # previous button: the item before a10 in the list is a1
  check('previous button after a move', eventually(lambda: last() == ['a1.mp4']), str(played()))
  s.click(*at(-31, 118))  # remove a1 (playing): the following item a10 starts
  check('removing the playing item starts the next', eventually(lambda: last() == ['a10.mp4']), str(played()))
  s.click(*at(-237, 118 + 38), count=2)  # list is now a10, a2: play a2
  check('double click plays the selected item', eventually(lambda: last() == ['a2.mp4']), str(played()))
  s.shot('04-after')
  n = len(played())
  s.click(*at(-63, 70))  # repeat one
  check('repeat one replays the file', eventually(lambda: len(played()) > n and last() == ['a2.mp4'], 12), str(played()))
  s.click(*at(-63, 70))  # repeat all
  check('repeat all wraps to the first item', eventually(lambda: last() == ['a10.mp4'], 12), str(played()))
  shuffle(s)


def shuffle(s):
  s.click(*at(-25, 70))  # shuffle on; two items are left, so the steps alternate
  time.sleep(0.5)
  s.key('n')
  time.sleep(0.5)
  s.key('n')
  time.sleep(0.5)
  seen = played()[-3:]
  check('shuffle: each step goes to another item of the list (a10, a2)', len(seen) == 3 and seen[0] != seen[1] != seen[2], str(seen))


def run(s):
  time.sleep(3)
  s.move(600, 380)  # wakes the header bar, whose empty left part takes the focus click without pausing
  s.click(440, 237)
  time.sleep(0.5)
  s.key('Shift_L')
  check('first file of the folder plays', eventually(lambda: played()[:1] == ['a1.mp4']), str(played()))
  check('next file starts at the end, natural order', eventually(lambda: played()[:3] == ['a1.mp4', 'a2.mp4', 'a10.mp4'], 15), str(played()))
  s.key('p')
  check('previous key', eventually(lambda: played()[-1:] == ['a2.mp4']), str(played()))
  s.key('n')
  check('next key', eventually(lambda: played()[-1:] == ['a10.mp4'] and len(played()) == 5), str(played()))
  before = len(played())
  s.key('n')
  time.sleep(1)
  check('next on the last item does nothing', len(played()) == before, str(played()))
  s.move(600, 300)
  time.sleep(0.5)
  measure(s)
  s.click(*at(-176, 23))
  time.sleep(1)
  s.shot('02-panel')
  panel(s)


def main():
  folder = tempfile.mkdtemp(prefix='bb-pl-', dir=os.environ.get('TMPDIR', '/tmp'))
  make_folder(folder)
  s = Session(SHOTS)
  data = tempfile.mkdtemp(prefix='bb-data-')
  env = dict(os.environ, GTK_A11Y='none', G_MESSAGES_DEBUG='blockbuster', GDK_DEBUG='no-portals', XDG_DATA_HOME=data, XDG_CONFIG_HOME=data)
  app = subprocess.Popen([os.environ['BB_BINARY'], folder], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
  threading.Thread(target=lambda: [LOG.append(line) for line in app.stdout], daemon=True).start()
  try:
    run(s)
  finally:
    print(''.join(l for l in LOG if 'DEBUG' not in l)[-1500:], flush=True)
    app.terminate()
    s.close()
  failed = results.count(False)
  print(f'{len(results) - failed} passed, {failed} failed; screenshots in {SHOTS}', flush=True)
  sys.exit(1 if failed else 0)


main()
