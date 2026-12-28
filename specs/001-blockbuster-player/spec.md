# BlockBuster media player

[spec](spec.md) · [spec (readable)](spec-humanreadable.md) · [plan](plan.md) · [plan (readable)](plan-humanreadable.md) · [tasks](tasks.md) · [tasks (readable)](tasks-humanreadable.md)

Status: In progress (FR-12 to FR-16 approved, FR-17 awaiting approval)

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

- [x] <a id="ac-1-1"></a>**AC-1.1** On a local HD (1080p) file, the frame at the target time is on screen within 150 ms of the seek command, for jumps of 5, 30 and 60 s, forward and back. The limit applies to the median of repeated seeks; the slowest single seeks (p95) are reported but not limited
- [x] <a id="ac-1-2"></a>**AC-1.2** On a local 4K HEVC file with hardware decoding, the same holds within 350 ms (decided after measuring: decode speed is the limit; 4K median up to 320 ms)
- [x] <a id="ac-1-3"></a>**AC-1.3** The frame shown is the one at the requested time (within one frame), not the nearest earlier keyframe
- [x] <a id="ac-1-4"></a>**AC-1.4** Pressing a seek key repeatedly (key repeat, 10 jumps per second) never queues up: the picture follows the latest position and the UI does not freeze
- [ ] <a id="ac-1-5"></a>**AC-1.5** Dragging the seek bar updates the picture while dragging, without waiting for the mouse button to be released
- [x] <a id="ac-1-6"></a>**AC-1.6** Seeking works the same in files with sparse keyframes (a keyframe every 10 s), within the limits of AC-1.1, judged as the median over targets spread evenly through the keyframe interval (a seek far after a keyframe has to decode more frames and takes longer, about 1.1 ms per frame on NVDEC). Files with a single keyframe are out of scope: seeks stay exact but are slower, limited by decode speed
- [x] <a id="ac-1-7"></a>**AC-1.7** Audio resumes at the new position within the video limits (median 150 ms on HD, 350 ms on 4K) and without a burst of old audio, also with loudness normalization on

### FR-2 Keyboard control
PotPlayer-style keys. Seek steps and keys can be changed in the preferences.

Default keys:

| Key | Action |
| --- | --- |
| Left / Right | Seek 5 s back / forward |
| Shift+Left / Shift+Right | Seek 30 s back / forward |
| Ctrl+Left / Ctrl+Right | Seek 60 s back / forward |
| Space | Play / pause |
| Up / Down | Volume +/- 5 %, from 0 % to 130 % (100 % is the original level) |
| M | Mute |
| C / X / Z | Speed faster / slower / reset to 1.0x |
| . / , | Step one frame forward / back (pauses) |
| F or Enter | Fullscreen on/off |
| Esc | Leave fullscreen |
| V | Subtitles on / off |
| Shift+S | Next subtitle track (then off, then the first again) |
| Shift+A | Next audio track (wraps around) |

- [ ] <a id="ac-2-1"></a>**AC-2.1** Every key in the table performs its action
- [ ] <a id="ac-2-2"></a>**AC-2.2** The three seek steps can be set to any value from 1 s to 10 min in the preferences and the change applies at once
- [ ] <a id="ac-2-3"></a>**AC-2.3** Speed ranges from 0.25x to 4x in steps of 0.25x and keeps pitch (no chipmunk audio)
- [ ] <a id="ac-2-4"></a>**AC-2.4** Frame stepping works forward and back
- [ ] <a id="ac-2-5"></a>**AC-2.5** A short on-screen message shows the result of a key (for example "+30 s", "1.25x", "Volume 70 %", up to "Volume 130 %")
- [ ] <a id="ac-2-6"></a>**AC-2.6** A "Normalize loudness" setting (on by default) makes quiet files louder without clipping and evens out loud and quiet parts; it can be turned off in the preferences, applies at once and is stored

### FR-3 Seek bar with thumbnail preview
The bottom control bar shows elapsed and total time and a seek bar. Hovering over the seek bar shows a small preview of
the frame at that time with its timestamp.

