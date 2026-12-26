"""Unplayable and oddly named files: a broken file in a playlist is skipped (and the list gives up after one full pass
of failures), and a file name that is not UTF-8 plays and gets an unambiguous resume key. Private XDG dirs.

Run: tools/gui-test.sh tools/gui-test/broken_scenario.py [screenshot dir]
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


def played():
  return [os.path.basename(line.split('playing ')[1].strip()) for line in LOG if 'playing ' in line]


def eventually(condition, timeout=10.0):
  end = time.time() + timeout
  while True:
    result = condition()
    if result or time.time() >= end:
      return result
    time.sleep(0.3)


def clip(path, seconds=3):
  subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'lavfi', '-i', f'color=c=black:s=320x180:r=10:d={seconds}',
                  '-f', 'lavfi', '-i', f'sine=f=440:d={seconds}', '-shortest', '-c:v', 'libx264', '-preset', 'ultrafast',
                  '-pix_fmt', 'yuv420p', '-c:a', 'aac', path], check=True)


def launch(target, data):
  LOG.clear()
  env = dict(os.environ, GTK_A11Y='none', G_MESSAGES_DEBUG='blockbuster', GDK_DEBUG='no-portals',
             XDG_DATA_HOME=data, XDG_CONFIG_HOME=data)
  app = subprocess.Popen([os.environ['BB_BINARY'], target], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
  threading.Thread(target=lambda: [LOG.append(line) for line in app.stdout], daemon=True).start()
  return app


def skip_test(data):
  folder = tempfile.mkdtemp(prefix='bb-skip-')
  clip(os.path.join(folder, 'a1.mp4'))
  clip(os.path.join(folder, 'c3.mp4'))
  with open(os.path.join(folder, 'b-broken.mp4'), 'w') as out:
    out.write('not a video')
  app = launch(folder, data)
  try:
    check('a broken file is skipped and the next one plays',
          eventually(lambda: played() == ['a1.mp4', 'b-broken.mp4', 'c3.mp4'], 15), str(played()))
  finally:
    app.kill()
    app.wait()


def all_broken_test(data):
  folder = tempfile.mkdtemp(prefix='bb-allbad-')
  for name in ['bad1.mp4', 'bad2.mp4']:
    with open(os.path.join(folder, name), 'w') as out:
      out.write('not a video')
  app = launch(folder, data)
  try:
    time.sleep(6)
    check('a list of broken files is tried once and then left alone', played() == ['bad1.mp4', 'bad2.mp4'], str(played()))
  finally:
    app.kill()
    app.wait()


def odd_name_test(s, data):
  folder = tempfile.mkdtemp(prefix='bb-odd-')
  odd = os.path.join(os.fsencode(folder), b'odd-\xff.mp4')
  clip(odd)
  app = launch(odd.decode('utf-8', 'surrogateescape'), data)
  try:
    ok = eventually(lambda: len(played()) == 1 and not any('Cannot' in l or 'cannot' in l for l in LOG), 8)
    check('a file name that is not UTF-8 loads', ok, str(played()))
    time.sleep(2.5)
    s.move(600, 380)
    s.click(440, 237)
    s.key('Shift_L')
    s.key('space')  # pause saves the position
    path = os.path.join(data, 'blockbuster', 'resume.json')
    keys = eventually(lambda: os.path.exists(path) and any(e['path'].startswith('nonutf8:') for e in json.load(open(path))['entries']), 6)
    check('its resume key is unambiguous text', keys, open(path).read() if os.path.exists(path) else 'no file')
  finally:
    app.kill()
    app.wait()


def main():
  s = Session(SHOTS)
  try:
    skip_test(tempfile.mkdtemp(prefix='bb-data-'))
    all_broken_test(tempfile.mkdtemp(prefix='bb-data-'))
    odd_name_test(s, tempfile.mkdtemp(prefix='bb-data-'))
  finally:
    s.close()
  failed = results.count(False)
  print(f'{len(results) - failed} passed, {failed} failed; screenshots in {SHOTS}', flush=True)
  sys.exit(1 if failed else 0)


main()
