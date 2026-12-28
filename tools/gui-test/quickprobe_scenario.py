"""Control for quickstop: is a lost fast click specific to Stop, or does any button click right after opening get lost?
Clicks Pause (x=112) or Stop (x=220) 0.05 s after the file is loaded, N times each, and counts the effect."""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403

FOLDER = MEDIA + '/folder'
N = int(os.environ.get('BB_N', '15'))
res = {}


def one(s, name, x, want, delay, retry):
  app = App('probe', 1000, 640).start(FOLDER + '/v3.mp4')
  try:
    box = window_box(s)
    s.move(box[0] + 300, box[1] + 300)
    end = time.time() + 15
    while not app.played() and time.time() < end:
      time.sleep(0.02)
    time.sleep(delay)
    s.click(box[0] + x, box[3] - 34)
    first = eventually(lambda: status() == want, 2.5, 0.05)
    second = None
    if not first and retry:
      s.click(box[0] + x, box[3] - 34)
      second = eventually(lambda: status() == want, 2.5, 0.05)
    key = (name, delay)
    r = res.setdefault(key, [0, 0, 0])
    r[0] += 1
    r[1] += 1 if first else 0
    r[2] += 1 if second else 0
  finally:
    app.stop()


s = Session(SHOTS)
try:
  for i in range(N):
    for name, x, want in (('pause', 112, 'Paused'), ('stop', 220, 'Paused')):
      for delay in (0.0, 0.05):
        one(s, name, x, want, delay, True)
  for (name, delay), (n, ok1, ok2) in sorted(res.items()):
    print(f'RESULT {name} click {delay}s after load: first click worked {ok1}/{n}; of the {n - ok1} misses a second click worked {ok2}', flush=True)
finally:
  s.close()
