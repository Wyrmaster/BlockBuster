"""FR-17 attack scenario (Tester): hostile resume.json and config.json values, a directory or symlink loop in place of
the resume file, 5,000 entries, the age boundary, and an outside writer racing the running player. Private data and
config (App), headless only.

Run: GUI_TEST_TIMEOUT=900 RELEASE=1 tools/gui-test.sh tools/gui-test/tidy_attack_scenario.py [screenshot dir]
"""
import json
import os
import sys
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403

FOLDER = MEDIA + '/folder'
DAY = 86400
GONE = '/no/such/drive/old.mkv'


def path_of(name):
  return os.path.realpath(f'{FOLDER}/{name}')


def entry(name, position, duration, age_days, path=None, age_secs=None):
  age = age_secs if age_secs is not None else age_days * DAY
  item = {'path': path or path_of(name), 'position': position, 'aid': None, 'sid': None, 'saved': int(time.time() - age)}
  if duration is not None:
    item['duration'] = duration
  return item


def resume_file(app):
  return os.path.join(app.data_dir, 'blockbuster', 'resume.json')


def put_raw(app, text):
  os.makedirs(os.path.dirname(resume_file(app)), exist_ok=True)
  with open(resume_file(app), 'w') as out:
    out.write(text)


def run_once(s, app, hold=2.5):
  app.log.clear()
  app.start(FOLDER + '/v2.mp4')
  try:
    ok = eventually(lambda: status() in ('Playing', 'Paused'), 20)
    time.sleep(hold)
    return ok, app.alive()
  finally:
    app.stop()


def valid_resume(app):
  try:
    with open(resume_file(app)) as src:
      data = json.load(src)
    return isinstance(data.get('entries'), list)
  except (OSError, ValueError, AttributeError):
    return False


def corrupt_files(s):
  cases = {
    'truncated': '{"version":1,"entries":[{"path":"/a","pos',
    'empty file': '',
    'wrong root array': '[1,2,3]',
    'entries is a string': '{"entries":"x"}',
    'entries null': '{"entries":null}',
    'entries of wrong types': '{"entries":[1,"a",null,[],{"path":5,"position":"x"},{"path":"/a"}]}',
    'negative position': '{"entries":[{"path":"/a","position":-5,"saved":1}]}',
    'huge position': '{"entries":[{"path":"/a","position":1e308,"duration":1e308,"saved":1e300}]}',
    'huge duration': '{"entries":[{"path":"/a","position":50,"duration":1e999,"saved":1}]}',
    'negative duration': '{"entries":[{"path":"/a","position":50,"duration":-100,"saved":-9}]}',
    'zero duration': '{"entries":[{"path":"/a","position":0,"duration":0,"saved":0}]}',
    'string duration': '{"entries":[{"path":"/a","position":50,"duration":"100","saved":"now"}]}',
    'NaN literal': '{"entries":[{"path":"/a","position":NaN,"duration":Infinity}]}',
    'duplicate keys': '{"entries":[{"path":"/a","position":50,"position":99,"duration":100,"duration":1}],"entries":[]}',
    'saved in future': json.dumps({'entries': [entry('v3.mp4', 50, 100, 0, age_secs=-10 * 365 * DAY)]}),
    'binary garbage': None,
    'invalid utf8': None,
    'deep nesting': '[' * 100000,
  }
  for name, text in cases.items():
    app = App('tatk', config={})
    if name == 'binary garbage':
      os.makedirs(os.path.dirname(resume_file(app)), exist_ok=True)
      with open(resume_file(app), 'wb') as out:
        out.write(os.urandom(4096))
    elif name == 'invalid utf8':
      os.makedirs(os.path.dirname(resume_file(app)), exist_ok=True)
      with open(resume_file(app), 'wb') as out:
        out.write(b'{"entries":[{"path":"\xff\xfe","position":50}]}')
    else:
      put_raw(app, text)
    ok, alive = run_once(s, app)
    check(f'corrupt [{name}]: plays and survives', ok and alive, app.tail(300))
    check(f'corrupt [{name}]: no panic', app.count('panicked') == 0, app.tail(300))


def not_a_file(s):
  app = App('tdir', config={})
  os.makedirs(resume_file(app))  # a directory where the file should be
  ok, alive = run_once(s, app)
  check('resume.json is a directory: plays and survives', ok and alive and app.count('panicked') == 0, app.tail(300))
  app = App('tloop', config={})
  os.makedirs(os.path.dirname(resume_file(app)), exist_ok=True)
  os.symlink(resume_file(app), resume_file(app))  # points to itself
  ok, alive = run_once(s, app)
  check('resume.json is a symlink loop: plays and survives', ok and alive and app.count('panicked') == 0, app.tail(300))
  app = App('tperm', config={})
  put_raw(app, '{"entries":[]}')
  os.chmod(resume_file(app), 0)
  ok, alive = run_once(s, app)
  check('resume.json unreadable (mode 0): plays and survives', ok and alive and app.count('panicked') == 0, app.tail(300))


def probe_rules(s, tag, config, expect_old_removed, expect_96_removed, expect_60_removed=False, old_percent=50):
  """Seeds a 10-day-old entry (old_percent, 40 when the limit is 50 so only age counts), a 96 % one and a 60 % one; reports which survive the start."""
  app = App(tag, config=config)
  put_raw(app, json.dumps({'version': 1, 'entries': [
    entry('v3.mp4', old_percent, 100, 10), entry('v4.mp4', 96, 100, 0), entry('v5.mp4', 60, 100, 0),
    entry('', 50, 100, 400, path=GONE)]}))
  ok, alive = run_once(s, app)
  names = set(app.resume())
  check(f'config {config}: alive', ok and alive, app.tail(300))
  check(f'config {config}: old entry {"removed" if expect_old_removed else "kept"}',
        ('v3.mp4' not in names) == expect_old_removed, str(sorted(names)))
  check(f'config {config}: 96 % entry {"removed" if expect_96_removed else "kept"}',
        ('v4.mp4' not in names) == expect_96_removed, str(sorted(names)))
  check(f'config {config}: 60 % entry {"removed" if expect_60_removed else "kept"}',
        ('v5.mp4' not in names) == expect_60_removed, str(sorted(names)))
  check(f'config {config}: missing-file entry kept', 'old.mkv' in names, str(sorted(names)))