- [x] <a id="ac-3-1"></a>**AC-3.1** Hovering shows a preview frame and time within 100 ms of the mouse stopping, for local HD files on an idle or normally loaded machine (the preview worker runs at low priority so playback comes first; under full CPU saturation the preview can take several hundred ms)
- [ ] <a id="ac-3-2"></a>**AC-3.2** Clicking the seek bar jumps to the clicked time (see FR-1)
- [ ] <a id="ac-3-3"></a>**AC-3.3** Previews are created in the background and never slow down playback or seeking
- [x] <a id="ac-3-4"></a>**AC-3.4** The control bar hides after 3 s without mouse movement while playing, and shows again on movement or key press

### FR-4 Subtitles and audio/subtitle tracks
- [ ] <a id="ac-4-1"></a>**AC-4.1** Embedded subtitle tracks are listed and can be switched or turned off
- [ ] <a id="ac-4-2"></a>**AC-4.2** External subtitle files with the same name next to the video (srt, ass, ssa, vtt, sub) are loaded automatically; others can be added by menu or drag and drop
- [ ] <a id="ac-4-3"></a>**AC-4.3** Embedded audio tracks are listed and can be switched
- [ ] <a id="ac-4-4"></a>**AC-4.4** Subtitle delay and audio delay can be changed in steps of 100 ms by key and reset
- [ ] <a id="ac-4-5"></a>**AC-4.5** Subtitle size can be changed in the preferences
- [ ] <a id="ac-4-6"></a>**AC-4.6** The chosen audio and subtitle track of a file is remembered with its resume position (FR-5)
- [ ] <a id="ac-4-7"></a>**AC-4.7** A key (default V) turns the subtitles on and off without losing the chosen track; with no subtitle track it shows "No subtitles"
- [ ] <a id="ac-4-8"></a>**AC-4.8** A key (default Shift+S) cycles through the subtitle tracks, then off, then the first again; the message names the track (language and title)
- [ ] <a id="ac-4-9"></a>**AC-4.9** A key (default Shift+A) cycles through the audio tracks and wraps around; the message names the track; with one track it says so

### FR-5 Playlist and resume position
- [ ] <a id="ac-5-1"></a>**AC-5.1** Opening several files, or a folder, creates a playlist; next and previous work by key and button; the next file starts when one ends
- [ ] <a id="ac-5-2"></a>**AC-5.2** The playlist panel can be shown and hidden, entries can be reordered and removed
- [ ] <a id="ac-5-3"></a>**AC-5.3** When a file is opened that was left earlier, playback continues at the saved position (minus 3 s); it starts from the beginning if less than 30 s had been played or fewer than 30 s are left
- [ ] <a id="ac-5-4"></a>**AC-5.4** The position is saved on pause, on seek, on closing and at least every 10 s, and survives a crash or kill of the app
- [ ] <a id="ac-5-5"></a>**AC-5.5** The preferences can turn resume off and clear the saved positions
- [ ] <a id="ac-5-6"></a>**AC-5.6** Repeat modes: off, repeat one, repeat all, shuffle

### FR-6 Hardware decoding
- [ ] <a id="ac-6-1"></a>**AC-6.1** NVDEC hardware decoding is used automatically when available and falls back to software decoding when not; VA-API is used only when the user selects Hardware, because on the tested AMD 780M it seeks slower than software and would break AC-1.1 to AC-1.3
- [ ] <a id="ac-6-2"></a>**AC-6.2** 4K HEVC and AV1 files play smoothly (no dropped frames in a 5-minute test) on hardware that can decode them (NVDEC automatically, VA-API with the Hardware setting; otherwise software, within the seek limits of FR-1)
- [ ] <a id="ac-6-3"></a>**AC-6.3** The preferences have a setting for decoding: automatic, hardware, software
- [ ] <a id="ac-6-4"></a>**AC-6.4** If hardware decoding fails mid-file, playback switches to software and continues without closing the player

