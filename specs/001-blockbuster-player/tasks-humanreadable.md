# BlockBuster media player: tasks (plain language)

[spec](spec.md) · [spec (readable)](spec-humanreadable.md) · [plan](plan.md) · [plan (readable)](plan-humanreadable.md) · [tasks](tasks.md) · [tasks (readable)](tasks-humanreadable.md)

Status: Draft

Progress: 4 / 36


## Step 1: Setup (3 / 3)

- [x] **T-1** Install the build tools on Fedora (you run the sudo commands) ([details](tasks.md#t-1))
- [x] **T-2** Create the project skeleton with quality checks and version from the git tag ([details](tasks.md#t-2))
- [x] **T-3** Run the quality checks automatically on GitHub ([details](tasks.md#t-3))

## Step 2: Playback engine and instant seeking (5 / 5)

- [x] **T-4** Play a video file in the window ([details](tasks.md#t-4))
- [x] **T-5** Generate test videos and a test harness ([details](tasks.md#t-5))
- [x] **T-6** Make seeking never queue up and always land on the exact frame ([details](tasks.md#t-6))
- [x] **T-7** Measure seek speed and tune until it is under 150 ms ([details](tasks.md#t-7))
- [x] **T-8** Use the graphics card for decoding, with a safe fallback ([details](tasks.md#t-8))

## Step 3: Controls (4 / 4)

- [x] **T-9** PotPlayer-style keyboard control ([details](tasks.md#t-9))
- [x] **T-10** Short messages like "+30 s" on the picture ([details](tasks.md#t-10))
- [x] **T-11** Bottom control bar with seek bar that hides itself ([details](tasks.md#t-11))
- [x] **T-12** Mouse controls and fullscreen ([details](tasks.md#t-12))

## Step 4: Seek-bar preview (2 / 2)

- [x] **T-13** Create preview pictures in the background ([details](tasks.md#t-13))
- [x] **T-14** Show the preview when hovering the seek bar ([details](tasks.md#t-14))

## Step 5: Tracks and subtitles (0 / 2)

- [x] **T-15** Switch audio and subtitle tracks, load subtitle files ([details](tasks.md#t-15))
- [x] **T-16** Fix out-of-sync subtitles and set their size ([details](tasks.md#t-16))

## Step 6: Playlist and resume (0 / 5)

- [x] **T-17** Playlist logic: queue, next, repeat and shuffle ([details](tasks.md#t-17))
- [x] **T-18** Playlist panel in the window ([details](tasks.md#t-18))
- [x] **T-19** Remember where each video stopped ([details](tasks.md#t-19))
- [x] **T-20** Remember chosen tracks for each video ([details](tasks.md#t-20))
- [x] **T-21** Turn resume off or clear it ([details](tasks.md#t-21))

## Step 7: Window, preferences, look (0 / 5)

- [x] **T-22** Preferences window and settings file ([details](tasks.md#t-22))
- [x] **T-23** Aspect ratio, rotate and flip ([details](tasks.md#t-23))
- [x] **T-24** Window remembers its size and fits the video ([details](tasks.md#t-24))
- [x] **T-25** Looks right when narrow, on HiDPI and in light and dark ([details](tasks.md#t-25))
- [x] **T-26** Right-click menu with common actions ([details](tasks.md#t-26))

## Step 8: Desktop integration (0 / 5)

- [x] **T-27** App icon and entry; shows up in "Open With" ([details](tasks.md#t-27))
- [x] **T-28** Open files from everywhere, one running window ([details](tasks.md#t-28))
- [x] **T-29** Screen stays awake during playback ([details](tasks.md#t-29))
- [x] **T-30** GNOME media controls and keyboard media keys ([details](tasks.md#t-30))
- [x] **T-31** Always on top and screenshot key ([details](tasks.md#t-31))

## Step 9: Release (0 / 5)

- [x] **T-32** Enforce the code complexity limits ([details](tasks.md#t-32))
- [x] **T-33** Build the Flatpak and install it ([details](tasks.md#t-33))
- [ ] **T-34** A version tag builds the release automatically ([details](tasks.md#t-34))
- [ ] **T-35** Write the README ([details](tasks.md#t-35))
- [ ] **T-36** Final test on your machine against all criteria ([details](tasks.md#t-36))
