"""FR-22 / T-69: makes the README screenshots in docs/screenshots/ (player, playlist, preferences, shortcuts, phone).

Regenerate (headless, nothing opens on your desktop; needs a release build, mutter, ffmpeg, Pillow):

  RELEASE=1 tools/gui-test.sh tools/gui-test/screenshots_scenario.py target/screenshots

The PNGs go to docs/screenshots/ (override with BB_DOCS_SHOTS). Dark style, generated test media only (colour bars
with the title and a timecode drawn by ffmpeg, no copyrighted video). Images are cropped to the app window and
optimized with oxipng or pngquant when installed, else quantized to a small palette with Pillow.
"""
import hashlib
import os
import shutil
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bbt import App, Session, check, eventually, finish, press, stable_box, status  # noqa: E402

SHOTS = os.environ['BB_SHOTS']
OUT = os.environ.get('BB_DOCS_SHOTS') or os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'docs',
                                                      'screenshots')
OUT = os.path.abspath(OUT)
MEDIA_ROOT = os.path.expanduser('~/.cache/blockbuster-screenshot-media')
FONT = next((f for f in ('/usr/share/fonts/liberation-sans-fonts/LiberationSans-Bold.ttf',
                         '/usr/share/fonts/liberation/LiberationSans-Bold.ttf',
                         '/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf') if os.path.exists(f)), None)
SERIES = 'Harbor'
EPISODES = ['The Arrival', 'Salt and Rope', 'Low Tide', 'The Lighthouse Keeper', 'Fog', 'A Letter from Mara',
            'Storm Warning', 'The Long Way Round', 'Anchor', 'Harvest Moon', 'What the Sea Keeps', 'Last Light']
DESKTOP = (1280, 720)
PHONE = (360, 640)
SHORTCUTS_SCROLL = 30  # wheel steps on the shortcuts page


def clip_filter(number, title):
  """The ffmpeg video filter of one clip: colour bars with the series title, the episode title and a timecode."""
  text = f'Night {SERIES}  -  S01E{number:02d}'
  font = f'fontfile={FONT}:' if FONT else ''
  return (f'smptehdbars=size=1280x720:rate=10:duration=120,'
          f"drawtext={font}text='{text}':fontcolor=white:fontsize=56:box=1:boxcolor=black@0.6:boxborderw=18:"
          f'x=(w-text_w)/2:y=(h-text_h)/2-40,'
          f"drawtext={font}text='{title}':fontcolor=white:fontsize=36:box=1:boxcolor=black@0.6:boxborderw=12:"
          f'x=(w-text_w)/2:y=(h/2)+30,'
          f"drawtext={font}text='%{{pts\\:hms}}':fontcolor=white:fontsize=28:box=1:boxcolor=black@0.6:boxborderw=8:"
          f'x=(w-text_w)/2:y=120')


def make_media():
  """Twelve short colour-bar clips named like episodes of a series, all in one folder. The folder name carries a hash of
  everything that shapes the clips (episodes, font, texts), so a change makes them again and old folders are removed."""
  filters = [clip_filter(number, title) for number, title in enumerate(EPISODES, 1)]
  stamp = hashlib.sha1('\n'.join([SERIES, *filters]).encode()).hexdigest()[:10]
  folder = os.path.join(MEDIA_ROOT, stamp)
  os.makedirs(folder, exist_ok=True)
  for old in os.listdir(MEDIA_ROOT):
    if old != stamp:
      shutil.rmtree(os.path.join(MEDIA_ROOT, old), ignore_errors=True)
  files = []
  for number, video in enumerate(filters, 1):
    path = os.path.join(folder, f'{SERIES} S01E{number:02d}.mkv')
    files.append(path)
    if os.path.exists(path):
      continue
    part = path + '.part.mkv'
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'lavfi', '-i', video, '-f', 'lavfi', '-i',
                    'sine=f=330:d=120', '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '32', '-g', '10',
                    '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-b:a', '48k', '-shortest', part], check=True)
    os.rename(part, path)
  return files


def optimize(path):
  """Keeps the PNG small: oxipng or pngquant when installed, else a Pillow palette (256 colors)."""
  if shutil.which('oxipng'):
    subprocess.run(['oxipng', '-q', '-o', '4', '--strip', 'safe', path], check=True)
  elif shutil.which('pngquant'):
    subprocess.run(['pngquant', '--force', '--skip-if-larger', '--quality', '70-95', '--output', path, path])
  else:
    from PIL import Image
    image = Image.open(path).convert('RGB')
    image.quantize(256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.FLOYDSTEINBERG).save(path, optimize=True)


