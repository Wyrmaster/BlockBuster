# BlockBuster media player: tasks (plain language)

[spec](spec.md) · [spec (readable)](spec-humanreadable.md) · [plan](plan.md) · [plan (readable)](plan-humanreadable.md) · [tasks](tasks.md) · [tasks (readable)](tasks-humanreadable.md)

Status: In progress (Steps 10 to 16 approved, Step 16 on 2026-12-28; Steps 17 to 21 approved and done 2026-12-31)

Progress: 60 / 60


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

## Step 5: Tracks and subtitles (2 / 2)

- [x] **T-15** Switch audio and subtitle tracks, load subtitle files ([details](tasks.md#t-15))
- [x] **T-16** Fix out-of-sync subtitles and set their size ([details](tasks.md#t-16))

## Step 6: Playlist and resume (5 / 5)

- [x] **T-17** Playlist logic: queue, next, repeat and shuffle ([details](tasks.md#t-17))
- [x] **T-18** Playlist panel in the window ([details](tasks.md#t-18))
- [x] **T-19** Remember where each video stopped ([details](tasks.md#t-19))
- [x] **T-20** Remember chosen tracks for each video ([details](tasks.md#t-20))
- [x] **T-21** Turn resume off or clear it ([details](tasks.md#t-21))

## Step 7: Window, preferences, look (5 / 5)

- [x] **T-22** Preferences window and settings file ([details](tasks.md#t-22))
- [x] **T-23** Aspect ratio, rotate and flip ([details](tasks.md#t-23))
- [x] **T-24** Window remembers its size and fits the video ([details](tasks.md#t-24))
- [x] **T-25** Looks right when narrow, on HiDPI and in light and dark ([details](tasks.md#t-25))
- [x] **T-26** Right-click menu with common actions ([details](tasks.md#t-26))

## Step 8: Desktop integration (5 / 5)

- [x] **T-27** App icon and entry; shows up in "Open With" ([details](tasks.md#t-27))
- [x] **T-28** Open files from everywhere, one running window ([details](tasks.md#t-28))
- [x] **T-29** Screen stays awake during playback ([details](tasks.md#t-29))
- [x] **T-30** GNOME media controls and keyboard media keys ([details](tasks.md#t-30))
- [x] **T-31** Always on top and screenshot key ([details](tasks.md#t-31))

## Step 9: Release (5 / 5)

- [x] **T-32** Enforce the code complexity limits ([details](tasks.md#t-32))
- [x] **T-33** Build the Flatpak and install it ([details](tasks.md#t-33))
- [x] **T-34** A version tag builds the release automatically ([details](tasks.md#t-34))
- [x] **T-35** Write the README ([details](tasks.md#t-35))
- [x] **T-36** Final test on your machine against all criteria ([details](tasks.md#t-36))

## Step 10: Customizable keys (5 / 5)
- [x] **T-37** One table of all actions with their default keys, and the rules for assigning, swapping and refusing keys ([details](tasks.md#t-37))
- [x] **T-38** Save only your changes in the config file; a damaged entry falls back to the default ([details](tasks.md#t-38))
- [x] **T-39** The window uses that table and changes apply at once ([details](tasks.md#t-39))
- [x] **T-40** "Keyboard shortcuts" page in the preferences with capture, Swap/Cancel and reset ([details](tasks.md#t-40))
- [x] **T-41** Tooltips and menus show your keys ([details](tasks.md#t-41))

## Step 11: Transport buttons (4 / 4)
- [x] **T-42** New actions Stop and 10 s seek, and Stop pausing at the first position (changed by the user on 2026-12-28) ([details](tasks.md#t-42))
- [x] **T-43** The playlist can tell whether there is a previous or next item ([details](tasks.md#t-43))
- [x] **T-44** The six buttons in the control bar with tooltips and states ([details](tasks.md#t-44))
- [x] **T-45** Narrow windows move three buttons into the menu; test at both sizes ([details](tasks.md#t-45))

## Step 12: Debian package (4 / 4)
- [x] **T-46** Check build on Debian 13 and fallbacks for newer GTK parts ([details](tasks.md#t-46))
- [x] **T-47** The `.deb` recipe and a local build script ([details](tasks.md#t-47))
- [x] **T-48** GitHub builds the `.deb` on a tag and attaches it to the release ([details](tasks.md#t-48)) (CI proof comes after the push)
- [x] **T-49** Install, start and remove it in a clean Debian 13 container ([details](tasks.md#t-49))

## Step 13: Manual and release (3 / 3)
- [x] **T-50** The manual in the README with a key table checked against the program ([details](tasks.md#t-50))
- [x] **T-51** README section for Debian ([details](tasks.md#t-51))
- [x] **T-52** Acceptance run, regression, release notes for 1.1.0 ([details](tasks.md#t-52))

## Step 14: Folder siblings (3 / 3)
- [x] **T-53** Find the other videos of the opened file's folder, in natural order ([details](tasks.md#t-53))
- [x] **T-54** Opening one video queues them, with a preferences switch that is on by default ([details](tasks.md#t-54))
- [x] **T-55** Test it with one file, several files, a folder, the switch off, a huge folder and an unreadable folder ([details](tasks.md#t-55))

## Step 15: Track keys (1 / 1)
- [x] **T-56** Keys for subtitles on/off, next subtitle track and next audio track, with a message naming the track ([details](tasks.md#t-56))

## Step 16: Tidy the saved positions (4 / 4)
- [x] **T-57** Store each video's length and a rule that drops old or nearly finished positions ([details](tasks.md#t-57))
- [x] **T-58** The player saves the length, drops finished videos, and keeps the two limits as settings ([details](tasks.md#t-58))
- [x] **T-59** Preferences rows for the two limits and a "Clean up saved positions now" button ([details](tasks.md#t-59))
- [x] **T-60** One-time cleanup of your two existing files, with a backup ([details](tasks.md#t-60))


## Step 17: Player keys from every focus (2 / 2)
- [x] **T-61** The player takes its keys from buttons, the seek bar and playlist rows; text fields, menus and dialogs keep theirs ([details](tasks.md#t-61))
- [x] **T-62** Test: seek bar then Up changes the volume, playlist button then Space pauses, dialogs still work ([details](tasks.md#t-62))

## Step 18: Playlist panel (5 / 5)
- [x] **T-63** Playlist can insert entries at a position and keeps the playing one ([details](tasks.md#t-63))
- [x] **T-64** The list no longer jumps to the top; a new current entry is scrolled into view only if hidden ([details](tasks.md#t-64))
- [x] **T-65** Drag entries to reorder, drop files and folders onto the list ([details](tasks.md#t-65))
- [x] **T-66** F6 shows and hides the playlist and can be changed in the preferences ([details](tasks.md#t-66))
- [x] **T-67** Test with a 200-entry playlist: scroll position, F6, drops, reorder ([details](tasks.md#t-67))

## Step 19: Title (1 / 1)
- [x] **T-68** The title bar shows "File name — BlockBuster" and follows the current video ([details](tasks.md#t-68))

## Step 20: README (2 / 2)
- [x] **T-69** A headless script takes dark-style screenshots from generated test videos ([details](tasks.md#t-69))
- [x] **T-70** The README gets an introduction, feature list, contents, screenshots and the new behaviour ([details](tasks.md#t-70))

## Step 21: Acceptance and release (1 / 1)
- [x] **T-71** Full acceptance and regression, release entry 1.2.0; I ask you before tagging ([details](tasks.md#t-71))
