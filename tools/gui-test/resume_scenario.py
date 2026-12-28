"""T-19/T-20 scenario: the resume position is saved on pause and seek and restored at the next start; the chosen audio
track is restored and saved again. XDG dirs are private, so the real resume file is never touched.

Run: tools/gui-test.sh tools/gui-test/resume_scenario.py [screenshot dir]
"""
import json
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


def eventually(condition, timeout=10.0):
  end = time.time() + timeout
  while True:
    result = condition()
    if result or time.time() >= end:
      return result
    time.sleep(0.3)


def entries(data):
  try:
    with open(os.path.join(data, 'blockbuster', 'resume.json')) as handle:
      return {entry['path']: entry for entry in json.load(handle)['entries']}
  except (OSError, ValueError, KeyError):
    return {}


def launch(path, data):
  LOG.clear()
  env = dict(os.environ, GTK_A11Y='none', G_MESSAGES_DEBUG='blockbuster', GDK_DEBUG='no-portals',
             XDG_DATA_HOME=data, XDG_CONFIG_HOME=data)
  app = subprocess.Popen([os.environ['BB_BINARY'], path], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
  threading.Thread(target=lambda: [LOG.append(line) for line in app.stdout], daemon=True).start()
  return app


def focus(s):
  time.sleep(3)
  s.move(600, 380)  # wakes the header bar, whose empty left part takes the focus click without pausing
  s.click(440, 237)
  time.sleep(0.5)
  s.key('Shift_L')


def position_test(s, data, clip):
  key = os.path.realpath(clip)
  app = launch(clip, data)
  try:
    focus(s)
    s.key_chord('Control_L', 'Right')
    time.sleep(1.5)
    s.key('space')
    saved = eventually(lambda: key in entries(data) and entries(data)[key]['position'] > 50)
    check('pause saves the position', saved, str(entries(data).get(key)))
  finally:
    app.kill()
    app.wait()
  app = launch(clip, data)
  try:
    resumed = eventually(lambda: any('resuming' in line for line in LOG), 8)
    check('restart resumes minus 3 s', resumed and any('resuming' in l and ' at 5' in l or ' at 6' in l for l in LOG), ''.join(l for l in LOG if 'resuming' in l))
  finally:
    app.kill()
    app.wait()


def close_button(s):
  """The close button of the header bar, found from the window's right edge and top on a screenshot."""
  img = s.image().convert('RGB')
  px = img.load()
  points = [(x, y) for x in range(0, 1920, 4) for y in range(0, 1080, 4) if px[x, y][2] <= px[x, y][0] + 25]
  return max(x for x, _ in points) - 22, min(y for _, y in points) + 23


def quit_test(s, clip):
  """Closing the window saves the position reached since the last timer or seek save (not a kill)."""
  data = tempfile.mkdtemp(prefix='bb-quit-')
  key = os.path.realpath(clip)
  app = launch(clip, data)
  try:
    focus(s)
    s.key_chord('Control_L', 'Right')
    seeked = eventually(lambda: key in entries(data) and entries(data)[key]['position'] > 50)
    before = entries(data).get(key, {}).get('position', 0)
    time.sleep(3)
    s.move(600, 380)
    time.sleep(0.5)
    s.click(*close_button(s))
    try:
      app.wait(timeout=10)
    except subprocess.TimeoutExpired:
      print('app did not exit after the close click', flush=True)
      app.kill()
    after = entries(data).get(key, {}).get('position', 0)
    check('closing the window saves the position', seeked and after > before + 1.5, f'{before} -> {after}')
  finally:
    app.kill()
    app.wait()


def tracks_test(s, data, folder):
  multi = os.path.join(folder, 'multi.mkv')
  subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'lavfi', '-i', 'color=c=black:s=320x180:r=10:d=300',
                  '-f', 'lavfi', '-i', 'sine=f=440:d=300', '-f', 'lavfi', '-i', 'sine=f=880:d=300',
                  '-map', '0', '-map', '1', '-map', '2', '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p',
                  '-c:a', 'aac', multi], check=True)
  key = os.path.realpath(multi)
  os.makedirs(os.path.join(data, 'blockbuster'), exist_ok=True)
  seeded = int(time.time()) - 60  # recent: older positions are forgotten at the start (FR-17)
  with open(os.path.join(data, 'blockbuster', 'resume.json'), 'w') as out:
    json.dump({'version': 1, 'entries': [{'path': key, 'position': 0, 'aid': 2, 'sid': None, 'saved': seeded}]}, out)
  app = launch(multi, data)
  try:
    focus(s)
    # The 10 s timer is the first save that includes the tracks. If the saved track had not been restored, it would
    # write the default (1) over the seeded 2.
    time.sleep(13)
    ok = entries(data).get(key, {}).get('aid') == 2 and entries(data)[key]['saved'] > seeded
    check('saved audio track is restored and saved again', ok, str(entries(data).get(key)))
  finally:
    app.kill()
    app.wait()


def main():
  s = Session(SHOTS)
  data = tempfile.mkdtemp(prefix='bb-data-')
  folder = tempfile.mkdtemp(prefix='bb-res-')
  try:
    position_test(s, data, os.environ['BB_CLIP'])
    tracks_test(s, data, folder)
    quit_test(s, os.environ['BB_CLIP'])
  finally:
    s.close()
  failed = results.count(False)
  print(f'{len(results) - failed} passed, {failed} failed; screenshots in {SHOTS}', flush=True)
  sys.exit(1 if failed else 0)


main()
