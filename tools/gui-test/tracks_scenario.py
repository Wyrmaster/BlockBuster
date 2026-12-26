"""T-15/T-16 scenario: sidecar subtitles, the track menu (audio, subtitles, Off) and the delay keys, see tools/gui-test.sh.

Run: tools/gui-test.sh tools/gui-test/tracks_scenario.py [screenshot dir]

Two clips, both a black picture so white subtitle text stands out in the middle of the window ({\\an5} puts it there,
away from the control bar and the message at the top):
  side.mp4 + side.srt   one sidecar subtitle, loaded without being asked (AC-4.2)
  multi.mkv             two audio tracks (English, German) and two subtitle tracks (English "FIRST", German "SECOND")
The menu is driven with the keyboard (Down, Enter), which also checks that the popover keeps its keys (AC-4.1, AC-4.3).
Dropping a file cannot be injected here; the filtering of a drop is unit tested (player::subtitle_files).
"""
import os
import subprocess
import tempfile
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import Session  # noqa: E402

SHOTS = os.environ['BB_SHOTS']
results = []
START = time.time()
G = {}


def check(name, ok, detail=''):
  results.append(ok)
  print(f'[{time.time() - START:6.1f}s] ' + ('PASS ' if ok else 'FAIL ') + name + (f'  ({detail})' if detail else ''), flush=True)


def srt(path, text):
  with open(path, 'w') as out:
    out.write(f'1\n00:00:00,000 --> 00:19:59,000\n{{\\an5}}{text}\n\n')


def make_clips(folder):
  os.makedirs(folder, exist_ok=True)
  video = ['-f', 'lavfi', '-i', 'color=c=black:s=320x180:r=10:d=1200']
  side = os.path.join(folder, 'side.mp4')
  srt(os.path.join(folder, 'side.srt'), 'SIDECAR LINE')
  srt(os.path.join(folder, 'first.srt'), 'FIRST')
  srt(os.path.join(folder, 'second.srt'), 'SECOND')
  base = ['ffmpeg', '-v', 'error', '-y']
  subprocess.run(base + video + ['-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', side], check=True)
  multi = os.path.join(folder, 'multi.mkv')
  subprocess.run(
    base + video + ['-f', 'lavfi', '-i', 'sine=f=440:d=1200', '-f', 'lavfi', '-i', 'sine=f=880:d=1200',
                    '-i', os.path.join(folder, 'first.srt'), '-i', os.path.join(folder, 'second.srt'),
                    '-map', '0', '-map', '1', '-map', '2', '-map', '3', '-map', '4',
                    '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-c:s', 'srt',
                    '-metadata:s:a:0', 'language=eng', '-metadata:s:a:1', 'language=deu',
                    '-metadata:s:s:0', 'language=eng', '-metadata:s:s:1', 'language=deu', multi], check=True)
  return side, multi


def desktop(pixel):
  return pixel[2] > pixel[0] + 25


def measure(s):
  img = s.image()
  row = [x for x in range(1920) if not desktop(img.getpixel((x, 540)))]
  col = [y for y in range(1080) if not desktop(img.getpixel((960, y)))]
  G['left'], G['right'], G['top'], G['bottom'] = row[0], row[-1], col[0], col[-1]
  G['bar_y'] = G['bottom'] - 34
  # right end of the bar: 12 margin + 12 padding, volume slider 90, 8 gaps, icon 16, then the track button
  G['tracks_x'] = G['right'] - 24 - 90 - 8 - 16 - 8 - 17


def wake(s):
  s.move(900, 500)
  s.move(930, 520)
  time.sleep(0.3)


def text_mask(img, box=(700, 500, 1220, 590)):
  """The set of bright pixels in the middle of the picture: the subtitle text."""
  x0, y0, x1, y1 = box
  px = img.load()
  return frozenset((x, y) for x in range(x0, x1, 2) for y in range(y0, y1, 2) if min(px[x, y][:3]) > 200)


def message_pixels(img):
  """Bright pixels of the on-screen message strip at the top centre of the video."""
  px = img.load()
  return sum(1 for x in range(760, 1160, 2) for y in range(G['top'] + 40, G['top'] + 120, 2) if min(px[x, y][:3]) > 200)


def eventually(condition, timeout=5.0):
  end = time.time() + timeout
  while True:
    result = condition()
    if result or time.time() >= end:
      return result
    time.sleep(0.3)


def subtitle(s):
  """Mask of the subtitle text, moving the pointer first so a hidden bar does not matter (it is not over the box)."""
  return text_mask(s.image())


def open_menu(s):
  wake(s)
  s.click(G['tracks_x'], G['bar_y'])
  time.sleep(0.6)