### FR-7 Mouse control and fullscreen
- [x] <a id="ac-7-1"></a>**AC-7.1** Single click on the picture toggles pause (after the double-click time has passed)
- [x] <a id="ac-7-2"></a>**AC-7.2** Double click toggles fullscreen
- [x] <a id="ac-7-3"></a>**AC-7.3** Mouse wheel on the picture changes the volume (0 to 130 %); on the seek bar it seeks by the small step
- [ ] <a id="ac-7-4"></a>**AC-7.4** In fullscreen the pointer and controls hide after 3 s without movement
- [x] <a id="ac-7-5"></a>**AC-7.5** Dragging the picture area moves the window (when not fullscreen)
- [ ] <a id="ac-7-6"></a>**AC-7.6** Right click opens a context menu with the common actions (open, tracks, speed, aspect ratio, always on top, screenshot)

### FR-8 Look and feel
- [ ] <a id="ac-8-1"></a>**AC-8.1** The window uses libadwaita widgets (header bar, menus, preferences window, about dialog) and follows the system light/dark setting and accent color
- [ ] <a id="ac-8-2"></a>**AC-8.2** The video area is dark and the controls overlay the video, like other GNOME media players
- [ ] <a id="ac-8-3"></a>**AC-8.3** The window opens with the video's own size (limited to the screen) and remembers its size and maximized state for the next start (the position is left to the compositor, because GTK 4 cannot read or set it)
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
- [ ] <a id="ac-10-1"></a>**AC-10.1** "Always on top" can be toggled from the menu and by key on X11 sessions with `wmctrl` installed; on Wayland (GNOME) the app shows a hint to use the window menu (Alt+Space), because no API exists
- [ ] <a id="ac-10-2"></a>**AC-10.2** A key saves the current frame as PNG in the Pictures folder, named after the video and the time, and shows a message with the file name

### FR-11 Build and release
- [ ] <a id="ac-11-1"></a>**AC-11.1** The project builds on Fedora with 0 warnings and 0 errors, and stays within the complexity limits (cognitive 10, cyclomatic 11 per function)
- [ ] <a id="ac-11-2"></a>**AC-11.2** A Flatpak manifest in the repository builds and installs the app
- [ ] <a id="ac-11-3"></a>**AC-11.3** A version tag `vMAJOR.MINOR.PATCH` makes CI build the release; the version comes from the tag
- [ ] <a id="ac-11-4"></a>**AC-11.4** The README explains building on Fedora (including the `dnf` packages), running, and installing the Flatpak

### FR-12 Transport buttons
The control bar next to the progress line gets a full transport row, left to right: Previous, Back 10 s, Play/Pause,
Forward 10 s, Next, Stop. Phone width keeps Previous, Play/Pause and Next visible and moves the rest into the overflow
menu.

- [x] <a id="ac-12-1"></a>**AC-12.1** The control bar shows Previous, Back 10 s, Play/Pause, Forward 10 s, Next and Stop, each with a tooltip that names its key
- [x] <a id="ac-12-2"></a>**AC-12.2** Previous and Next follow the playlist exactly like their keys (repeat and shuffle respected); they are disabled when there is nothing to go to
- [x] <a id="ac-12-3"></a>**AC-12.3** Back and Forward 10 s use the same exact, coalesced seek as the keyboard and meet the limits of FR-1
- [x] <a id="ac-12-4"></a>**AC-12.4** Stop pauses playback and seeks to the very first position (exact seek, like the keyboard); the file stays loaded, the window shows its first frame, the playlist and current item stay, and the old position is not saved for resume (the file reopens from the start). MPRIS reports Paused at position 0 and Play resumes from there; with nothing loaded Stop does nothing. Button, key and MPRIS Stop behave identically (changed by the user on 2026-12-28)
- [x] <a id="ac-12-5"></a>**AC-12.5** The buttons follow the auto-hide of the controls (FR-7), work with the keyboard focus, and have accessible names for screen readers
- [x] <a id="ac-12-6"></a>**AC-12.6** At phone width at least Previous, Play/Pause and Next stay visible; the other buttons are reachable from the menu

### FR-13 Customizable keyboard shortcuts
The preferences get a "Keyboard shortcuts" page that lists every action with its key. Clicking a key row waits for the
new key; Escape cancels. Mouse actions are not part of this.

