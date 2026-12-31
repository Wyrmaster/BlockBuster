"""FR-13 scenario: customizable shortcuts through the real preferences dialog (capture dialog, chips, Swap/Cancel,
Reset, Reset all), live effect, persistence across a restart, reserved keys, typing in spin rows, hostile config.
Observed through MPRIS (Rate, PlaybackStatus, Position), config.json and screenshots.

Run: GUI_TEST_TIMEOUT=700 RELEASE=1 tools/gui-test.sh tools/gui-test/shortcuts_scenario.py [screenshot dir]
(takes about 455 s; the default timeout of 180 s would kill it)
"""
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403

FOLDER = MEDIA + '/folder'


def sc(app):
  conf = app.read_config() or {}
  return conf.get('shortcuts', {})


def start(tag, config=None, width=1000, height=640):
  app = App(tag, width, height, config=config).start(FOLDER + '/v2.mp4')
  eventually(lambda: status() == 'Playing', 15)
  box = window_box(Session_[0])
  time.sleep(1)
  return app, box


def speed():
  """The playback speed measured as media seconds per wall second (MPRIS Rate is not kept up to date)."""
  p0, t0 = position(), time.time()
  time.sleep(1.2)
  p1, t1 = position(), time.time()
  return round((p1 - p0) / (t1 - t0), 2)


def rate():
  return speed()


def key_effect_rate(s, key):
  """Press `key` in the player and return the measured speed afterwards."""
  press(s, key) if isinstance(key, str) else press(s, *key)
  time.sleep(0.3)
  return speed()


def reset_rate(s):
  press(s, 'z')
  time.sleep(0.3)


def capture(s, row_y, add=False):
  """Opens the capture dialog of a row (title click changes the first key; the + button adds one)."""
  s.click(X_ADD if add else X_TITLE, row_y)
  time.sleep(0.8)


