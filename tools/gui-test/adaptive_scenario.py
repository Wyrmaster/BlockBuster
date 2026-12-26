"""T-25 scenario: adaptive layout and look. Takes screenshots of the window at phone, tablet and desktop widths, in
light and dark, with an accent color, with and without the playlist sidebar. HiDPI is NOT verified here: the headless mutter runs at scale 1 and GDK_SCALE has no
effect on Wayland. Looking at the PNGs
is the check; the script only asserts that the app starts and writes them.

Run: tools/gui-test.sh tools/gui-test/adaptive_scenario.py [screenshot dir]
"""
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import Session  # noqa: E402

SHOTS = os.environ['BB_SHOTS']
CASES = [  # name, width, height, scheme, accent
  ('phone-light', 360, 640, 'prefer-light', None),
  ('phone-dark-accent', 360, 640, 'prefer-dark', 'purple'),
  ('tablet-light', 720, 480, 'prefer-light', 'green'),
  ('desktop-dark', 1280, 720, 'prefer-dark', None),
  ('desktop-light', 1280, 720, 'prefer-light', 'orange'),
]


def crop(s, name, left, top, width, height):
  s.move_by(1, 1)  # shows the header and the controls (they hide after 3 s without pointer movement)
  time.sleep(0.3)
  image = s.image()
  image.crop((left - 4, top - 4, left + width + 4, top + height + 4)).save(os.path.join(SHOTS, 'c-' + name + '.png'))


def run_case(s, clip, case):
  name, width, height, scheme, accent = case
  home = os.path.join(SHOTS, 'adaptive-home-' + name)
  config = os.path.join(home, 'config', 'blockbuster')
  os.makedirs(config, exist_ok=True)
  with open(os.path.join(config, 'window.json'), 'w') as out:
    json.dump({'width': width, 'height': height, 'maximized': False}, out)
  env = dict(os.environ, GTK_A11Y='none', GDK_DEBUG='no-portals', XDG_CONFIG_HOME=os.path.join(home, 'config'),
             ADW_DEBUG_COLOR_SCHEME=scheme)
  if accent:
    env['ADW_DEBUG_ACCENT_COLOR'] = accent
  app = subprocess.Popen([os.environ['BB_BINARY'], clip], env=env)
  time.sleep(5)
  f = 1
  left, top = 960 - width * f // 2, 540 - height * f // 2  # mutter centers the window on the monitor
  s.move(960, 540)
  s.move_by(3, 3)
  time.sleep(0.8)
  crop(s, name, left, top, width * f, height * f)
  s.click(left + (width - 177) * f, top + 24 * f)  # the playlist toggle in the header bar
  time.sleep(0.4)
  s.move_by(2, 2)
  time.sleep(0.4)
  s.move_by(-2, -2)
  time.sleep(0.4)
  crop(s, name + '-sidebar', left, top, width * f, height * f)
  app.terminate()
  app.wait(10)
  time.sleep(4)  # single instance: the next start must not hand off to this one


s = Session(SHOTS)
clip = os.path.join(SHOTS, 'clip.mp4')
for case in CASES:
  run_case(s, clip, case)
s.close()
print('done')
