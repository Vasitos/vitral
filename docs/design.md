# Vitral: design

An engine for animated and interactive wallpapers for Linux (Wayland) and Windows, in Rust and light.
Approved on 2026-12-24.

**Goal:** a generic engine where each wallpaper is a folder with a `wallpaper.toml` and images.
The idea is to keep adding more without touching the code.

**Decisions**
- A `wlr-layer-shell` surface per monitor, without Plasma plugins. On the background layer, except on KDE: there it goes one
  above, because Plasma raises its desktop when clicked and would cover Vitral.
- Vitral draws the icons of `~/Desktop`, because its surface covers the ones of Plasma.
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

## Languages

The text in the code, in English, is the key, and `languages/*.toml` holds the translations. That way the code reads well, and a text
that lacks a translation comes out in English instead of a code. The tests look for every `tr!` and every text of the bundled
wallpapers, and check that no language overflows a button or a card.

Everything was in Spanish until 0.1.0. `src/legacy.rs` still reads those wallpapers and settings; nothing is written that way any more.

**Discarded:** scripts in the wallpapers (they would have to be isolated and use more), `.so` libraries as extensions (they could do
anything on your computer), a QML plugin for Plasma (it lives inside plasmashell), looping video (it does not react), wgpu (more
memory for the same).

**Out of scope for now:** a store, Wallpaper Engine wallpapers, X11, GNOME (it has no layer-shell), a different wallpaper on each monitor.
