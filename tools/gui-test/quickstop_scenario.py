"""FR-12 race probe (D1): Stop (button or Shift+Space) at varied delays right after opening one file (the folder
listing and the load are still in flight). Expectation: the file ends up Paused at position 0, nothing restarts it, and the
latency until that state shows is reported. Then: Stop immediately followed by opening another
file (hand-over), and Next / Previous immediately followed by Stop.

Run: RELEASE=1 GUI_TEST_TIMEOUT=2400 tools/gui-test.sh tools/gui-test/quickstop_scenario.py [screenshot dir]
BB_ROUNDS=5 (default) runs every delay 5 times per way (9 delays x 5 = 45 tries each for button and key).
"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403

FOLDER = MEDIA + '/folder'
STOP_X = 220
DELAYS = (0.0, 0.025, 0.05, 0.075, 0.1, 0.125, 0.15, 0.175, 0.2)
ROUNDS = int(os.environ.get('BB_ROUNDS', '5'))
latencies = []
fails = {'button': 0, 'key': 0}
tries = {'button': 0, 'key': 0}
redelivered = {'button': 0, 'key': 0}


def stopped():
  """Stop's end state: the file is loaded, paused at the very first position."""
  return status() == 'Paused' and (position() or 0.0) < 1.0


def send_stop(s, box, how):
  if how == 'button':
    s.click(box[0] + STOP_X, box[3] - 34)
  else:
    press(s, 'Shift_L', 'space')


def do_stop(s, box, how, app):
  """Sends Stop. When the app does not log it within 0.5 s the harness' virtual input was not delivered (it happens
  in the first moments after the window shows); it is sent once more so the test judges Stop, not the input path."""
  seen = app.count('stop: loading')
  for attempt in range(4):
    if attempt:
      redelivered[how] += 1
      print(f'INFO: {how} Stop not delivered, sending again', flush=True)
    send_stop(s, box, how)
    end = time.time() + 0.6
    while time.time() < end:
      if app.count('stop: loading') > seen:
        return
      time.sleep(0.02)


def wait_loaded(app):
  end = time.time() + 15
  while not app.played() and time.time() < end:
    time.sleep(0.02)


BOX = []


def window(s):
  """The window box, measured once when it has settled (the window opens at the same place every time)."""
  if not BOX:
    BOX.append(stable_box(s))
  return BOX[0]


def one(s, delay, how):
  app = App('quick', 1000, 640).start(FOLDER + '/v3.mp4')
  try:
    box = window(s)  # also waits for the window
    s.move(box[0] + 300, box[1] + 300)
    wait_loaded(app)
    time.sleep(delay)
    t0 = time.time()
    do_stop(s, box, how, app)
    latency = None
    while time.time() - t0 < 4.0:
      if stopped():
        latency = time.time() - t0
        break
      time.sleep(0.03)
    time.sleep(2.0)                       # a late restart or a late retry must not undo it
    st = status()
    ok = app.alive() and app.played() == ['v3.mp4'] and stopped() and latency is not None
    tries[how] += 1
    if not ok:
      fails[how] += 1
    if latency is not None:
      latencies.append((latency, how, delay))
    s.shot(f'quick-{how}-{delay}')
    check(f'Stop by {how} {delay:.3f}s after the load started: Paused at 0 (latency {latency if latency is None else round(latency, 2)}s)',
          ok, f'status={st} played={app.played()}')
    if not ok:
      print([l.strip() for l in app.log if any(w in l for w in ('stop', 'loaded', 'playing', 'resum'))], flush=True)
  finally:
    app.stop()


def stop_then_open(s, delay, how):
  """Stop, then at once open another file by a second start (hand-over): the new file must play and keep playing."""
  app = App('quick-open', 1000, 640).start(FOLDER + '/v3.mp4')
  try:
    box = window(s)
    s.move(box[0] + 300, box[1] + 300)
    wait_loaded(app)
    time.sleep(0.15)
    do_stop(s, box, how, app)
    time.sleep(delay)
    app.handover(FOLDER + '/v4.mp4')
    eventually(lambda: app.played()[-1:] == ['v4.mp4'], 8)
    time.sleep(3.0)
    st = status()
    ok = app.alive() and app.played()[-1:] == ['v4.mp4'] and st == 'Playing'
    check(f'Stop by {how}, {delay:.2f}s later open v4: v4 plays and keeps playing (a late stop retry must not hit it)',
          ok, f'status={st} played={app.played()}')
    if not ok:
      s.shot(f'quick-open-{how}-{delay}')
  finally:
    app.stop()


def nav_then_stop(s, nav, delay, how):
  """Next / Previous, then Stop at once: the end state is Stopped, nothing restarts."""
  app = App('quick-nav', 1000, 640).start(FOLDER + '/v3.mp4')
  try:
    box = window(s)
    s.move(box[0] + 300, box[1] + 300)
    wait_loaded(app)
    time.sleep(1.5)
    focus(s, box)
    press(s, 'n' if nav == 'next' else 'p')
    time.sleep(delay)
    do_stop(s, box, how, app)
    t0 = time.time()
    while time.time() - t0 < 4.0 and not stopped():
      time.sleep(0.03)
    latency = time.time() - t0
    time.sleep(2.5)
    st = status()
    expect = 'v4.mp4' if nav == 'next' else 'v2.mp4'
    ok = app.alive() and stopped() and app.played()[-1:] == [expect] and len(app.played()) == 2
    check(f'{nav} then Stop by {how} {delay:.2f}s later: Paused at 0 for good (latency {latency:.2f}s)', ok, f'status={st} played={app.played()}')
    if not ok:
      s.shot(f'quick-nav-{nav}-{how}-{delay}')
  finally:
    app.stop()


s = Session(SHOTS)
try:
  if not os.environ.get('BB_SKIP_MAIN'):
    for rnd in range(ROUNDS):
      for how in ('button', 'key'):
        for delay in DELAYS:
          one(s, delay, how)
    for how in ('button', 'key'):
      lat = sorted(l for l, h, _ in latencies if h == how)
      print(f'{how}: {fails[how]} of {tries[how]} tries failed (input sent again: {redelivered[how]}); latency until Stopped: ' +
            (f'median {lat[len(lat) // 2]:.2f}s, max {lat[-1]:.2f}s, over 0.3s: {sum(1 for l in lat if l > 0.3)}' if lat else 'none'),
            flush=True)
  if not os.environ.get('BB_SKIP_EXTRA'):
    for how in ('button', 'key'):
      for delay in (0.0, 0.1, 0.3, 0.6, 1.1):
        stop_then_open(s, delay, how)
    for nav in ('next', 'prev'):
      for how in ('button', 'key'):
        for delay in (0.0, 0.1, 0.2):
          nav_then_stop(s, nav, delay, how)
finally:
  s.close()
finish()
