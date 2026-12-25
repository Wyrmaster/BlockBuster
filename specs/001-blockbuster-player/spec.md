# BlockBuster media player

[spec](spec.md) · [spec (readable)](spec-humanreadable.md) · plan (not written yet) · tasks (not written yet)

Status: Draft

## Problem
The user watches local video on Fedora with GNOME. The players available there (for example Cine) are not as good as
PotPlayer on Windows. The most important gap is seeking: after a jump of 5, 30 or 60 seconds the video takes about a
second to show again. BlockBuster is a native GNOME media player that behaves like PotPlayer, with seeking that feels
instant, and that looks like the other libadwaita apps on the machine (for example Stencil).

## Decisions from clarification
- Stack: Rust, GTK4, libadwaita, libmpv. App name `BlockBuster`, app ID `io.github.wyrmaster.BlockBuster`.
- Look and feel follows libadwaita (as Stencil does): header bar, system light/dark style, rounded corners.
- Seeking has to be instant and land on the exact time, not on the nearest keyframe.
- Main target: local files on SSD/HDD, mostly HD. 4K must work. Network shares and streams are not a goal of v1.
- Distribution: Flatpak. Development on the Fedora host with `dnf`.

## Feature requests

### FR-1 Instant seeking
The user jumps in the video (keyboard, seek bar click or drag, mouse wheel on the seek bar) and the picture at the new
position appears at once. Seeking 5, 30 or 60 seconds, forward or back, feels the same. Dragging the seek bar keeps
showing frames while the mouse moves.

- [ ] <a id="ac-1-1"></a>**AC-1.1** On a local HD (1080p) file, the frame at the target time is on screen within 150 ms of the seek command, for jumps of 5, 30 and 60 s, forward and back
- [ ] <a id="ac-1-2"></a>**AC-1.2** On a local 4K HEVC file with hardware decoding, the same holds within 300 ms
- [ ] <a id="ac-1-3"></a>**AC-1.3** The frame shown is the one at the requested time (within one frame), not the nearest earlier keyframe
- [ ] <a id="ac-1-4"></a>**AC-1.4** Pressing a seek key repeatedly (key repeat, 10 jumps per second) never queues up: the picture follows the latest position and the UI does not freeze
- [ ] <a id="ac-1-5"></a>**AC-1.5** Dragging the seek bar updates the picture while dragging, without waiting for the mouse button to be released
- [ ] <a id="ac-1-6"></a>**AC-1.6** Seeking works the same in files with sparse keyframes (for example one keyframe every 10 s), within the limits of AC-1.1
- [ ] <a id="ac-1-7"></a>**AC-1.7** Audio resumes at the new position without a gap longer than 200 ms and without a burst of old audio

### FR-2 Keyboard control
PotPlayer-style keys. Seek steps and keys can be changed in the preferences.

Default keys:

| Key | Action |
| --- | --- |
| Left / Right | Seek 5 s back / forward |
| Shift+Left / Shift+Right | Seek 30 s back / forward |
| Ctrl+Left / Ctrl+Right | Seek 60 s back / forward |
| Space | Play / pause |
| Up / Down | Volume +/- 5 % |
| M | Mute |
| C / X / Z | Speed faster / slower / reset to 1.0x |
| . / , | Step one frame forward / back (pauses) |
| F or Enter | Fullscreen on/off |
| Esc | Leave fullscreen |

- [ ] <a id="ac-2-1"></a>**AC-2.1** Every key in the table performs its action
- [ ] <a id="ac-2-2"></a>**AC-2.2** The three seek steps can be set to any value from 1 s to 10 min in the preferences and the change applies at once
- [ ] <a id="ac-2-3"></a>**AC-2.3** Speed ranges from 0.25x to 4x in steps of 0.25x and keeps pitch (no chipmunk audio)
- [ ] <a id="ac-2-4"></a>**AC-2.4** Frame stepping works forward and back
- [ ] <a id="ac-2-5"></a>**AC-2.5** A short on-screen message shows the result of a key (for example "+30 s", "1.25x", "Volume 70 %")