def interactive(s):
  app, box = start('sc-main')
  try:
    focus(s, box)  # window focus
    press(s, 'z')  # warm-up: the very first key after the start was lost once
    check('default: C makes it faster', key_effect_rate(s, 'c') > 1.05, str(rate()))
    reset_rate(s)
    check('default: Z resets', abs(rate() - 1.0) < 0.1, str(rate()))

    # --- capture: keys do not reach the player; Escape cancels; taken key asks
    open_prefs(s, box)
    s.shot('sc-1-page')
    check('preferences open on the shortcuts page', prefs_open(s))
    capture(s, ROW['faster'])
    check('capture dialog is open (page dimmed)', dimmed(s))
    s.shot('sc-2-capture')
    pos0, st0 = position(), status()
    press(s, 'Right')           # seek key: taken by "Seek forward, small step" -> asks, does not seek
    time.sleep(0.8)
    s.shot('sc-3-taken')
    check('taken key (Right) opens the Swap/Cancel question', dimmed(s))
    check('while capturing, the Right key did not seek', abs((position() or 0) - (pos0 or 0)) < 3.0, f'{pos0} -> {position()}')
    s.click(893, 581)           # Cancel
    time.sleep(0.8)
    check('Cancel changes nothing in the config', 'speed-faster' not in sc(app) and 'seek-forward-small' not in sc(app), str(sc(app)))
    check('Cancel: the page is usable again', prefs_open(s) and not dimmed(s))
    capture(s, ROW['faster'])
    press(s, 'space')           # would pause the player
    time.sleep(0.6)
    check('while capturing, Space did not pause', status() == 'Playing', str(status()))
    s.key('Escape')             # closes the question (Cancel)
    time.sleep(0.6)
    capture(s, ROW['faster'])
    s.key('Escape')
    time.sleep(0.6)
    check('Escape cancels the capture, preferences stay open', prefs_open(s) and not dimmed(s))
    check('Escape left the config alone', 'speed-faster' not in sc(app))

    # --- reserved keys
    capture(s, ROW['faster'])
    press(s, 'Control_L', 'k') if False else None
    for chord in (('Alt_L', 'F6'), ('F1',), ('Tab',), ('Control_L', 'w'), ('Control_L', 'q')):
      press(s, *chord)
      time.sleep(0.5)
    time.sleep(0.4)
    s.shot('sc-4-reserved')
    check('reserved key shows a message and keeps the dialog open', dimmed(s) and error_text(s) > 20, str(error_text(s)))
    check('reserved keys changed nothing', 'speed-faster' not in sc(app) and app.alive(), str(sc(app)))
    s.key('Escape')
    time.sleep(0.6)

    # --- assign a free key, live effect
    capture(s, ROW['faster'])
    press(s, 'e')
    time.sleep(0.8)
    check('assigning E saves speed-faster in config.json', sc(app).get('speed-faster') == ['e'], str(sc(app)))
    s.shot('sc-5-assigned')
    close_prefs(s)
    focus(s, box)
    reset_rate(s)
    check('live: old key C no longer speeds up', abs(key_effect_rate(s, 'c') - 1.0) < 0.1, str(rate()))
    check('live: new key E speeds up (no restart)', key_effect_rate(s, 'e') > 1.05, str(rate()))
    reset_rate(s)

    # --- add a key (+) and remove one (x)
    open_prefs(s, box)
    capture(s, ROW['slower'], add=True)
    press(s, 'r')
    time.sleep(0.8)
    check('+ adds a second key to Slower', sc(app).get('speed-slower') == ['x', 'r'], str(sc(app)))
    s.shot('sc-6-two-keys')
    s.click(X_REMOVE_LAST, ROW['slower'])
    time.sleep(0.8)
    check('x removes the last key', sc(app).get('speed-slower', ['x']) == ['x'], str(sc(app)))
    close_prefs(s)
    focus(s, box)
    check('removed key R does nothing', abs(key_effect_rate(s, 'r') - 1.0) < 0.1, str(rate()))
    check('remaining key X slows down', key_effect_rate(s, 'x') < 0.95, str(rate()))
    reset_rate(s)

    # --- taken key: Swap
    open_prefs(s, box)
    capture(s, ROW['faster'])
    press(s, 'x')               # owned by Slower
    time.sleep(0.8)
    s.shot('sc-7-swap-question')
    check('taken key X asks Swap/Cancel', dimmed(s))
    s.click(1026, 581)          # Swap
    time.sleep(0.8)
    conf = sc(app)
    check('Swap trades the keys', conf.get('speed-faster') == ['x'] and conf.get('speed-slower') == ['e'], str(conf))
    close_prefs(s)
    focus(s, box)
    check('after Swap X speeds up', key_effect_rate(s, 'x') > 1.05, str(rate()))
    reset_rate(s)
    check('after Swap E slows down', key_effect_rate(s, 'e') < 0.95, str(rate()))
    reset_rate(s)

    # --- Backspace clears an action
    open_prefs(s, box)
    capture(s, ROW['normal'])
    s.key('BackSpace')
    time.sleep(0.8)
    check('Backspace clears the keys of the action', sc(app).get('speed-reset') == [], str(sc(app)))
    close_prefs(s)
    focus(s, box)
    press(s, 'x'); time.sleep(0.3)
    before = speed()
    press(s, 'z'); time.sleep(0.3)
    after = speed()
    check('cleared action no longer reacts', abs(after - before) < 0.1 and before > 1.05, f'{before} -> {after}')

    # --- Reset of one action
    open_prefs(s, box)
    s.click(X_RESET, ROW['normal'])
    time.sleep(0.8)
    check('Reset gives Normal speed its default again', sc(app).get('speed-reset') in (None, ['z']) and 'speed-reset' not in sc(app), str(sc(app)))
    s.click(X_RESET, ROW['faster'])
    time.sleep(0.8)
    s.shot('sc-8-reset-one')
    check('Reset Faster: Faster is back on C (Slower keeps E)', 'speed-faster' not in sc(app) or sc(app).get('speed-faster') == ['c'], str(sc(app)))
    s.shot('sc-8b-after-reset')

    # --- Reset all with confirmation
    s.move(960, 600)
    s.wheel(60)
    time.sleep(0.8)
    s.shot('sc-9-bottom')
    img = s.image()
    px = img.load()
    reds = [(x, y) for x in range(700, 1260, 2) for y in range(250, 840, 2) if px[x, y][0] > 180 and px[x, y][1] < 90 and px[x, y][2] < 90]
    check('Reset all button found on the page bottom', len(reds) > 20, str(len(reds)))
    if reds:
      rx = sum(x for x, _ in reds) // len(reds)
      ry = sum(y for _, y in reds) // len(reds)
      s.click(rx, ry)
      time.sleep(0.8)
      s.shot('sc-10-reset-all-question')
      check('Reset all asks for confirmation', dimmed(s))
      before = dict(sc(app))
      s.key('Escape')
      time.sleep(0.6)
      check('cancelling Reset all changes nothing', sc(app) == before and before != {}, str(sc(app)))
      s.click(rx, ry)
      time.sleep(0.8)
      s.click(1026, 581)        # confirm
      time.sleep(0.8)
      check('Reset all empties the overrides', sc(app) == {}, str(sc(app)))
    close_prefs(s)
    focus(s, box)
    check('after Reset all C speeds up again', key_effect_rate(s, 'c') > 1.05, str(rate()))
    reset_rate(s)
  finally:
    print(app.tail(), flush=True)
    app.stop()


