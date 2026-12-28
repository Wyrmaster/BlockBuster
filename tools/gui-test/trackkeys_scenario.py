"""FR-4 AC-4.7..4.9 scenario: V (subtitles on/off), Shift+S (cycle subtitles), Shift+A (cycle audio) on a clip with
2 audio + 2 subtitle tracks (multi.mkv: FIRST/SECOND text in the middle) and on one without (plain.mp4); the resume
file keeps the choice incl. off; rebound keys; keys with no file loaded. The on-screen messages are saved as crops
(trk-*.png) to be read by eye; the checks use the subtitle text pixels, message presence and the resume entry.

Run: RELEASE=1 tools/gui-test.sh tools/gui-test/trackkeys_scenario.py [screenshot dir]
"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import *  # noqa: E402,F401,F403

MULTI, PLAIN = MEDIA + '/multi.mkv', MEDIA + '/plain.mp4'
G = {}


def mask(s):
  px = s.image().load()
  return frozenset((x, y) for x in range(800, 1120, 2) for y in range(480, 620, 2) if min(px[x, y][:3]) > 200)


def msg_pixels(s, tag=None):
  img = s.image()
  if tag:
    img.crop((G['box'][0] + 150, G['box'][1] + 60, G['box'][2] - 150, G['box'][1] + 130)).save(os.path.join(SHOTS, f'trk-{tag}.png'))
  px = img.load()
  return sum(1 for x in range(G['box'][0] + 300, G['box'][2] - 300, 2) for y in range(G['box'][1] + 70, G['box'][1] + 125, 2) if min(px[x, y][:3]) > 200)


def key_msg(s, tag, *names):
  press(s, *names)
  time.sleep(0.35)
  return msg_pixels(s, tag), mask(s)


def kind(m, first, second):
  if not m:
    return 'off'
  if m == first:
    return 'FIRST'
  if m == second:
    return 'SECOND'
  return 'other'


def start(tag, path, config=None):
  app = App(tag, 1000, 640, config=config).start(path)
  eventually(lambda: status() == 'Playing', 15)
  G['box'] = window_box(G['s'])
  time.sleep(1.2)
  focus(G['s'], G['box'])
  return app


def seek_and_stop(s, app, secs=40):
  """Plays on to >= 30 s so the resume entry is kept, then Stop (pauses at 0, keeps the track choice)."""
  press(s, 'Shift_L', 'Right')
  press(s, 'Right')
  press(s, 'Right')
  time.sleep(1.5)
  press(s, 'Shift_L', 'space')
  time.sleep(1.2)


def multi(s):
  app = start('trk-multi', MULTI)
  try:
    s.move(960, 700)
    time.sleep(0.5)
    base = mask(s)
    print('initial subtitle pixels:', len(base), flush=True)
    # learn the two renderings: cycle until we have seen both, and "off"
    seen = {}
    seen['initial'] = base
    m_v_off, mk = key_msg(s, 'v-off', 'v')
    check('V turns subtitles off (no text) and shows a message', not mk and m_v_off > 30, f'text={len(mk)} msg={m_v_off}')
    m_v_on, mk2 = key_msg(s, 'v-on', 'v')
    check('V again turns them on, same track as before', mk2 == base and len(base) > 0, f'{len(mk2)} vs {len(base)}')
    check('V shows a message when turning on', m_v_on > 30, str(m_v_on))
    first = base
    time.sleep(1.8)  # message gone
    # Shift+S sequence: from the current track through the rest, then off, then the first again
    kinds = []
    masks = []
    for i in range(4):
      mm, mk = key_msg(s, f'shiftS-{i}', 'Shift_L', 's')
      masks.append(mk)
      check(f'Shift+S #{i + 1} shows a message', mm > 30, str(mm))
      time.sleep(1.8)
    second = next((m for m in masks if m and m != first), frozenset())
    kinds = [kind(m, first, second) for m in masks]
    print('Shift+S sequence:', kinds, flush=True)
    check('Shift+S cycles tracks, then off, then the first again', kinds == ['SECOND', 'off', 'FIRST', 'SECOND'], str(kinds))
    check('the two subtitle tracks render differently', bool(second) and second != first)
    # state now: the 4th Shift+S result; V off, V on keeps that track
    cur = kinds[3]
    _, mk = key_msg(s, 'v2-off', 'v')
    time.sleep(1.8)
    _, mk = key_msg(s, 'v2-on', 'v')
    check(f'V keeps the chosen track ({cur}) across off/on', kind(mk, first, second) == cur, kind(mk, first, second))
    while kind(mask(s), first, second) != 'SECOND':
      key_msg(s, 'to-second0', 'Shift_L', 's')
      time.sleep(1.6)
    _, mk = key_msg(s, 'v3-off', 'v')
    time.sleep(1.8)
    _, mk = key_msg(s, 'v3-on', 'v')
    check('V keeps the chosen track (SECOND) across off/on', kind(mk, first, second) == 'SECOND', kind(mk, first, second))
    time.sleep(1.8)
    # Shift+S until off, then V
    for _ in range(3):
      _, mk = key_msg(s, 'cycle-to-off', 'Shift_L', 's')
      time.sleep(1.6)
      if not mk:
        break
    check('cycled to off', not mk)
    _, mk = key_msg(s, 'v-after-cycle-off', 'v')
    print('V after Shift+S cycled to off ->', kind(mk, first, second), flush=True)
    check('V after the cycle reached "off" turns a track on', bool(mk), kind(mk, first, second))
    time.sleep(1.8)
    # audio cycling: two tracks, wraps
    msgs = []
    for i in range(3):
      mm, _ = key_msg(s, f'shiftA-{i}', 'Shift_L', 'a')
      msgs.append(mm)
      time.sleep(1.8)
    check('Shift+A shows a message each press (wraps after 2 tracks)', all(m > 30 for m in msgs), str(msgs))
    # make a definite choice and stop: SECOND subtitle + whatever audio; then resume
    while kind(mask(s), first, second) != 'SECOND':
      key_msg(s, 'to-second', 'Shift_L', 's')
      time.sleep(1.6)
    aud0 = None
    seek_and_stop(s, app)
    entry = app.resume().get('multi.mkv')
    print('resume entry after SECOND + audio cycles:', entry, flush=True)
    check('resume entry written with the chosen tracks', entry is not None and entry.get('sid') == 2, str(entry))
    aid_after = entry.get('aid') if entry else None
    # reopen: the choice is restored
    app.handover(MULTI)
    time.sleep(3)
    check('reopen: SECOND subtitle restored', kind(mask(s), first, second) == 'SECOND', kind(mask(s), first, second))
    # off survives too
    key_msg(s, 'resume-off', 'v')
    time.sleep(1.5)
    seek_and_stop(s, app)
    entry = app.resume().get('multi.mkv')
    print('resume entry after off:', entry, flush=True)
    app.handover(MULTI)
    time.sleep(3)
    check('reopen after Stop with subtitles off: they stay off', not mask(s), str(len(mask(s))))
    check('the entry records "off" (sid null or 0)', entry is not None and entry.get('sid') in (None, 0, False), str(entry))
    # key spam: no crash
    for _ in range(30):
      press(s, 'Shift_L', 's')
      press(s, 'Shift_L', 'a')
      press(s, 'v')
    time.sleep(1)
    check('key spam of V/Shift+S/Shift+A: app alive and playing', app.alive() and status() in ('Playing', 'Paused'), str(status()))
  finally:
    print(app.tail(500), flush=True)
    app.stop()


def plain(s):
  app = start('trk-plain', PLAIN)
  try:
    mm, mk = key_msg(s, 'plain-v', 'v')
    check('plain clip: V shows a message and no text', mm > 30 and not mk, f'{mm} {len(mk)}')
    time.sleep(1.8)
    mm, _ = key_msg(s, 'plain-S', 'Shift_L', 's')
    check('plain clip: Shift+S shows a message', mm > 30, str(mm))
    time.sleep(1.8)
    mm, _ = key_msg(s, 'plain-A', 'Shift_L', 'a')
    check('plain clip: Shift+A shows a message (one track)', mm > 30, str(mm))
    check('plain clip: still playing', status() == 'Playing')
  finally:
    app.stop()


def rebound(s):
  cfg = {'shortcuts': {'toggle-subtitles': ['y'], 'cycle-subtitle': ['ctrl+s'], 'cycle-audio': ['u']}}
  app = start('trk-rebound', MULTI, config=cfg)
  try:
    base = mask(s)
    check('rebound: subtitles visible at start', len(base) > 0)
    _, mk = key_msg(s, 'old-v', 'v')
    check('rebound: old V does nothing', mk == base)
    time.sleep(1.8)
    _, mk = key_msg(s, 'old-shiftS', 'Shift_L', 's')
    check('rebound: old Shift+S does nothing', mk == base)
    time.sleep(1.8)
    mm, mk = key_msg(s, 'new-y', 'y')
    check('rebound: Y toggles subtitles off', not mk and mm > 30, f'{len(mk)} {mm}')
    time.sleep(1.8)
    key_msg(s, 'new-y2', 'y')
    time.sleep(1.8)
    mm, mk = key_msg(s, 'new-ctrlS', 'Control_L', 's')
    check('rebound: Ctrl+S cycles subtitles', mk != base and mm > 30, f'{len(mk)} {mm}')
    time.sleep(1.8)
    mm, _ = key_msg(s, 'new-u', 'u')
    check('rebound: U cycles audio (message)', mm > 30, str(mm))
    time.sleep(1.8)
    mm, _ = key_msg(s, 'old-A', 'Shift_L', 'a')
    check('rebound: old Shift+A does nothing (no message)', mm < 30, str(mm))
  finally:
    app.stop()


def no_file(s):
  app = App('trk-nofile', 1000, 640).start()
  try:
    time.sleep(4)
    G['box'] = window_box(s)
    focus(s, G['box'])
    for chord in (('v',), ('Shift_L', 's'), ('Shift_L', 'a'), ('Shift_L', 'space'), ('space',), ('n',), ('p',)):
      press(s, *chord)
    time.sleep(1)
    s.shot('trk-nofile')
    check('no file loaded: V, Shift+S, Shift+A, Stop, Space, N, P do not crash', app.alive(), app.tail(300))
    app.handover(PLAIN)
    check('no file loaded: opening a file afterwards works', eventually(lambda: status() == 'Playing', 10), str(status()))
  finally:
    app.stop()


s = Session(SHOTS)
G['s'] = s
try:
  multi(s)
  plain(s)
  rebound(s)
  no_file(s)
finally:
  s.close()
finish()