### FR-3 Seek bar with thumbnail preview
The bottom control bar shows elapsed and total time and a seek bar. Hovering over the seek bar shows a small preview of
the frame at that time with its timestamp.

- [ ] <a id="ac-3-1"></a>**AC-3.1** Hovering shows a preview frame and time within 100 ms of the mouse stopping, for local HD files
- [ ] <a id="ac-3-2"></a>**AC-3.2** Clicking the seek bar jumps to the clicked time (see FR-1)
- [ ] <a id="ac-3-3"></a>**AC-3.3** Previews are created in the background and never slow down playback or seeking
- [ ] <a id="ac-3-4"></a>**AC-3.4** The control bar hides after 3 s without mouse movement while playing, and shows again on movement or key press

### FR-4 Subtitles and audio/subtitle tracks
- [ ] <a id="ac-4-1"></a>**AC-4.1** Embedded subtitle tracks are listed and can be switched or turned off
- [ ] <a id="ac-4-2"></a>**AC-4.2** External subtitle files with the same name next to the video (srt, ass, ssa, vtt, sub) are loaded automatically; others can be added by menu or drag and drop
- [ ] <a id="ac-4-3"></a>**AC-4.3** Embedded audio tracks are listed and can be switched
- [ ] <a id="ac-4-4"></a>**AC-4.4** Subtitle delay and audio delay can be changed in steps of 100 ms by key and reset
- [ ] <a id="ac-4-5"></a>**AC-4.5** Subtitle size can be changed in the preferences
- [ ] <a id="ac-4-6"></a>**AC-4.6** The chosen audio and subtitle track of a file is remembered with its resume position (FR-5)

### FR-5 Playlist and resume position
- [ ] <a id="ac-5-1"></a>**AC-5.1** Opening several files, or a folder, creates a playlist; next and previous work by key and button; the next file starts when one ends
- [ ] <a id="ac-5-2"></a>**AC-5.2** The playlist panel can be shown and hidden, entries can be reordered and removed
- [ ] <a id="ac-5-3"></a>**AC-5.3** When a file is opened that was left earlier, playback continues at the saved position (minus 3 s); it starts from the beginning if less than 30 s had been played or fewer than 30 s are left
- [ ] <a id="ac-5-4"></a>**AC-5.4** The position is saved on pause, on seek, on closing and at least every 10 s, and survives a crash or kill of the app
- [ ] <a id="ac-5-5"></a>**AC-5.5** The preferences can turn resume off and clear the saved positions
- [ ] <a id="ac-5-6"></a>**AC-5.6** Repeat modes: off, repeat one, repeat all, shuffle

### FR-6 Hardware decoding
- [ ] <a id="ac-6-1"></a>**AC-6.1** Hardware decoding (VA-API and NVDEC) is used automatically when the machine supports it and falls back to software decoding when not
- [ ] <a id="ac-6-2"></a>**AC-6.2** 4K HEVC and AV1 files play smoothly (no dropped frames in a 5-minute test) on hardware that can decode them
- [ ] <a id="ac-6-3"></a>**AC-6.3** The preferences have a setting for decoding: automatic, hardware, software
- [ ] <a id="ac-6-4"></a>**AC-6.4** If hardware decoding fails mid-file, playback switches to software and continues without closing the player

### FR-7 Mouse control and fullscreen
- [ ] <a id="ac-7-1"></a>**AC-7.1** Single click on the picture toggles pause (after the double-click time has passed)
- [ ] <a id="ac-7-2"></a>**AC-7.2** Double click toggles fullscreen
- [ ] <a id="ac-7-3"></a>**AC-7.3** Mouse wheel on the picture changes the volume; on the seek bar it seeks by the small step
- [ ] <a id="ac-7-4"></a>**AC-7.4** In fullscreen the pointer and controls hide after 3 s without movement
- [ ] <a id="ac-7-5"></a>**AC-7.5** Dragging the picture area moves the window (when not fullscreen)
- [ ] <a id="ac-7-6"></a>**AC-7.6** Right click opens a context menu with the common actions (open, tracks, speed, aspect ratio, always on top, screenshot)