- [ ] <a id="ac-13-1"></a>**AC-13.1** The preferences list every keyboard action (all actions of FR-2 plus the transport buttons of FR-12) with its current key
- [ ] <a id="ac-13-2"></a>**AC-13.2** Choosing a row and pressing a key assigns it; Escape cancels; Backspace clears the key of that action
- [ ] <a id="ac-13-3"></a>**AC-13.3** An action can have more than one key; adding and removing keys works per action
- [ ] <a id="ac-13-4"></a>**AC-13.4** If the key is already used by another action, the dialog names that action and offers Swap or Cancel; nothing is changed without a choice
- [ ] <a id="ac-13-5"></a>**AC-13.5** Each action has a "Reset" button, and the page has "Reset all" (with a confirmation); defaults are those of FR-2
- [ ] <a id="ac-13-6"></a>**AC-13.6** Changes apply at once without restart, are saved in the config file, and survive restarts
- [ ] <a id="ac-13-7"></a>**AC-13.7** A damaged or unknown entry in the config file is ignored with the default used instead; the player never fails to start because of it
- [ ] <a id="ac-13-8"></a>**AC-13.8** Keys that a text field needs (typing in a dialog) and the system keys (for example Alt+F4) cannot break the player; reserved keys are refused with a message
- [ ] <a id="ac-13-9"></a>**AC-13.9** Tooltips, the right-click menu and the shortcut overview show the current keys, not the defaults

### FR-14 Install on Debian
The release carries a `.deb` package next to the Flatpak. Debian 13 (trixie) and Ubuntu 25.04 or newer install it with
`apt`; older systems (Debian 12) use the Flatpak, which needs no newer libraries.

- [ ] <a id="ac-14-1"></a>**AC-14.1** CI builds a `.deb` for amd64 on Debian 13 when a version tag is pushed and attaches it to the release; its version comes from the tag with the CI build number
- [ ] <a id="ac-14-2"></a>**AC-14.2** `apt install ./blockbuster_*.deb` on a clean Debian 13 installs the player with all dependencies from the Debian repositories and the application starts
- [ ] <a id="ac-14-3"></a>**AC-14.3** The package installs the desktop file, icon, metainfo and the MIME associations, so double-clicking a video offers BlockBuster
- [ ] <a id="ac-14-4"></a>**AC-14.4** Removing the package leaves no files behind except the user's own settings and resume data
- [ ] <a id="ac-14-5"></a>**AC-14.5** The build recipe lives in the repository (`packaging/debian/`) and builds locally with documented commands on Debian 13
- [ ] <a id="ac-14-6"></a>**AC-14.6** The README has an apt section for building from source on Debian, and says which Debian and Ubuntu releases need the Flatpak instead

### FR-15 Manual in the README
The README gets a "Manual" section for people who use the player, not only for those who build it.

- [ ] <a id="ac-15-1"></a>**AC-15.1** The manual explains how to start videos: from the command line (`blockbuster file1 file2 ...`, folders, the second start handing over to the running window), by double-clicking in the file manager, "Open With", and drag and drop
- [ ] <a id="ac-15-2"></a>**AC-15.2** The manual explains how to make BlockBuster the default app for videos on GNOME, for the Flatpak and the `.deb`
- [ ] <a id="ac-15-3"></a>**AC-15.3** The manual covers the control bar and its buttons, the seek bar and preview, the playlist, subtitles and tracks, resume, the preferences and the loudness option
- [ ] <a id="ac-15-4"></a>**AC-15.4** The manual has a table of all default keys and says how to change them; it matches the program (a test or script checks the key table against the code)
- [ ] <a id="ac-15-5"></a>**AC-15.5** The manual explains the hardware-decoding setting and the known limits (always on top on Wayland, window position)

### FR-16 Load the other videos of the folder
When exactly one file is opened (command line, file manager, "Open With", the Open files dialog, or a second start that
hands over to the running window), the player also queues all other media files of that folder, in natural order. The
opened file plays first; the files before it sit in front of it so Previous works. A switch in the preferences,
"Load other videos from the same folder", turns it off. It is on by default.

