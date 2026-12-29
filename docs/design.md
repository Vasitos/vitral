# Vitral: design

An engine for animated and interactive wallpapers for Linux (Wayland) and Windows, in Rust and light.
Approved on 2026-12-24.

**Goal:** a generic engine where each wallpaper is a folder with a `wallpaper.toml` and images.
The idea is to keep adding more without touching the code.

**Decisions**
- A `wlr-layer-shell` surface per monitor, without Plasma plugins. On the background layer, except on KDE: there it goes one
  above, because Plasma raises its desktop when clicked and would cover Vitral.
- Vitral draws the icons of `~/Desktop`, because its surface covers the ones of Plasma. Where each one was dragged to is in
  `icons.toml`, next to the settings; without its monitor it waits on the main one.
- On Plasma, the menu of an icon is Plasma's own: `menu.qml` asks its desktop module for it, over an invisible window, in a
  program that ends with the menu and with what was chosen in it. That module is not a public interface: if it is missing or
  fails, the menu is the one below.
- Elsewhere the menu is a popup of the wallpaper, painted without the graphics card. While it is open it has the keyboard, which
  is also what lets it use the clipboard. The trash is `gio`'s, and the windows of properties and “open with” are the desktop's.
- Only the interactive areas and the icons receive the mouse; the rest goes to the desktop.
- OpenGL ES with animations compressed in BC3 (`.tpz`), 30 fps by default.
- It does not draw on covered monitors: on Plasma it asks about the windows, elsewhere it stops by itself.
- Audio: `pw-record` on the output of the system, never the microphone.
- The panel (`vitral-panel`, egui) is another process, so the engine does not carry an interface. They only talk
  through `config.toml` and systemd. It takes the colors and the font of Plasma.
- Settings apply without restarting; if the file is wrong, the engine keeps the previous ones.
- `vitral.service` limits processor and memory. A GIF cannot go over 128 MB of video memory.
- What is opened from the icons goes in its own `systemd-run --scope`: the limits do not reach it.
- A wallpaper cannot run commands: only the fixed actions of the engine.

**Editor (2026-12-25)**
- It works on the same `wallpaper.toml` the engine reads: there is no other format, and what is written by hand can be edited too.
- The preview is the real engine (`Scene` and `Gfx`) inside the window, not an imitation.
- A single way to extend it, the piece: a folder just like a wallpaper. Using it copies it, so the wallpaper does not depend on it.
- Effects declare their controls in comments next to each `uniform`, without another file.
- A draft lives in a hidden folder and only shows up when saved. What comes with Vitral carries the `.bundled` mark and is
  edited as a copy, because updating writes it again.

**Sharing (2026-12-25)**
- A `.vitral` is a `tar.gz` with `wallpaper.toml` and only the files it names.
- It comes from anyone: it is unpacked in a hidden folder, with a list of allowed types and a size limit, and only shows up if
  the engine can load it.

**Videos, gallery and resources (2026-12-25)**
- A video is an image layer whose frames come from the system's `ffmpeg`, in a process of its own: nothing to link, and a broken
  file cannot take the engine down. It sends brightness and color apart (YUV) and the graphics card mixes them; converting them
  in `ffmpeg` cost four times more than decoding. When nobody reads the pipe, `ffmpeg` stops by itself.
- The type of the file is given to `ffmpeg`, never guessed: a playlist disguised as an `.mp4` could name other files.
- The icon next to the clock belongs to the engine, which is always on, so it stays when the panel is closed. The panel it opens
  runs apart from the limits of the engine: outside its service on Linux and outside its job on Windows.
- The gallery is a folder of this repository: what goes in is reviewed in a pull request, and there is no server. The panel and
  `vitral get` download it with the system's `curl`. The same for the notice of new versions, once a day and only with the panel open.
- What does not change is not drawn again: each wallpaper tells whether something moved. If every monitor is covered, after
  10 seconds it stops listening to the music too.
- `unsafe` is only in the drawing (`gfx.rs`), the windows of each system and the limits on Windows; the compiler rejects it elsewhere, and
  a test keeps the list. For the rest, libraries that already solve it.
- NVIDIA's driver leaves an event per frame in Wayland's default queue, and nobody was reading it: 100 MB per hour. The engine
  empties it once per second.

## Systems

The scenes, the drawing, the music analysis and the interface are the same everywhere and know nothing about the system. What
each system does its own way is behind small traits, one for each matter:

| Contract | Traits | Adapters |
|---|---|---|
| `src/platform/mod.rs` (engine) | `Files`, `Locale`, `Processes`, `Load`, `Sound`, `Screen` | `src/platform/linux/`, `src/platform/windows/` |
| `panel/src/platform/mod.rs` (panel) | `Service`, `Dialogs`, `Desktop` | `linux.rs`, `windows.rs` |

`Os` is the adapter of the system it is built for, chosen in a single place, when compiling: it costs nothing while running.

What keeps a change in one system from breaking another:
- The compiler: a system that lacks something of the contract does not build.
- `every_system_has_every_function`: compares the adapters with the contract on any system, so a missing function shows up on
  Linux too, without a Windows computer.
- `only_this_folder_knows_the_system`: nothing outside those folders may ask which system it is on.
- `every_system_keeps_the_contract`: the same checks run on each system, with its real adapter.
- GitHub Actions builds, tests and installs on both before publishing.

To add a system: a folder next to `linux/` with an `Os` that fulfils the traits, its line where `os` is chosen, and its row in the
workflow.

**Windows**
- The wallpaper is a window inside the desktop, behind the icons, which are still shown by Windows. The mouse does not reach it:
  the engine looks at where the cursor is and whether the desktop is what is seen under it.
- Audio: the sound output is recorded (WASAPI), never the microphone. The limits are set by a job object.
- The engine is a console program, so the panel opens it without a window, also when the session starts.

**GNOME**
- It has no `wlr-layer-shell`, so the engine opens a plain window per monitor and an extension (`gnome/`) marks them as the desktop, which
  GNOME keeps behind everything. `Meta.Window.set_type` exists since GNOME 49; before, the extension would have to start
  the engine itself, outside its service and its limits.
- The extension also writes which windows are in front, in the same terms the engine already used for Plasma. If it is turned off,
  it closes the wallpaper, which would otherwise cover the desktop.

## Languages

The text in the code, in English, is the key, and `languages/*.toml` holds the translations. That way the code reads well, and a text
that lacks a translation comes out in English instead of a code. The tests look for every `tr!` and every text of the bundled
wallpapers, and check that no language overflows a button or a card.

Everything was in Spanish until 0.1.0. `src/legacy.rs` still reads those wallpapers and settings; nothing is written that way any more.

**Discarded:** scripts in the wallpapers (they would have to be isolated and use more), `.so` libraries as extensions (they could do
anything on your computer), a QML plugin for Plasma (it lives inside plasmashell), wgpu (more memory for the same), decoding video on
the graphics card (it saves little and takes three times the memory).

**Out of scope for now:** Wallpaper Engine wallpapers, X11, GNOME before 49, the sound of the videos.