def configs(s):
  probe_rules(s, 'tc1', {'resume_forget_days': 'x', 'resume_watched_percent': 'y'}, True, True)         # defaults
  probe_rules(s, 'tc2', {'resume_forget_days': -1, 'resume_watched_percent': -5}, True, True)           # defaults
  probe_rules(s, 'tc3', {'resume_forget_days': 0, 'resume_watched_percent': 50}, False, True, True, 40)  # never; 50 %
  probe_rules(s, 'tc4', {'resume_forget_days': 99999, 'resume_watched_percent': 1000}, True, True)      # defaults
  probe_rules(s, 'tc5', {'resume_forget_days': 10.5, 'resume_watched_percent': 97.5}, False, False)     # rounds to 11 days, 98 %
  probe_rules(s, 'tc6', {'resume_forget_days': 30, 'resume_watched_percent': 100}, False, False)        # 100 % only
  probe_rules(s, 'tc7', '{"resume_forget_days":null,"resume_watched_percent":[95]}', True, True)
  probe_rules(s, 'tc8', {'resume_forget_days': 1e30, 'resume_watched_percent': 1e30}, True, True)
  probe_rules(s, 'tc9', '{"resume_forget_days":3650,"resume_watched_percent":50}', False, True, True, 40)


def boundary(s):
  app = App('tbound', config={})
  put_raw(app, json.dumps({'version': 1, 'entries': [
    entry('v3.mp4', 50, 100, 0, age_secs=7 * DAY - 90),     # just inside 7 days: stays
    entry('v4.mp4', 50, 100, 0, age_secs=7 * DAY + 180),    # just past: goes
    entry('v5.mp4', 95, 100, 0),                            # exactly 95 %: goes ("at or beyond")
    entry('v10.mp4', 94.99, 100, 0)]}))                     # just below: stays
  ok, alive = run_once(s, app)
  names = set(app.resume())
  check('boundary: 7 d minus 90 s stays', 'v3.mp4' in names, str(sorted(names)))
  check('boundary: 7 d plus 180 s goes', 'v4.mp4' not in names, str(sorted(names)))
  check('boundary: exactly 95 % goes', 'v5.mp4' not in names, str(sorted(names)))
  check('boundary: 94.99 % stays', 'v10.mp4' in names, str(sorted(names)))


def many(s):
  app = App('tmany', config={})
  entries = []
  for i in range(5000):
    kind = i % 4
    path = f'/no/such/drive/f{i}.mkv' if kind == 0 else path_of(f'v{3 + i % 3}.mp4') + f'.{i}'
    entries.append(entry('', 50 if kind != 2 else 99, 100, 10 if kind == 1 else 0, path=path))
  entries.append(entry('v3.mp4', 50, 100, 0))
  put_raw(app, json.dumps({'version': 1, 'entries': entries}))
  begin = time.time()
  app.start(FOLDER + '/v2.mp4')
  try:
    ok = eventually(lambda: status() in ('Playing', 'Paused'), 30)
    took = time.time() - begin
    check('5000 entries: starts and plays', ok and app.alive(), app.tail(300))
    check('5000 entries: start within 15 s', took < 15, f'{took:.1f}s')
    time.sleep(1.5)
    with open(resume_file(app)) as src:
      data = json.load(src)
    paths = [e['path'] for e in data['entries']]
    # nonexistent files never pruned (kinds 0..3 all point to missing files except v3.mp4): all kept
    check('5000 entries: entries of missing files all kept', len(paths) >= 5000, str(len(paths)))
    check('5000 entries: no duplicate paths', len(paths) == len(set(paths)), '')
  finally:
    app.stop()


def racing_writer(s):
  app = App('trace', config={})
  put_raw(app, json.dumps({'version': 1, 'entries': [entry('v5.mp4', 50, 100, 0)]}))
  app.start(FOLDER + '/v2.mp4')
  stop = threading.Event()

  def writer():
    n = 0
    while not stop.is_set():
      n += 1
      tmp = resume_file(app) + '.ext'
      with open(tmp, 'w') as out:
        json.dump({'version': 1, 'entries': [entry('v5.mp4', 50, 100, 0), entry('', n % 90, 100, 0, path=f'/x/{n}.mkv')]}, out)
      os.replace(tmp, resume_file(app))
      time.sleep(0.05)

  try:
    eventually(lambda: status() == 'Playing', 20)
    box = window_box(s)
    thread = threading.Thread(target=writer, daemon=True)
    thread.start()
    focus(s, box)
    for _ in range(12):
      press(s, 'Control_L', 'Right')
      time.sleep(0.4)
    stop.set()
    thread.join()
    time.sleep(1)
    check('racing writer: app alive and file valid JSON', app.alive() and valid_resume(app) and app.count('panicked') == 0,
          app.tail(300))
  finally:
    stop.set()
    app.stop()


def main():
  s = Session(SHOTS)
  try:
    corrupt_files(s)
    not_a_file(s)
    configs(s)
    boundary(s)
    many(s)
    racing_writer(s)
  finally:
    s.close()
  finish()


main()