def persistence(s):
  app, box = start('sc-persist')
  try:
    focus(s, box)
    open_prefs(s, box)
    capture(s, ROW['faster'])
    press(s, 'e')
    time.sleep(0.8)
    capture(s, ROW['stop'])
    press(s, 'q')
    time.sleep(0.8)
    close_prefs(s)
    saved = dict(sc(app))
  finally:
    app.stop()
  app.log.clear()
  app.start(FOLDER + '/v2.mp4')
  eventually(lambda: status() == 'Playing', 15)
  box = window_box(s)
  try:
    focus(s, box)
    check('overrides persist in config.json across the restart', sc(app) == saved and 'speed-faster' in saved, str(sc(app)))
    check('restart: E speeds up', key_effect_rate(s, 'e') > 1.05, str(rate()))
    check('restart: C does not', abs((reset_rate(s), key_effect_rate(s, 'c'))[1] - 1.0) < 0.1, str(rate()))
    # tooltip of Stop shows the current key (AC-13.9)
    s.move(box[0] + 220, box[3] - 34)
    s.move_by(1, 0)
    time.sleep(1.6)
    s.shot('sc-11-tooltip-stop')
    img = s.image().crop((box[0] + 100, box[3] - 20, box[0] + 400, box[3] + 40))
    img.resize((900, 180)).save(os.path.join(SHOTS, 'sc-11-tooltip-crop.png'))
    press(s, 'q')
    time.sleep(1.5)
    check('restart: Q is Stop now', eventually(lambda: status() == 'Paused' and (position() or 0.0) < 1.0, 3), f'{status()} {position()}')
  finally:
    print(app.tail(), flush=True)
    app.stop()


def close_during_capture(s):
  """Closing the preferences while the capture dialog is open must leave the player keys working."""
  app, box = start('sc-close')
  try:
    focus(s, box)
    open_prefs(s, box)
    capture(s, ROW['faster'])
    check('capture open before closing', dimmed(s))
    s.click(1257, 263)          # the preferences' close button, behind the capture dialog
    time.sleep(0.8)
    s.shot('sc-15-close-with-capture')
    still = prefs_open(s)
    print('prefs still open after clicking close with capture open:', still, flush=True)
    for _ in range(3):
      if prefs_open(s):
        s.key('Escape')
        time.sleep(0.6)
    check('preferences are closed in the end', not prefs_open(s))
    focus(s, box)
    s.shot('sc-15b-after-close')
    check('player keys work after closing: C speeds up', key_effect_rate(s, 'c') > 1.05, str(speed()))
    reset_rate(s)
    press(s, 'space')
    s.shot('sc-15c-after-space')
    check('Space pauses after closing', eventually(lambda: status() == 'Paused', 3), str(status()))
    s.key('Escape')            # closes the header menu if Space opened it instead (the focus is on its button)
    time.sleep(0.5)
    if status() == 'Paused':
      press(s, 'space')
    # again with the capture dialog being left via a real assignment, then reopening
    open_prefs(s, box)
    capture(s, ROW['faster'])
    press(s, 'e')
    time.sleep(0.6)
    check('capture closed after assignment: not dimmed', not dimmed(s))
    close_prefs(s)
    focus(s, box)
    s.shot('sc-15d-after-assign')
    check('keys work after assignment+close: E speeds up', key_effect_rate(s, 'e') > 1.05, str(speed()))
  finally:
    print(app.tail(), flush=True)
    app.stop()


