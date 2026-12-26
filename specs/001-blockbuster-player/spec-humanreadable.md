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

## Not part of version 1
- Network shares, URLs and streams as a goal
- DVD/Blu-ray menus, TV tuner, recording
- Video filters and equalizers, skins
- Windows and macOS
- Online subtitle download
- Recent-files list, RPM package

## Decided
- Seek times 150 ms (HD) and 350 ms (4K, raised after measuring) stay
- Default keys and 5 / 30 / 60 s steps stay
- No recent-files list in version 1, only resume positions
- Flatpak only, no RPM