def choose(s, downs, settle=0.8):
  """Opens the menu and goes `downs` entries down (section titles are not entries; Home first, as the popover remembers its last entry), then Enter."""
  open_menu(s)
  s.key('Home')
  for _ in range(downs - 1):
    s.key('Down')
  s.key('Return')
  time.sleep(settle)


def focus_window(s):
  s.click(760, 237)
  time.sleep(0.5)
  s.key('Shift_L')
  time.sleep(0.5)


def wait_for_window(s):
  for _ in range(40):
    img = s.image()
    if img.getpixel((700, 540))[2] < 20 and img.getpixel((100, 100))[2] > 40:
      return True
    time.sleep(0.5)
  return False


def test_sidecar(s):
  check('window appears', wait_for_window(s))
  focus_window(s)
  measure(s)
  wake(s)
  shown = eventually(lambda: len(subtitle(s)) > 20)
  check('sidecar subtitle shows without being asked (AC-4.2)', shown, f'{len(subtitle(s))} text pixels')
  s.shot('t1-sidecar')
  open_menu(s)
  s.shot('t2-sidecar-menu')
  s.key('Escape')
  time.sleep(0.5)


def test_menu(s):
  check('window appears (multi)', wait_for_window(s))
  focus_window(s)
  measure(s)
  wake(s)
  open_menu(s)
  s.shot('t3-menu-open')
  time.sleep(4.0)
  menu_still = text_mask(s.image(), (G['tracks_x'] - 150, G['bar_y'] - 260, G['tracks_x'] + 150, G['bar_y'] - 40))
  check('the control bar and the menu stay while the popover is open (no auto-hide)', len(menu_still) > 40,
        f'{len(menu_still)} bright pixels in the popover area')
  s.key('Escape')
  time.sleep(0.5)
  # entries: audio English, audio German, Off, subtitle English, subtitle German, Add
  choose(s, 4)
  first = subtitle(s)
  check('subtitle track 1 shows (AC-4.1)', len(first) > 20, f'{len(first)} px')
  s.shot('t4-sub-first')
  choose(s, 5)
  eventually(lambda: len(subtitle(s)) > 20 and subtitle(s) != first)
  second = subtitle(s)
  check('subtitle track 2 shows and differs from track 1', len(second) > 20 and second != first)
  s.shot('t5-sub-second')
  choose(s, 3)
  time.sleep(0.5)
  off = subtitle(s)
  check('Off hides the subtitle', len(off) < 5, f'{len(off)} px')
  choose(s, 4)
  check('track 1 shows again', eventually(lambda: subtitle(s) == first))
  entry = [2]

  def other_audio():
    entry[0] = 3 - entry[0]  # German, English, German...: every try changes the track
    choose(s, entry[0], settle=0.0)

  shown(s, 'the message names the audio track (AC-4.3)', other_audio, 't6-audio-switch')
  open_menu(s)
  s.shot('t6b-menu-after-audio')
  s.key('Escape')
  shown(s, 'subtitle delay key shows a message (AC-4.4)', lambda: s.key('h'), 't7-sub-delay')
  shown(s, 'audio delay key shows a message', lambda: s.key('k'), 't8-audio-delay')


def shown(s, name, action, shot):
  """Runs the action and looks for the on-screen message (it fades after 1.5 s, a screenshot takes a while): up to 4 tries."""
  img = None
  for _ in range(4):
    action()
    img = s.image()
    if message_pixels(img) > 20:
      break
    time.sleep(2.0)
  img.save(os.path.join(SHOTS, shot + '.png'))
  check(name, message_pixels(img) > 20, f'{message_pixels(img)} px')


def run_app(clip, test, s):
  # Private XDG dirs (the real resume file stays untouched) and a stored window size: a new window otherwise opens at
  # the 320 x 180 video's own size, which the pixel coordinates of this scenario do not fit.
  home = tempfile.mkdtemp(prefix='bb-trk-')
  os.makedirs(os.path.join(home, 'blockbuster'))
  with open(os.path.join(home, 'blockbuster', 'window.json'), 'w') as out:
    out.write('{"width":1100,"height":650,"maximized":false}')
  env = dict(os.environ, GTK_A11Y='none', G_MESSAGES_DEBUG='blockbuster', GDK_DEBUG='no-portals', XDG_CONFIG_HOME=home,
             XDG_DATA_HOME=home)
  app = subprocess.Popen([os.environ['BB_BINARY'], clip], env=env)
  try:
    test(s)
  finally:
    app.terminate()
    app.wait()
    time.sleep(1.0)


def main():
  s = Session(SHOTS)
  side, multi = make_clips(os.path.join(SHOTS, 'tracks-clips'))
  try:
    run_app(side, test_sidecar, s)
    run_app(multi, test_menu, s)
  finally:
    s.close()
  failed = results.count(False)
  print(f'{len(results) - failed} passed, {failed} failed; screenshots in {SHOTS}', flush=True)
  sys.exit(1 if failed else 0)


main()