def save(s, name, box, width):
  """Crops the window out of the monitor, scales it to `width` px and writes docs/screenshots/<name>.png."""
  from PIL import Image
  s.move(20, 20)  # park the pointer outside the window (the monitor is 1920x1080, the windows are centered)
  time.sleep(0.3)
  image = s.image().crop((box[0], box[1], box[2] + 1, box[3] + 1))
  if image.width != width:
    image = image.resize((width, round(image.height * width / image.width)), Image.LANCZOS)
  os.makedirs(OUT, exist_ok=True)
  path = os.path.join(OUT, name + '.png')
  image.save(path)
  optimize(path)
  check(f'wrote {name}.png', os.path.getsize(path) > 2000, f'{image.width}x{image.height}, {os.path.getsize(path)} bytes')


def start(tag, size, files):
  app = App(tag, *size, extra_env={'ADW_DEBUG_COLOR_SCHEME': 'prefer-dark'})
  app.start(*files)
  eventually(lambda: app.played(), 20)
  time.sleep(2.5)
  return app


def show_controls(s, box):
  """Small pointer moves inside the window show the header and the controls (they hide after 3 s)."""
  cx, cy = (box[0] + box[2]) // 2, (box[1] + box[3]) // 2
  s.move(cx, cy)
  s.move(box[0] + 40, box[1] + 120)  # off the picture's text
  time.sleep(0.4)


def seek_to(s, box):
  """Seeks into the middle of the clip (a click on the seek bar) so the time and the bar look natural."""
  s.click(box[0] + (box[2] - box[0]) * 0.42, box[3] - 35)
  time.sleep(0.8)


def playlist_toggle(s):
  s.key('F6')  # the key of "Show or hide playlist" (FR-19)
  time.sleep(0.8)


def desktop_shots(s, files):
  app = start('shots-desktop', DESKTOP, files)
  try:
    box = stable_box(s)
    check('window is the expected size', abs((box[2] - box[0] + 1) - DESKTOP[0]) <= 2, str(box))
    s.click(box[0] + 100, box[1] + 22)  # focus
    time.sleep(0.3)
    s.key('Shift_L')  # the very first key after a start is lost
    show_controls(s, box)
    seek_to(s, box)
    s.key('space')  # pause: a still frame keeps the picture and the time stable
    check('paused for the screenshots', eventually(lambda: status() == 'Paused', 4), str(status()))
    show_controls(s, box)
    save(s, 'player', box, DESKTOP[0])

    playlist_toggle(s)
    show_controls(s, box)
    save(s, 'playlist', box, DESKTOP[0])
    playlist_toggle(s)

    show_controls(s, box)
    press(s, 'Control_L', 'comma')  # preferences
    time.sleep(1.5)
    full = stable_box(s)
    save(s, 'preferences', full, DESKTOP[0])
    shortcuts_page(s, box)
    save(s, 'shortcuts', full, DESKTOP[0])
  finally:
    app.stop()


def shortcuts_page(s, box):
  """Switches the preferences dialog to its second page: the "Keyboard shortcuts" tab of the dialog's header.
  (bbt.open_prefs has these offsets for a 1000x640 window only, so the tab of the 1280x720 window is clicked here.)"""
  s.click(box[0] + 729, box[1] + 42)
  time.sleep(1.0)
  s.move(box[0] + 640, box[1] + 360)
  s.wheel(SHORTCUTS_SCROLL)  # down to the group with the playlist keys, so the F6 row is in the picture
  time.sleep(0.8)


def phone_shot(s, files):
  app = start('shots-phone', PHONE, files)
  try:
    box = stable_box(s)
    s.click(box[0] + 60, box[1] + 22)
    time.sleep(0.3)
    s.key('Shift_L')
    show_controls(s, box)
    s.click(box[0] + (box[2] - box[0]) * 0.42, box[3] - 35)
    time.sleep(0.8)
    s.key('space')
    show_controls(s, box)
    save(s, 'phone', box, PHONE[0])
  finally:
    app.stop()


session = Session(SHOTS)
try:
  media = make_media()
  desktop_shots(session, media)
  phone_shot(session, media)
finally:
  session.close()
finish()
