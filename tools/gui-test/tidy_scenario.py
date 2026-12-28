"""FR-17 scenario: saved positions are tidied. At the start (AC-17.4), through the preferences rows and the "Clean up
saved positions now" button (AC-17.5), with the length-less and missing-file entries left alone (AC-17.3, AC-17.6),
Stop at 0 surviving the rules, a file that plays to its end losing its entry (AC-17.2), and the settings in
config.json (AC-17.7). Data and config are private (App), so the real resume file is never touched.

Run: RELEASE=1 tools/gui-test.sh tools/gui-test/tidy_scenario.py [screenshot dir]
"""
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403
from bbt import _gio  # noqa: E402

FOLDER = MEDIA + '/folder'
DAY = 86400
GONE = '/no/such/drive/old.mkv'
# Preferences, Settings page scrolled to its end, on the 1000x640 window (see tidy-1-prefs.png)
X_MINUS, X_PLUS = 1154, 1194
Y_DAYS, Y_PERCENT, Y_CLEAN = 505, 560, 615
X_CLEAN = 1096


def path_of(name):
  return os.path.realpath(f'{FOLDER}/{name}')


def entry(name, position, duration, age_days, path=None):
  item = {'path': path or path_of(name), 'position': position, 'aid': None, 'sid': None,
          'saved': int(time.time() - age_days * DAY)}
  if duration is not None:
    item['duration'] = duration
  return item


def write_entries(app, entries):
  """Replaces the resume file the way the player does (temp file, rename), so the running player notices."""
  folder = os.path.join(app.data_dir, 'blockbuster')
  os.makedirs(folder, exist_ok=True)
  tmp = os.path.join(folder, 'resume.json.tmp')
  with open(tmp, 'w') as out:
    json.dump({'version': 1, 'entries': entries}, out)
  os.replace(tmp, os.path.join(folder, 'resume.json'))


def saved(app):
  return set(app.resume())


def scroll_prefs(s):
  s.move(960, 600)
  s.wheel(8)
  time.sleep(0.8)


def cfg(app, key):
  return (app.read_config() or {}).get(key)