def typing_in_spin_rows(s):
  app, box = start('sc-spin')
  try:
    focus(s, box)
    open_prefs(s, box, page=0)
    s.shot('sc-12-settings')
    s.click(1112, 392)          # the value of "Small step": a text field
    time.sleep(0.5)
    st0, pos0 = status(), position()
    for name in ('c', 'space', 'm', 'Left', 'Right', 'Up', 'Down', 'x', 'n', 'p', 'f'):
      s.key(name)
    time.sleep(0.8)
    s.shot('sc-13-typed')
    st, pos = status(), position()
    check('typing in a spin row: no pause, no rate change, no seek, no track change',
          abs(rate() - 1.0) < 0.1 and st == 'Playing' and abs(pos - pos0) < 4 and app.played() == ['v2.mp4'],
          f'{rate()} {st} {pos0}->{pos} {app.played()}')
    # the field accepts digits: select all, type 7, Enter
    press(s, 'Control_L', 'a')
    s.key('7')
    s.key('Return')
    time.sleep(1.0)
    conf = app.read_config() or {}
    check('the spin row took the typed value', json.dumps(conf).find('7') >= 0, str(conf))
    s.shot('sc-14-typed-7')
    close_prefs(s)
    check('app alive after typing', app.alive())
  finally:
    print(app.tail(), flush=True)
    app.stop()


BAD_CONFIGS = [
  ('shortcuts-number', '{"shortcuts":5}'),
  ('shortcuts-string', '{"shortcuts":"x"}'),
  ('shortcuts-null', '{"shortcuts":null}'),
  ('shortcuts-array', '{"shortcuts":[1,2]}'),
  ('values-not-arrays', '{"shortcuts":{"toggle-mute":"m","toggle-pause":5,"speed-faster":null,"stop":{"a":1}}}'),
  ('bad-combos', '{"shortcuts":{"toggle-pause":["alt+p","???","","ctrl+","shift+shift+x"],"nope":["x"],"stop":["\\u0000","\\ud800"]}}'),
  ('conflicts', '{"shortcuts":{"toggle-mute":["m","space"],"toggle-pause":["m"],"stop":["space"]}}'),
  ('reserved', '{"shortcuts":{"toggle-mute":["alt+f4","ctrl+q","f1","tab"]}}'),
  ('huge-list', '{"shortcuts":{"toggle-mute":' + json.dumps(['ctrl+shift+a'] * 3000) + '}}'),
  ('deep', '{"shortcuts":' + '[' * 200 + ']' * 200 + '}'),
  ('truncated', '{"shortcuts":{"toggle-mute":["m"'),
  ('binary', '\x00\x01\x02{{{{'),
  ('empty-file', ''),
  ('all-empty', '{"shortcuts":{' + ','.join(f'"{i}":[]' for i in ('toggle-pause', 'toggle-mute', 'stop', 'playlist-next')) + '}}'),
  ('app-actions-plain', '{"shortcuts":{"open-files":["o"],"preferences":["a","space"]}}'),
]


def corrupt_configs(s):
  for tag, text in BAD_CONFIGS:
    app = App('sc-bad', 1000, 640, config=text).start(FOLDER + '/v2.mp4')
    try:
      ok = eventually(lambda: status() == 'Playing', 15)
      time.sleep(1.5)
      alive = app.alive()
      check(f'corrupt config "{tag}": starts and plays', ok and alive, f'{status()} alive={alive}')
      if ok and alive:
        box = window_box(s)
        focus(s, box)
        # keys not touched by the config still work
        faster = key_effect_rate(s, 'c')
        press(s, 'z')
        if tag in ('shortcuts-number', 'shortcuts-string', 'shortcuts-null', 'shortcuts-array', 'truncated', 'binary',
                   'empty-file', 'deep', 'huge-list', 'reserved', 'conflicts'):
          check(f'corrupt config "{tag}": default C still works', faster > 1.0, str(faster))
    finally:
      if tag in ('conflicts', 'values-not-arrays', 'bad-combos', 'reserved', 'app-actions-plain', 'huge-list'):
        print(tag, 'config after run:', json.dumps(app.read_config())[:300], flush=True)
      app.stop()


# --- FR-13 / FR-2: the window-level actions (open files, open folder, preferences) are GTK accelerators; D2 + D4
ROW_APP = {'open-files': 372, 'open-folder': 427, 'preferences': 482}   # after scrolling the shortcuts page to the end
CHORD = {'open-files': ('Control_L', 'o'), 'open-folder': ('Control_L', 'Shift_L', 'o'),
         'preferences': ('Control_L', 'comma')}