### FR-8 Look and feel
- [ ] <a id="ac-8-1"></a>**AC-8.1** The window uses libadwaita widgets (header bar, menus, preferences window, about dialog) and follows the system light/dark setting and accent color
- [ ] <a id="ac-8-2"></a>**AC-8.2** The video area is dark and the controls overlay the video, like other GNOME media players
- [ ] <a id="ac-8-3"></a>**AC-8.3** The window opens with the video's own size (limited to the screen) and remembers its size and position for the next start
- [ ] <a id="ac-8-4"></a>**AC-8.4** The window works on phone-narrow widths without clipped controls (adaptive layout) and on HiDPI screens
- [ ] <a id="ac-8-5"></a>**AC-8.5** The aspect ratio can be set (auto, 16:9, 4:3, 21:9, fill, stretch) and the video can be rotated and flipped

### FR-9 Desktop integration
- [ ] <a id="ac-9-1"></a>**AC-9.1** The app has a desktop file, icon and registered video and audio MIME types, so "Open With" in Files works and it can be chosen as the default video app
- [ ] <a id="ac-9-2"></a>**AC-9.2** Files can be opened by command line argument, by drag and drop onto the window, and by the Open dialog
- [ ] <a id="ac-9-3"></a>**AC-9.3** Starting a second copy hands the files to the running window instead of opening another
- [ ] <a id="ac-9-4"></a>**AC-9.4** The screen does not lock or blank while video is playing, and is released on pause or stop
- [ ] <a id="ac-9-5"></a>**AC-9.5** Media keys (play/pause, next, previous) and the GNOME media controls (MPRIS) work
- [ ] <a id="ac-9-6"></a>**AC-9.6** The About dialog shows name, version (major.minor.patch, from the git tag, never hard-coded) and author Stefan Pichler

### FR-10 Always on top and screenshot
- [ ] <a id="ac-10-1"></a>**AC-10.1** "Always on top" can be toggled from the menu and by key, to the extent the GNOME session allows it
- [ ] <a id="ac-10-2"></a>**AC-10.2** A key saves the current frame as PNG in the Pictures folder, named after the video and the time, and shows a message with the file name

### FR-11 Build and release
- [ ] <a id="ac-11-1"></a>**AC-11.1** The project builds on Fedora with 0 warnings and 0 errors, and stays within the complexity limits (cognitive 10, cyclomatic 11 per function)
- [ ] <a id="ac-11-2"></a>**AC-11.2** A Flatpak manifest in the repository builds and installs the app
- [ ] <a id="ac-11-3"></a>**AC-11.3** A version tag `v*.*.*` makes CI build the release; the version comes from the tag
- [ ] <a id="ac-11-4"></a>**AC-11.4** The README explains building on Fedora (including the `dnf` packages), running, and installing the Flatpak

## Out of scope
- Playing from network shares, URLs and streams as a goal (they may work through mpv, but there is no seek-speed promise)
- DVD and Blu-ray menus, TV tuner, video recording
- Video filters and equalizers beyond aspect, rotate and flip
- Skins and themes beyond the system libadwaita style
- Windows and macOS
- Online subtitle download

## Open questions
- Seek time limits (150 ms HD, 300 ms 4K) are proposals; confirm them or give your own numbers
- Seek steps 5 / 30 / 60 s and the key bindings are proposals taken from PotPlayer habits; should any key differ?
- Should the app keep a history of recent files in addition to resume positions?
- Is a Flatpak the only install target, or should an RPM also be built?