def seeded_run(s):
  app = App('tidy')
  write_entries(app, [
    entry('v3.mp4', 50, 100, 10),              # old: goes (age)
    entry('v4.mp4', 99, 100, 0),               # 99 % of its length: goes (watched)
    entry('v5.mp4', 40, 100, 0),               # fine: stays
    entry('v10.mp4', 30, None, 0),             # no length, recent: stays
    entry('v1.mp4', 30, None, 10),             # no length, old: goes by age only
    entry('', 50, 100, 30, path=GONE),         # file missing: untouched by every rule
  ])
  app.start(FOLDER + '/v2.mp4')
  try:
    eventually(lambda: status() == 'Playing', 15)
    box = window_box(s)
    time.sleep(1)
    names = saved(app)
    check('start: old and watched positions are gone', not names & {'v3.mp4', 'v4.mp4', 'v1.mp4'}, str(sorted(names)))
    check('start: recent, length-less and missing-file positions stay',
          {'v5.mp4', 'v10.mp4', 'old.mkv'} <= names, str(sorted(names)))

    # the running video keeps its position below the limit
    focus(s, box)
    press(s, 'Control_L', 'Right')
    ok = eventually(lambda: 'v2.mp4' in app.resume() and app.resume()['v2.mp4'].get('duration'), 10)
    check('the running video is saved with its length', ok, str(app.resume().get('v2.mp4')))

    # the button
    running = app.resume()['v2.mp4']
    open_prefs(s, box, page=0)
    scroll_prefs(s)
    s.shot('tidy-1-prefs')
    check('preferences are open', prefs_open(s))
    check('the config has no limits yet (defaults apply)', cfg(app, 'resume_forget_days') in (None, 7))
    # written right before the click, so no save of the running video prunes them first
    write_entries(app, [
      entry('v3.mp4', 50, 100, 10), entry('v4.mp4', 96, 100, 0), entry('v5.mp4', 90, 100, 0),
      entry('v10.mp4', 30, None, 0), entry('', 50, 100, 30, path=GONE),
      running,
    ])
    s.click(X_CLEAN, Y_CLEAN)
    time.sleep(1.2)
    s.shot('tidy-2-cleaned')
    names = saved(app)
    check('the button removes the old and the watched position', not names & {'v3.mp4', 'v4.mp4'}, str(sorted(names)))
    check('the button keeps 90 % (limit 95), the length-less and the missing-file position',
          {'v5.mp4', 'v10.mp4', 'old.mkv', 'v2.mp4'} <= names, str(sorted(names)))

    # the rows: 95 -> 90 makes the 90 % entry watched; days 7 -> 0 keeps old ones
    for _ in range(5):
      s.click(X_MINUS, Y_PERCENT)
      time.sleep(0.2)
    for _ in range(7):
      s.click(X_MINUS, Y_DAYS)
      time.sleep(0.2)
    time.sleep(0.8)
    check('the percent row saves resume_watched_percent', cfg(app, 'resume_watched_percent') == 90, str(app.read_config()))
    check('the days row saves resume_forget_days', cfg(app, 'resume_forget_days') == 0, str(app.read_config()))
    write_entries(app, [
      entry('v3.mp4', 50, 100, 400), entry('v5.mp4', 90, 100, 0), entry('v10.mp4', 30, None, 0), running,
    ])
    s.click(X_CLEAN, Y_CLEAN)
    time.sleep(1.2)
    s.shot('tidy-3-limits-changed')
    names = saved(app)
    check('days 0 keeps a year-old position', 'v3.mp4' in names, str(sorted(names)))
    check('percent 90 removes the 90 % position', 'v5.mp4' not in names and 'v10.mp4' in names, str(sorted(names)))

    # Stop rewinds to 0 and the entry stays through the rules
    close_prefs(s)
    focus(s, box)
    mpris(method='Stop')
    ok = eventually(lambda: status() == 'Paused' and app.resume().get('v2.mp4', {}).get('position') == 0, 8)
    check('Stop saves position 0 for the video', ok, str(app.resume().get('v2.mp4')))
    open_prefs(s, box, page=0)
    scroll_prefs(s)
    s.click(X_CLEAN, Y_CLEAN)
    time.sleep(1.2)
    check('Stop at 0 survives the clean-up', app.resume().get('v2.mp4', {}).get('position') == 0, str(app.resume().get('v2.mp4')))
    close_prefs(s)
    check('app alive', app.alive())
  finally:
    print(app.tail(), flush=True)
    app.stop()
  return app


def persistence(s, app):
  app.log.clear()
  app.start(FOLDER + '/v2.mp4')
  try:
    eventually(lambda: status() in ('Playing', 'Paused'), 15)
    box = window_box(s)
    time.sleep(1)
    open_prefs(s, box, page=0)
    scroll_prefs(s)
    s.shot('tidy-4-restart')
    check('the limits persist across the restart', cfg(app, 'resume_watched_percent') == 90 and cfg(app, 'resume_forget_days') == 0)
    close_prefs(s)
  finally:
    app.stop()


def end_run(s):
  """A file that plays to its end loses its saved position."""
  app = App('tidy-end', config={'resume_watched_percent': 100})
  clip = os.path.join(app.home, 'short.mp4')
  subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'lavfi', '-i', 'color=c=black:s=160x90:r=10:d=45',
                  '-f', 'lavfi', '-i', 'sine=f=440:d=45', '-c:v', 'libx264', '-preset', 'ultrafast',
                  '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-shortest', clip], check=True)
  app.start(clip)
  try:
    eventually(lambda: status() == 'Playing', 15)
    box = window_box(s)
    time.sleep(1)
    focus(s, box)
    Gio, GLib = _gio()
    mpris(method='Seek', args=GLib.Variant('(x)', (36_000_000,)))
    ok = eventually(lambda: app.resume().get('short.mp4', {}).get('position', 0) > 30, 8)
    check('a seek near the end saves the position', ok, str(app.resume().get('short.mp4')))
    gone = eventually(lambda: 'short.mp4' not in app.resume() and app.count('player event EndOfFile') > 0, 20)
    check('playing to the end drops the saved position', gone, str(app.resume().get('short.mp4')))
  finally:
    print(app.tail(), flush=True)
    app.stop()


def main():
  s = Session(SHOTS)
  try:
    app = seeded_run(s)
    persistence(s, app)
    end_run(s)
  finally:
    s.close()
  finish()


main()