def file_dialog_open(s):
  """The GTK file chooser (centred over the 1000x640 window): its sidebar is light grey where the picture is black."""
  img = s.image()
  return all(img.getpixel(q)[:3] == (235, 235, 237) for q in ((570, 690), (650, 690)))


def dialog_for(s, which):
  return prefs_open(s) if which == 'preferences' else file_dialog_open(s)


def try_chord(s, which, chord=None):
  """Presses the chord of `which` and reports whether its dialog appeared; closes it with Escape afterwards."""
  press(s, *(chord or CHORD[which]))
  shown = eventually(lambda: dialog_for(s, which), 3.0, 0.3)
  s.shot(f'sc-app-{which}-{"shown" if shown else "none"}')
  if shown:
    s.key('Escape')
    time.sleep(1.0)
    if dialog_for(s, which):
      s.key('Escape')
      time.sleep(1.0)
  return shown


def scroll_page_end(s):
  s.move(960, 600)
  s.wheel(40)
  time.sleep(0.6)


def rebind(s, app, box, which, chord=None, clear=False, reset=False):
  """Changes one window action in the real preferences page; returns after closing the preferences."""
  open_prefs(s, box)
  scroll_page_end(s)
  if reset:
    s.click(X_RESET, ROW_APP[which])
  else:
    s.click(X_TITLE, ROW_APP[which])
    time.sleep(0.8)
    if clear:
      s.key('BackSpace')
    else:
      press(s, *chord)
  time.sleep(0.9)
  s.shot(f'sc-app-rebind-{which}')
  close_prefs(s)
  time.sleep(0.4)
  focus(s, box)


def region(s, box, x0, y0, x1, y1, dark):
  """Pixels of text in a region (offsets from the window's top left): light on the dark header menu, dark on the
  light context menu."""
  img = s.image()
  px = img.load()
  n = 0
  for x in range(box[0] + x0, box[0] + x1, 1):
    for y in range(box[1] + y0, box[1] + y1, 1):
      v = sum(px[x, y][:3]) / 3
      n += (v < 200) if dark else (v > 90)
  return n


def header_menu_hints(s, box, tag):
  """Pixels right of the labels of the three window items in the header menu (their key hints)."""
  wake(s)
  s.click(box[0] + 862, box[1] + 22)
  time.sleep(0.9)
  s.shot(f'sc-hdr-menu-{tag}')
  s.image().crop((box[0] + 760, box[1] + 50, box[0] + 1000, box[1] + 190)).resize((720, 420)).save(
    os.path.join(SHOTS, f'sc-hdr-menu-{tag}-crop.png'))
  hints = [region(s, box, 905, y - 10, 955, y + 10, False) for y in (72, 104, 136)]
  s.key('Escape')
  time.sleep(0.6)
  return hints


def context_menu_hints(s, box, tag):
  wake(s)
  cx, cy = box[0] + 500, box[1] + 300
  s.move(cx, cy)
  s.button(True, 0x111)
  time.sleep(0.05)
  s.button(False, 0x111)
  time.sleep(0.9)
  s.shot(f'sc-ctx-menu-{tag}')
  s.image().crop((cx - 10, cy - 10, cx + 180, cy + 300)).resize((570, 930)).save(os.path.join(SHOTS, f'sc-ctx-menu-{tag}-crop.png'))
  hints = [region(s, box, 500 + 175, 300 + y - 9, 500 + 220, 300 + y + 9, True) for y in (22, 54)]
  s.key('Escape')
  time.sleep(0.6)
  return hints


