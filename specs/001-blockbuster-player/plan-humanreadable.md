# BlockBuster media player: plan (plain language)

[spec](spec.md) · [spec (readable)](spec-humanreadable.md) · [plan](plan.md) · [plan (readable)](plan-humanreadable.md) · [tasks](tasks.md) · [tasks (readable)](tasks-humanreadable.md)

Status: In progress (FR-12 to FR-17 approved, FR-17 on 2026-12-28; FR-18 to FR-22 approved and done 2026-12-31)

## The idea in short
We write the player in Rust. mpv (the engine behind many good players) decodes the video; GTK4 and libadwaita draw the
window so it looks like Stencil. The video is drawn inside our own window, so the controls can float over it.

## Your machine
Fedora 45 on Wayland with an NVIDIA RTX 5070 Ti and an AMD iGPU. Both are tested for hardware decoding. What's still
missing for building: Rust, the GTK4/libadwaita/mpv development packages and flatpak-builder. I'll give you the exact
commands in the first task.

## How the parts work
- **Instant seeking** ([FR-1](spec.md#fr-1-instant-seeking)): mpv keeps a large buffer of already-read video (also
  behind the current position), so jumps back are quick. Seek requests never pile up: only the newest one counts. We
  build a benchmark that measures from "seek pressed" to "picture drawn", and tune until it is under 150 ms.
- **Keys and mouse** ([FR-2](spec.md#fr-2-keyboard-control), [FR-7](spec.md#fr-7-mouse-control-and-fullscreen)): a key
  table maps keys to actions; seek steps are settings.
- **Seek-bar preview** ([FR-3](spec.md#fr-3-seek-bar-with-thumbnail-preview)): a second, hidden mpv grabs small
  pictures in the background, so playback is never disturbed.
- **Subtitles and tracks** ([FR-4](spec.md#fr-4-subtitles-and-audiosubtitle-tracks)): mpv does the work; we add menus.
- **Playlist and resume** ([FR-5](spec.md#fr-5-playlist-and-resume-position)): our own queue; positions go into a small
  file that is written safely so a crash cannot damage it.
- **Hardware decoding** ([FR-6](spec.md#fr-6-hardware-decoding)): Automatic uses NVIDIA's decoder (NVDEC) where it works and software otherwise, because on the AMD chip the hardware decoder seeks slower than software; the "Hardware" setting also tries VA-API; Software never uses the GPU. mpv never picks its slow Vulkan decoder.
- **Look** ([FR-8](spec.md#fr-8-look-and-feel)): libadwaita windows, menus and preferences; adapts to narrow windows.
- **Desktop** ([FR-9](spec.md#fr-9-desktop-integration), [FR-10](spec.md#fr-10-always-on-top-and-screenshot)): "Open
  With", one running window, screen stays awake, media keys. Always-on-top is best effort because Wayland has no
  standard way to do it.
- **Release** ([FR-11](spec.md#fr-11-build-and-release)): a Flatpak, built automatically on GitHub when a version tag
  is pushed. Version number comes from the tag.

## Decided while building
- The Flatpak targets the GNOME 51 runtime, because GNOME 50 has an older GTK than the one on your machine.
- Debug output from mpv is only on in development builds.
- Only the EGL graphics path is supported, which is what GNOME uses on Wayland and X11.

## Quality
Every change must build with no warnings and stay within the complexity limits. One script runs all checks, and GitHub
runs it on every push. Logic is separated from the windows so it can be tested without a screen.

## New in the second round
- **Transport buttons ([FR-12](spec.md#fr-12-transport-buttons)):** the control bar gets Previous, Back 10 s, Play/Pause, Forward 10 s, Next and Stop. Buttons and keys trigger the very same actions, so they behave alike. Stop pauses the video and jumps back to its first position; the file stays open and the old position is not remembered (changed by the user on 2026-12-28). On a narrow window three buttons move into the menu.
- **Your own keys ([FR-13](spec.md#fr-13-customizable-keyboard-shortcuts)):** one table lists every action with its default key. The preferences get a "Keyboard shortcuts" page: click a row, press a key. Taken keys ask Swap or Cancel. Only your changes are saved, so a damaged entry falls back to the default and never stops the player.
- **Debian ([FR-14](spec.md#fr-14-install-on-debian)):** a `.deb` for Debian 13 and Ubuntu 25.04+, built by GitHub next to the Flatpak. The player currently uses newer GTK parts than Debian 13 has, so the first step is a check build there; where needed the newer parts get a fallback. If a fallback would change what you see, I ask you first. Debian 12 uses the Flatpak.
- **Manual ([FR-15](spec.md#fr-15-manual-in-the-readme)):** written last in the README. Its key table is generated from the program and a test fails if the README drifts.

- **Folder siblings ([FR-16](spec.md#fr-16-load-the-other-videos-of-the-folder)):** when you open one video, the player lists the other media files of its folder in natural order and queues them around it. The file starts at once and the list fills in a moment later, so big folders never delay playback. A preferences switch (on by default) turns it off. In the Flatpak it only works where the sandbox may read the folder.

- **Tidy positions ([FR-17](spec.md#fr-17-tidy-the-saved-positions)):** every saved position also stores the video length. One small rule function removes entries older than N days or beyond P % and runs when the file loads, when saving and on a button in the preferences. Positions of videos on missing drives are kept. Your two existing files get a one-time cleanup with a backup first.

- **Keys from every focus ([FR-18](spec.md#fr-18-player-keys-work-from-every-focus)):** the player's key handler already sees every key first; it just stops leaving Space, Enter and the arrows to buttons and sliders. Text fields, open menus and all dialogs (preferences, key capture) still keep their keys.
- **Playlist ([FR-19](spec.md#fr-19-playlist-drag-and-drop-and-a-key-for-the-panel), [FR-21](spec.md#fr-21-playlist-keeps-its-scroll-position)):** the jump to the top happens because the whole list is rebuilt on every change. Now only the "playing" marker is updated when the entries are the same, and the scroll position is restored when they changed. Rows get drag handles for reordering, and the list accepts dropped files; a new model function inserts at a position. F6 is one more entry in the key table.
- **Title ([FR-20](spec.md#fr-20-current-video-in-the-title-bar)):** one small function builds the text; the session sets it whenever the current video changes.
- **README ([FR-22](spec.md#fr-22-readme-with-screenshots)):** a headless script takes the screenshots from generated test videos in the dark style; the README is rewritten around them.

## Main risks
- Exact seeking in videos with very rare keyframes might be slower than 150 ms. First fix: more buffering and hardware
  decoding. Last resort (only with your OK): quick approximate pictures while you drag, exact on release.
- Packaging mpv with NVIDIA decoding inside the Flatpak can be fiddly. It comes last so it can't block the player.
- mpv-devel comes from RPM Fusion; I'll help you enable it if needed.
- Debian 13 has an older GTK and libadwaita than the player uses now; the check build (T-46) shows how much needs a fallback.
- Customizable keys must not collide with keys the system keeps for itself; those are refused.
- Space/Enter stop pressing focused buttons and the arrows stop moving the seek slider (you accepted this); dialogs stay safe.
- Drag and drop is hard to test headlessly, so the position maths and the playlist model are unit-tested.
