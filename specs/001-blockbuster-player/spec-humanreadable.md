# BlockBuster media player (plain language)

[spec](spec.md) · [spec (readable)](spec-humanreadable.md) · [plan](plan.md) · [plan (readable)](plan-humanreadable.md) · [tasks](tasks.md) · [tasks (readable)](tasks-humanreadable.md)

Status: Approved

## What this is
A video player for your Fedora/GNOME machine that works like PotPlayer and looks like Stencil. The main goal: when you
jump 5, 30 or 60 seconds, the picture is there at once, not after a second of waiting. It is built with Rust, GTK4,
libadwaita and mpv, and shipped as a Flatpak. The app is called BlockBuster.

## What changes for you

### Instant seeking ([FR-1](spec.md#fr-1-instant-seeking))
Jump or drag the seek bar and the right picture shows immediately, on the exact time.
- [x] HD file: picture within 150 ms, for 5, 30 and 60 s, forward and back, judged on the median of repeated seeks ([AC-1.1](spec.md#ac-1-1))
- [x] 4K file with hardware decoding: within 350 ms ([AC-1.2](spec.md#ac-1-2))
- [x] Shows the exact requested frame, not an earlier one ([AC-1.3](spec.md#ac-1-3))
- [x] Holding a seek key never makes the player lag ([AC-1.4](spec.md#ac-1-4))
- [ ] Dragging the bar shows live pictures ([AC-1.5](spec.md#ac-1-5))
- [x] Also fast for files with few keyframes, judged over targets spread through the keyframe interval ([AC-1.6](spec.md#ac-1-6))
- [x] Sound follows without a gap or an echo of old sound ([AC-1.7](spec.md#ac-1-7))

### Keyboard ([FR-2](spec.md#fr-2-keyboard-control))
PotPlayer-like keys: arrows seek 5 s, Shift+arrows 30 s, Ctrl+arrows 60 s (all changeable), Space pauses, C/X/Z change
speed, comma/period step frames, F is fullscreen.
- [ ] All default keys work ([AC-2.1](spec.md#ac-2-1))
- [ ] Seek steps can be set from 1 s to 10 min ([AC-2.2](spec.md#ac-2-2))
- [ ] Speed 0.25x to 4x without changing pitch ([AC-2.3](spec.md#ac-2-3))
- [ ] Frame stepping forward and back ([AC-2.4](spec.md#ac-2-4))
- [ ] A short on-screen message confirms each action ([AC-2.5](spec.md#ac-2-5))
- [ ] Quiet videos are made louder by a "Normalize loudness" setting, on by default and switchable in the preferences ([AC-2.6](spec.md#ac-2-6))

### Seek bar with preview ([FR-3](spec.md#fr-3-seek-bar-with-thumbnail-preview))
Hover the bar to see a small picture of that moment.
- [x] Preview within 100 ms on a normally loaded machine; playback has priority, so a fully busy CPU can make it slower ([AC-3.1](spec.md#ac-3-1))
- [ ] Click to jump ([AC-3.2](spec.md#ac-3-2))
- [ ] Previews never slow playback ([AC-3.3](spec.md#ac-3-3))
- [x] Controls hide after 3 s of no movement ([AC-3.4](spec.md#ac-3-4))

### Subtitles and tracks ([FR-4](spec.md#fr-4-subtitles-and-audiosubtitle-tracks))
- [ ] Switch embedded subtitles ([AC-4.1](spec.md#ac-4-1))
- [ ] External subtitle files load automatically or by drag and drop ([AC-4.2](spec.md#ac-4-2))
- [ ] Switch audio tracks ([AC-4.3](spec.md#ac-4-3))
- [ ] Subtitle and audio delay in 100 ms steps ([AC-4.4](spec.md#ac-4-4))
- [ ] Subtitle size setting ([AC-4.5](spec.md#ac-4-5))
- [ ] Your track choice is remembered per file ([AC-4.6](spec.md#ac-4-6))
- [ ] Key V turns subtitles on and off ([AC-4.7](spec.md#ac-4-7))
- [ ] Key Shift+S cycles subtitle tracks, then off ([AC-4.8](spec.md#ac-4-8))
- [ ] Key Shift+A cycles audio tracks ([AC-4.9](spec.md#ac-4-9))

### Playlist and resume ([FR-5](spec.md#fr-5-playlist-and-resume-position))
- [ ] Several files or a folder become a playlist; next file starts automatically ([AC-5.1](spec.md#ac-5-1))
- [ ] Playlist panel with reorder and remove ([AC-5.2](spec.md#ac-5-2))
- [ ] Reopening a file continues where you stopped ([AC-5.3](spec.md#ac-5-3))
- [ ] Position is saved often, even if the app crashes ([AC-5.4](spec.md#ac-5-4))
- [ ] Resume can be turned off and cleared ([AC-5.5](spec.md#ac-5-5))
- [ ] Repeat one, repeat all, shuffle ([AC-5.6](spec.md#ac-5-6))

### Hardware decoding ([FR-6](spec.md#fr-6-hardware-decoding))
- [ ] NVIDIA card decoding is used automatically, with a fallback to software; VA-API (AMD/Intel) only when you choose Hardware, because it seeks slower there ([AC-6.1](spec.md#ac-6-1))
- [ ] 4K HEVC and AV1 play smoothly on NVIDIA automatically, on AMD/Intel with the Hardware setting ([AC-6.2](spec.md#ac-6-2))
- [ ] Setting: automatic, hardware or software ([AC-6.3](spec.md#ac-6-3))
- [ ] If hardware fails, playback continues in software ([AC-6.4](spec.md#ac-6-4))

### Mouse and fullscreen ([FR-7](spec.md#fr-7-mouse-control-and-fullscreen))
- [x] Click pauses ([AC-7.1](spec.md#ac-7-1))
- [x] Double click toggles fullscreen ([AC-7.2](spec.md#ac-7-2))
- [x] Wheel changes volume; on the seek bar it seeks ([AC-7.3](spec.md#ac-7-3))
- [ ] In fullscreen, pointer and controls hide ([AC-7.4](spec.md#ac-7-4))
- [x] Drag the picture to move the window ([AC-7.5](spec.md#ac-7-5))
- [ ] Right-click menu ([AC-7.6](spec.md#ac-7-6))

### Look and feel ([FR-8](spec.md#fr-8-look-and-feel))
- [ ] Native libadwaita look, follows light/dark and accent color ([AC-8.1](spec.md#ac-8-1))
- [ ] Dark video area with overlay controls ([AC-8.2](spec.md#ac-8-2))
- [ ] Window fits the video and remembers size and maximized state; the position is left to the compositor ([AC-8.3](spec.md#ac-8-3))
- [ ] Works at narrow widths and on HiDPI ([AC-8.4](spec.md#ac-8-4))
- [ ] Aspect ratio, rotate and flip ([AC-8.5](spec.md#ac-8-5))

### Desktop integration ([FR-9](spec.md#fr-9-desktop-integration))
- [ ] "Open With" in Files and default video app ([AC-9.1](spec.md#ac-9-1))
- [ ] Open by argument, drag and drop or dialog ([AC-9.2](spec.md#ac-9-2))
- [ ] A second start reuses the running window ([AC-9.3](spec.md#ac-9-3))
- [ ] Screen stays awake while playing ([AC-9.4](spec.md#ac-9-4))
- [ ] Media keys and GNOME media controls ([AC-9.5](spec.md#ac-9-5))
- [ ] About dialog shows version from the git tag and author Stefan Pichler ([AC-9.6](spec.md#ac-9-6))

### Always on top and screenshot ([FR-10](spec.md#fr-10-always-on-top-and-screenshot))
- [ ] Always-on-top toggle on X11 with wmctrl; a hint on Wayland ([AC-10.1](spec.md#ac-10-1))
- [ ] Screenshot key saves a PNG to Pictures ([AC-10.2](spec.md#ac-10-2))

### Build and release ([FR-11](spec.md#fr-11-build-and-release))
- [ ] Builds with 0 warnings within complexity limits ([AC-11.1](spec.md#ac-11-1))
- [ ] Flatpak manifest builds and installs ([AC-11.2](spec.md#ac-11-2))
- [ ] A version tag triggers the release build ([AC-11.3](spec.md#ac-11-3))
- [ ] README explains building on Fedora and installing ([AC-11.4](spec.md#ac-11-4))

### Transport buttons ([FR-12](spec.md#fr-12-transport-buttons))
- [x] Control bar: Previous, Back 10 s, Play/Pause, Forward 10 s, Next, Stop, with tooltips ([AC-12.1](spec.md#ac-12-1))
- [x] Previous/Next follow the playlist and are greyed out when there is none ([AC-12.2](spec.md#ac-12-2))
- [x] The 10 s buttons seek as fast as the keys ([AC-12.3](spec.md#ac-12-3))
- [x] Stop pauses and rewinds the video to its first position; the file stays open, and the old position is not remembered (changed by the user on 2026-12-28) ([AC-12.4](spec.md#ac-12-4))
- [x] They hide with the controls, work with the keyboard and screen readers ([AC-12.5](spec.md#ac-12-5))
- [x] On a narrow window Previous, Play/Pause and Next stay; the rest is in the menu ([AC-12.6](spec.md#ac-12-6))

### Customizable shortcuts ([FR-13](spec.md#fr-13-customizable-keyboard-shortcuts))
- [x] A "Keyboard shortcuts" page in the preferences lists every action with its key ([AC-13.1](spec.md#ac-13-1))
- [x] Click a row, press the new key; Escape cancels, Backspace clears ([AC-13.2](spec.md#ac-13-2))
- [x] An action can have several keys ([AC-13.3](spec.md#ac-13-3))
- [x] A key that is already taken asks Swap or Cancel ([AC-13.4](spec.md#ac-13-4))
- [x] Reset per action and Reset all ([AC-13.5](spec.md#ac-13-5))
- [x] Changes apply at once and are saved ([AC-13.6](spec.md#ac-13-6))
- [x] A broken config entry never stops the player from starting ([AC-13.7](spec.md#ac-13-7))
- [x] Reserved and system keys are refused with a message ([AC-13.8](spec.md#ac-13-8))
- [x] Tooltips and menus show your keys ([AC-13.9](spec.md#ac-13-9))

### Install on Debian ([FR-14](spec.md#fr-14-install-on-debian))
- [ ] Each release has a `.deb` for Debian 13 and Ubuntu 25.04+, built by CI ([AC-14.1](spec.md#ac-14-1))
- [x] `apt install ./blockbuster_*.deb` works on a clean Debian 13 ([AC-14.2](spec.md#ac-14-2))
- [x] Icon, menu entry and video associations are installed ([AC-14.3](spec.md#ac-14-3))
- [x] Removing it leaves only your own settings ([AC-14.4](spec.md#ac-14-4))
- [x] The recipe is in the repository ([AC-14.5](spec.md#ac-14-5))
- [x] The README explains apt and tells Debian 12 users to use the Flatpak ([AC-14.6](spec.md#ac-14-6))

### Manual ([FR-15](spec.md#fr-15-manual-in-the-readme))
- [x] How to start videos: command line, double-click, Open With, drag and drop ([AC-15.1](spec.md#ac-15-1))
- [x] How to make BlockBuster the default video app ([AC-15.2](spec.md#ac-15-2))
- [x] Control bar, seek bar, playlist, subtitles, resume, preferences ([AC-15.3](spec.md#ac-15-3))
- [x] A key table that matches the program, and how to change keys ([AC-15.4](spec.md#ac-15-4))
- [x] Hardware decoding setting and known limits ([AC-15.5](spec.md#ac-15-5))

### Load the other videos of the folder ([FR-16](spec.md#fr-16-load-the-other-videos-of-the-folder))
- [x] Opening one file queues every other video of its folder in natural order; the opened one plays first ([AC-16.1](spec.md#ac-16-1))
- [x] Opening several files or a folder works as before ([AC-16.2](spec.md#ac-16-2))
- [x] A preferences switch "Load other videos from the same folder", on by default ([AC-16.3](spec.md#ac-16-3))
- [x] Next/Previous walk through the folder; resume works for each file ([AC-16.4](spec.md#ac-16-4))
- [x] Only videos and audio are queued, never hidden or other files ([AC-16.5](spec.md#ac-16-5))
- [x] If the folder can't be read, the file plays anyway ([AC-16.6](spec.md#ac-16-6))
- [x] Large folders don't freeze the window ([AC-16.7](spec.md#ac-16-7))
- [x] The playlist panel shows the queued files; the switch explains itself ([AC-16.8](spec.md#ac-16-8))

### Tidy the saved positions ([FR-17](spec.md#fr-17-tidy-the-saved-positions))
- [x] Positions older than N days are dropped; N is a setting, default 7, 0 = never ([AC-17.1](spec.md#ac-17-1))
- [x] Positions at or past P % of the video, or of videos that ended, are dropped; P is a setting, default 95 ([AC-17.2](spec.md#ac-17-2))
- [x] The player stores each video's length to apply that; old entries only expire by age ([AC-17.3](spec.md#ac-17-3))
- [x] The rules run at start, when saving and on the button ([AC-17.4](spec.md#ac-17-4))
- [x] Two rows and a "Clean up saved positions now" button in the preferences ([AC-17.5](spec.md#ac-17-5))
- [x] Videos on unplugged drives keep their positions ([AC-17.6](spec.md#ac-17-6))
- [x] Settings are saved; the resume file stays readable by older versions ([AC-17.7](spec.md#ac-17-7))

### Player keys work from every focus ([FR-18](spec.md#fr-18-player-keys-work-from-every-focus))
- [x] With the focus on the seek bar, a button or a playlist row, all player keys still work: arrows, Space, Enter ([AC-18.1](spec.md#ac-18-1))
- [x] After dragging the seek bar, Up/Down change the volume ([AC-18.2](spec.md#ac-18-2))
- [x] After clicking the playlist button, Space pauses instead of clicking it again ([AC-18.3](spec.md#ac-18-3))
- [x] Text fields and open menus keep their own keys ([AC-18.4](spec.md#ac-18-4))
- [x] Trade-off: Space/Enter no longer press a focused button and arrows no longer move the seek bar slider or playlist selection; the mouse works as before ([AC-18.5](spec.md#ac-18-5))

### Playlist drag and drop and a key for the panel ([FR-19](spec.md#fr-19-playlist-drag-and-drop-and-a-key-for-the-panel))
- [x] Drag entries to reorder them; playback of the current video continues ([AC-19.1](spec.md#ac-19-1), [AC-19.2](spec.md#ac-19-2))
- [x] Drop videos or folders from the file manager onto the panel to add them where you drop ([AC-19.3](spec.md#ac-19-3))
- [x] Dropping onto the video works as before ([AC-19.4](spec.md#ac-19-4))
- [x] F6 shows or hides the playlist from anywhere; it can be changed in the preferences ([AC-19.5](spec.md#ac-19-5))

### Current video in the title bar ([FR-20](spec.md#fr-20-current-video-in-the-title-bar))
- [x] The title reads "File name — BlockBuster" and follows the current video; just "BlockBuster" when there is none ([AC-20.1](spec.md#ac-20-1), [AC-20.2](spec.md#ac-20-2), [AC-20.3](spec.md#ac-20-3))

### Playlist keeps its scroll position ([FR-21](spec.md#fr-21-playlist-keeps-its-scroll-position))
- [x] Double-clicking an entry no longer scrolls the list to the top ([AC-21.1](spec.md#ac-21-1))
- [x] Removing, reordering, adding and auto-advance keep the position ([AC-21.2](spec.md#ac-21-2))
- [x] A new current entry that is out of view is scrolled into view, nothing moves otherwise ([AC-21.3](spec.md#ac-21-3))
- [x] Hiding and showing the panel keeps the position ([AC-21.4](spec.md#ac-21-4))

### README with screenshots ([FR-22](spec.md#fr-22-readme-with-screenshots))
- [x] The README opens with what the player is, a feature list and a table of contents ([AC-22.1](spec.md#ac-22-1))
- [x] It shows dark-style screenshots of the player, playlist, preferences, shortcuts and the phone layout, made headlessly from generated test media ([AC-22.2](spec.md#ac-22-2), [AC-22.3](spec.md#ac-22-3))
- [x] The manual explains the new behaviour of this release and lists F6 ([AC-22.4](spec.md#ac-22-4))
- [x] Nothing of the old manual or the install and development sections is lost ([AC-22.5](spec.md#ac-22-5))

## Not part of version 1
- Network shares, URLs and streams as a goal
- DVD/Blu-ray menus, TV tuner, recording
- Video filters and equalizers, skins
- Windows and macOS
- Online subtitle download
- Recent-files list, RPM package
- Debian 12 or older packages, other architectures, an apt repository
- Customizing mouse actions
- Matching by file name pattern (all videos of the folder are used), subfolders, adding neighbours on drag and drop

## Decided
- Dropping a file that is already in the playlist adds it a second time; the list scrolls to a new current entry only when it is out of view (confirmed 2026-12-31)
- Seek times 150 ms (HD) and 350 ms (4K, raised after measuring) stay
- Default keys and 5 / 30 / 60 s steps stay
- No recent-files list in version 1, only resume positions
- Flatpak plus a `.deb` for Debian 13 / Ubuntu 25.04+; no RPM