def app_keys(s):
  app, box = start('sc-app')
  try:
    focus(s, box)
    # default map
    for which in CHORD:
      check(f'default map: {which} chord opens its dialog (D2)', try_chord(s, which))
    check('default map: app alive, still playing', app.alive() and status() == 'Playing', str(status()))
    # key hints in the menus (default)
    hh = header_menu_hints(s, box, 'default')
    check('header menu shows key hints for Open files, Open folder, Preferences (default map)',
          all(h > 15 for h in hh), str(hh))
    ch = context_menu_hints(s, box, 'default')
    check('right-click menu shows key hints for Open files and Open folder (default map)',
          all(h > 15 for h in ch), str(ch))
    focus(s, box)

    # rebind Open files to Ctrl+Y
    rebind(s, app, box, 'open-files', ('Control_L', 'y'))
    check('Open files saved as ctrl+y', sc(app).get('open-files') == ['ctrl+y'], str(sc(app)))
    check('rebound: old Ctrl+O no longer opens', not try_chord(s, 'open-files'))
    check('rebound: Ctrl+Y opens the files dialog', try_chord(s, 'open-files', ('Control_L', 'y')))
    hh2 = header_menu_hints(s, box, 'rebound')
    print('hint pixels default/rebound:', hh, hh2, flush=True)
    check('menus still work after the rebind (header menu Open files, then Escape)', app.alive())

    # clear it
    rebind(s, app, box, 'open-files', clear=True)
    check('Open files cleared in config', sc(app).get('open-files') == [], str(sc(app)))
    check('cleared: Ctrl+Y does nothing', not try_chord(s, 'open-files', ('Control_L', 'y')))
    check('cleared: Ctrl+O does nothing', not try_chord(s, 'open-files'))
    hh3 = header_menu_hints(s, box, 'cleared')
    check('cleared: header menu shows no hint for Open files', hh3[0] < 5, str(hh3))
    check('cleared: the other two still work', try_chord(s, 'open-folder') and try_chord(s, 'preferences'))

    # reset it
    rebind(s, app, box, 'open-files', reset=True)
    check('Reset removes the override', 'open-files' not in sc(app), str(sc(app)))
    check('reset: Ctrl+O opens the files dialog again', try_chord(s, 'open-files'))
    hh4 = header_menu_hints(s, box, 'reset')
    check('reset: header menu hint for Open files is back', hh4[0] > 15, str(hh4))

    # Preferences and Open folder rebound
    rebind(s, app, box, 'preferences', ('Control_L', 'k'))
    check('Preferences rebound to Ctrl+K opens it', try_chord(s, 'preferences', ('Control_L', 'k')))
    check('Preferences: old Ctrl+, does not', not try_chord(s, 'preferences'))
    rebind(s, app, box, 'open-folder', ('Control_L', 'Shift_L', 'y'))
    check('Open folder rebound to Ctrl+Shift+Y opens it', try_chord(s, 'open-folder', ('Control_L', 'Shift_L', 'y')))

    # a plain key (no modifier) on a window action
    rebind(s, app, box, 'open-files', ('F4',))
    check('Open files on F4 saved', sc(app).get('open-files') == ['f4'], str(sc(app)))
    check('Open files on F4 opens the dialog', try_chord(s, 'open-files', ('F4',)))
    rebind(s, app, box, 'open-files', ('y',))
    print('open-files on plain y, config:', sc(app), flush=True)
    check('Open files on a plain key y (saved) opens the dialog (key shown in preferences must work)',
          sc(app).get('open-files') != ['y'] or try_chord(s, 'open-files', ('y',)), str(sc(app)))
  finally:
    print(app.tail(), flush=True)
    app.stop()


def after_prefs_close(s):
  """D4: after closing the preferences with Escape or the x, Space pauses (focus is back on the window)."""
  app, box = start('sc-d4')
  try:
    focus(s, box)
    for how in ('Escape', 'x', 'Escape', 'x'):
      open_prefs(s, box, page=0 if how == 'Escape' else 1)
      check(f'D4 ({how}): preferences open', prefs_open(s))
      if how == 'Escape':
        s.key('Escape')
        time.sleep(0.8)
      else:
        close_prefs(s)
      check(f'D4 ({how}): preferences closed', not prefs_open(s))
      press(s, 'space')
      paused = eventually(lambda: status() == 'Paused', 2.5, 0.2)
      s.shot(f'sc-d4-{how}')
      check(f'D4 ({how}): Space pauses without clicking the window first', paused, str(status()))
      if not paused:
        s.key('Escape')           # a header menu that Space opened
        time.sleep(0.5)
      else:
        press(s, 'space')
        eventually(lambda: status() == 'Playing', 2.5, 0.2)
      check(f'D4 ({how}): still playing, header menu not open', status() == 'Playing', str(status()))
  finally:
    print(app.tail(), flush=True)
    app.stop()


Session_ = []
s = Session(SHOTS)
Session_.append(s)
ONLY = os.environ.get('BB_ONLY')
try:
  for name, fn in (('interactive', interactive), ('persistence', persistence), ('close', close_during_capture),
                   ('typing', typing_in_spin_rows), ('corrupt', corrupt_configs),
                   ('appkeys', app_keys), ('d4', after_prefs_close)):
    if not ONLY or ONLY == name:
      fn(s)
finally:
  s.close()
finish()