- [ ] <a id="ac-16-1"></a>**AC-16.1** Opening exactly one file creates a playlist of all media files in its folder (not subfolders) in natural order, with the opened file as the current item
- [ ] <a id="ac-16-2"></a>**AC-16.2** Opening several files, or a folder, is not changed by this feature
- [ ] <a id="ac-16-3"></a>**AC-16.3** The preferences have a switch "Load other videos from the same folder"; it is on by default; turning it off makes opening one file play only that file, and the choice is saved
- [ ] <a id="ac-16-4"></a>**AC-16.4** Next and Previous move through the folder files; when the last one ends the playlist ends as usual; resume positions work for every file
- [ ] <a id="ac-16-5"></a>**AC-16.5** Only media files are queued (the same filter as FR-5); hidden files, other file types and the file being played twice never appear
- [ ] <a id="ac-16-6"></a>**AC-16.6** If the folder cannot be read (for example outside the Flatpak's file access), the opened file still plays and no error is shown; the manual names this limit
- [ ] <a id="ac-16-7"></a>**AC-16.7** A folder with 5,000 files opens without freezing the window, and the opened file starts playing at once; the listing is finished within 200 ms or happens in the background and the playlist fills in afterwards
- [ ] <a id="ac-16-8"></a>**AC-16.8** The change is visible: the playlist panel shows the queued files, and the preferences text says what the switch does

### FR-17 Tidy the saved positions
Saved positions (FR-5) are removed automatically when they are old or when the video is as good as watched. Both limits
are set in the preferences, and a button applies them at once. The existing "Clear saved positions" still deletes
everything.

- [ ] <a id="ac-17-1"></a>**AC-17.1** A saved position that was last saved more than N days ago is removed; N is set in the preferences (default 7; 0 means never)
- [ ] <a id="ac-17-2"></a>**AC-17.2** A saved position at or beyond P percent of the video's length is removed, and so is one for a video that played to its end; P is set in the preferences (default 95, from 50 to 100)
- [ ] <a id="ac-17-3"></a>**AC-17.3** The player stores each video's length with its position so the percentage can be applied; entries saved by earlier versions without a length are only subject to the age rule until the video is played again
- [ ] <a id="ac-17-4"></a>**AC-17.4** The rules run when the saved positions are loaded at start, when a position is saved, and when the button is pressed; a position being written for the running video is never removed while it is below P percent
- [ ] <a id="ac-17-5"></a>**AC-17.5** The preferences have a row "Forget positions after N days" and a row "Treat as watched at P %", next to the Resume switch, and a button "Clean up saved positions now" that applies both rules at once and shows how many were removed
- [ ] <a id="ac-17-6"></a>**AC-17.6** Positions of videos that no longer exist are not removed by these rules (the file may be on an unplugged drive); only "Clear saved positions" removes everything
- [ ] <a id="ac-17-7"></a>**AC-17.7** The settings are saved in the config file; invalid values fall back to the defaults; the resume file stays valid for older versions of the player (the length is an optional field)

## Out of scope
- Playing from network shares, URLs and streams as a goal (they may work through mpv, but there is no seek-speed promise)
- DVD and Blu-ray menus, TV tuner, video recording
- Video filters and equalizers beyond aspect, rotate and flip
- Skins and themes beyond the system libadwaita style
- Windows and macOS
- Online subtitle download
- Recent-files list, RPM package
- Debian packages for Debian 12 or older, other architectures than amd64, an apt repository (the `.deb` is a release download)
- Customizing mouse actions
- Pattern matching of file names (only "all media files of the folder"), subfolders, adding siblings on drag and drop

## Resolved questions
- Seek times stay as proposed: 150 ms on HD, 350 ms on 4K with hardware decoding (raised from 300 ms after measuring)
- Seek steps (5 / 30 / 60 s) and the default keys stay as proposed
- No recent-files list in v1; only resume positions (FR-5)
- Flatpak is the main install target; a `.deb` for Debian 13 / Ubuntu 25.04+ was added in FR-14; no RPM
