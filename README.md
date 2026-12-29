<div align="center">

<img src="panel/vitral.svg" width="96" alt="">

# Vitral

**Animated wallpapers that follow the music and respond to the mouse.**<br>
For Linux with Wayland and for Windows. Written in Rust to use very little.

### [See it live and download it](https://vasitos.github.io/vitral/)

[![Download](https://img.shields.io/github/v/release/Vasitos/vitral?label=download&color=6c63ff)](https://github.com/Vasitos/vitral/releases/latest)
[![Tests](https://github.com/Vasitos/vitral/actions/workflows/vitral.yml/badge.svg)](https://github.com/Vasitos/vitral/actions/workflows/vitral.yml)

<img src="docs/gif/moonlit-pier.gif" width="820" alt="Someone in a red cloak looks at the full moon from a pier, while petals fall on the lake">

</div>

## The wallpapers it comes with

| | |
|---|---|
| <img src="docs/gif/crimson-field.gif" alt="A swordsman in a red field, in front of a torii and a huge setting sun"><br>**Crimson field.** Wind in the grass, embers and maple leaves at sunset. | <img src="docs/gif/giants-shore.gif" alt="An astronaut sits by a lake on another world, under a giant planet"><br>**Giant's shore.** Stardust, clouds that drift and water that swells. |
| <img src="docs/gif/lantern-alley.gif" alt="Someone with an umbrella in a wet alley full of paper lanterns"><br>**Lantern alley.** The rain falls, and the lanterns light up with the bass. | <img src="docs/gif/lost-falls.gif" alt="An old temple between waterfalls, and a boat on a green lake"><br>**Lost falls.** The water never stops falling, under the rays of the sun. |
| <img src="docs/gif/rainy-attic.gif" alt="A cat looks at the city from a desk by a round window, on a rainy night"><br>**Rainy attic.** Drops slide down the window, over the lights of the city. | <img src="docs/gif/moonlit-pier.gif" alt="Someone in a red cloak at the end of a pier, under a full moon and a cherry tree"><br>**Moonlit pier.** Petals, fireflies and the moon on the water. |

In all of them the picture has depth: it moves with the mouse. More wallpapers, some of which answer your clicks, are in the
**Gallery** of the panel.

The six pictures were made with an image generator (Juggernaut XL v9). The movement is Vitral's own: an effect with a mask that
says what is water, sky, leaves or light. With a mask of its own, any picture of yours can
move the same way.

## Install

The [page](https://vasitos.github.io/vitral/) knows your system and gives you the right file. Everything is also in the [latest release](https://github.com/Vasitos/vitral/releases/latest).

### Windows 10 and 11

| File | What it is for |
|---|---|
| `vitral-windows-x86_64.exe` | The usual one: installs it for you, without an administrator |
| `vitral-windows-x86_64.msi` | Installs it for every user of the computer |
| `vitral-windows-x86_64.zip` | Portable: unzip it anywhere and open `vitral-panel.exe`. Settings and wallpapers stay in its `portable` folder |

The programs are not signed, so Windows may ask before opening them: “More info” and then “Run anyway”. To start it with
the computer, turn that on in **Settings**. It is removed like any other program; your wallpapers stay in `%APPDATA%\vitral`.

### Linux

It works on Wayland with KDE Plasma, Hyprland, Sway and others that have `wlr-layer-shell`, and with GNOME 49 or newer.

**On GNOME**, log out and back in after installing, so it finds the Vitral extension that comes in the package; the panel turns it on.
The extension keeps the wallpaper behind the windows. The overview still shows GNOME's own wallpaper.

| Distribution | Command, after downloading the file |
|---|---|
| Debian 12+, Ubuntu 22.04+, Mint | `sudo apt install ./vitral-linux-x86_64.deb` |
| Fedora | `sudo dnf install ./vitral-linux-x86_64.rpm` |
| Arch, Manjaro, CachyOS | `sudo pacman -U vitral-linux-x86_64.pkg.tar.zst` |
| Any other | `tar -xzf vitral-linux-x86_64.tar.gz && ./Vitral/install.sh` |

Then open **Vitral** from the menu: the first time, the wallpaper turns on by itself. To have it start with your session, turn
that on in **Settings** (`install.sh` already does).

Vitral uses systemd, PipeWire (`pw-record`), `playerctl`, `gio`, `curl`, `ffmpeg` for videos (optional), and `kdialog` or `zenity` to choose files. `install.sh` installs
only for your user, and `install.sh --uninstall` removes it: do that before changing to a package, or your user's copy will keep running.

Updating replaces the wallpapers and pieces that come with Vitral, never yours, even if they have the same name.

## Languages

English, Spanish, Portuguese, French and German. Vitral uses the one of your system; to choose another, go to **Settings**.

## Panel

<img src="docs/panel.png" alt="The Vitral panel with thumbnails of the installed wallpapers">

Look for **Vitral** in the application menu, or open `vitral-panel`:

- **Wallpapers:** change it with one click, create, edit and share, or remove one (it goes to the trash).
- **Gallery:** wallpapers other people share, installed with one click. [Send yours](gallery/README.md).
- **Performance:** live usage, smoothness (15, 30 or 60 frames), brightness, and when to pause: while gaming, or when the
  processor or the graphics card go over the limit you choose.
- **Settings:** language, music, clicks, icons, monitors, starting with the session, and the notice of new versions: once a day,
  when the panel opens, it asks GitHub which one is the latest.

The panel is a separate program: once closed it uses nothing, and the wallpaper stays the same. While the wallpaper is on there is
an **icon next to the clock**: a click opens the panel, or brings it back if it was minimized, and the other button also turns the
wallpaper off. It can be hidden in Settings. On GNOME it needs the AppIndicator extension, which Ubuntu already has.

**Limits:** the engine can use at most half a core and 512 MB of memory (1 GB on Windows, which counts part of the video
memory there). The system enforces them even if a wallpaper goes wrong.

## Create a wallpaper

<img src="docs/editor.png" alt="The editor with the list of layers, the preview and the settings of the wallpaper">

**Create** opens the editor; the pencil on each card edits that wallpaper. The ones that come with Vitral open as a copy of yours.

1. **Add** puts in a layer: your image, GIF or video, text, a clock, rain, music bars, confetti and more.
2. Drag it in the preview, resize it from the corners, and change the rest on the right.
3. **Try it** lets you use the wallpaper as on the desktop, with the music you choose next to it.
4. **Set as wallpaper** saves it and puts it on.

| Key | What it does |
|---|---|
| Ctrl+Z, Ctrl+Shift+Z | Undo and redo |
| Ctrl+S, Ctrl+D, Del | Save, duplicate the layer, delete it |
| Arrows (with Shift, 10 at a time) | Move the layer |
| Shift while dragging a corner | Stretch, or keep the proportions if the layer stretches by itself |

The editor does not keep the comments of a `wallpaper.toml` written by hand: the first time, it leaves the original
next to it, in `wallpaper.before.toml`.

### Videos

**Open file** also makes a wallpaper from an MP4, WebM, MKV or MOV, and in the editor a video is one more image: it can have effects, a
clock or buttons on top. They need `ffmpeg` (`sudo apt install ffmpeg`, `sudo dnf install ffmpeg-free`, `sudo pacman -S ffmpeg`, or
`winget install ffmpeg` on Windows).

The copy has no sound and no camera data, such as where it was recorded. If it is larger than 2560 pixels or goes over 30 frames per second,
it is also made lighter once, so it does not use more every day. A 1080p video uses about 20% of one core, more than the
other wallpapers, and nothing while it is covered.

## Share a wallpaper

The share button on each card saves the wallpaper in a single `.vitral` file. Whoever receives it opens it with a
double click, or with **Open file** in the panel. It carries only what the wallpaper uses, without your name or dates.

When opening one, Vitral rejects whatever does not belong in a wallpaper: programs, links, paths outside its folder, more than
1 GB unpacked, or needing more memory than the engine has (512 MB). Share only art that you are allowed to share.

## Add things to the editor

**A piece** is a folder in `~/.local/share/vitral/pieces/` (on Windows, `%APPDATA%\vitral\pieces`) with the same format as a
wallpaper, and it shows up by itself in “Add”. The puzzle piece button saves the chosen layer as a piece. By hand, its
`wallpaper.toml` can also have `description` and `group` (`backgrounds`, `weather`, `music`, `interactive`, `text` or `mine`).
Using it copies it into the wallpaper, so changing the piece later does not break it.

**An effect** is a `.glsl` file that computes the color of each point. “Effect with code” opens an example and shows the
changes and the errors while you type:

```glsl
uniform float speed; // 0..3 = 1 Speed
uniform vec3 tint;   // color = 0.55 0.45 1.0 Color

vec4 effect(vec2 uv) {   // uv goes from 0 to 1; returns color and opacity
    return vec4(tint, bass * (0.5 + 0.5 * sin(uv.x * 9.0 + time * speed)));
}
```

Each `uniform` with that comment (minimum..maximum = value and name) becomes a control in the editor. These are already there:
`time`, `size`, `bass`, `mids`, `treble`, `volume`, `beat`, `bands[16]`, `since` (seconds since the last signal), `touch` (where it was clicked), `mouse` and `hour`.
With the images of the layer, also `picture(uv)` and `mask(uv)`. An effect cannot read files or run programs, but a badly made one
can load the graphics card: use only pieces from people you trust.

## Use it from the terminal

```
vitral list               installed wallpapers
vitral use <wallpaper>    changes the wallpaper right away
vitral add photo.jpg      makes a wallpaper from an image, a GIF or a video, or installs a .vitral
vitral gallery            wallpapers to download, and with `vitral get <wallpaper>` it installs one
vitral share <wallpaper> x.vitral     saves a wallpaper in a single file
vitral snapshot <wallpaper> x.png music    tries a wallpaper without putting it on
```

The settings are in `~/.config/vitral/config.toml` (on Windows, `%APPDATA%\vitral\config.toml`) and apply when saved:

| Setting | Default | What it does |
|---|---|---|
| `language` | `""` | `en`, `es`, `pt`, `fr` or `de`; empty is the one of the system |
| `wallpaper` | `"moonlit-pier"` | Name of the wallpaper's folder |
| `fps` | `30` | Frames per second at most, from 5 to 60 |
| `detail` | `100` | How many pixels are drawn, in percent of each side of the screen, from 25 to 100 |
| `updates` | `true` | Whether the panel asks GitHub for new versions, once a day |
| `tray` | `true` | An icon next to the clock while the wallpaper is on |
| `brightness` | `1.0` | From 0.2 to 1.0 |
| `pause_in_games` | `true` | Pauses on every monitor with a fullscreen game (on Linux, in Plasma and GNOME). An editor or a video only stops the monitor it covers |
| `pause_on_load` | `true` | Pauses when the computer is busy and comes back by itself when it is not |
| `cpu_limit`, `gpu_limit` | `85` | The percentage at which it pauses, from 20 to 100 |
| `music`, `clicks`, `icons` | `true` | React to the music, to clicks, and show the icons (this one only on Linux) |
| `change` | `"never"` | `"turns"` changes every `change_every` minutes, and `"schedule"` by the time of day |
| `playlist` | `[]` | The ones that take turns; empty is all of them |
| `schedule` | `[]` | For example `[{ from = "07:00", wallpaper = "moonlit-pier" }]` |
| `monitor_wallpapers` | `{}` | For example `{ DP-3 = "rainy-attic" }`; the rest show `wallpaper` |
| `disabled_monitors` | `[]` | For example `["DP-3"]`, or `["DISPLAY2"]` on Windows |

On Linux the icons come from `~/Desktop`; double click to open, and drag to move them, also to another monitor. The right
button opens the menu of the icon: on Plasma, its own; elsewhere, one to open, cut, copy, rename, move to the trash or see the
properties. New ones appear on the monitor at position 0,0. On Windows they are still shown by Windows, and a click on an icon
also reaches the wallpaper.

Graphics usage is measured on NVIDIA, and on Linux also on AMD.

With `pause_on_load`, Vitral measures every 2 seconds. It pauses after 2 high readings in a row and comes back after 3 that are
10 points below the limit, so it does not flicker. While paused it neither draws nor listens to the music. A click on the
wallpaper wakes it for 30 seconds, unless there is a game. Something fullscreen counts as a game if Steam, gamescope or Wine
opened it, or if the graphics card is above 40 %.

## The format inside

The editor writes this file, and it can also be written by hand. Create `~/.local/share/vitral/wallpapers/<name>/wallpaper.toml`
(on Windows, `%APPDATA%\vitral\wallpapers`). Vitral reloads by itself when you save it. Images can be PNG, SVG, `.tpz`
(animations, from a GIF), `.strip` (a PNG with square frames in a row) or a video. With `pixelated = true` at the top of the file,
pixel art is enlarged without smoothing:

```bash
vitral import dance.gif dance.tpz --remove-holes
vitral import frames/ dance.tpz      # a folder of SVG files, one frame each
```

```toml
name = "My wallpaper"
size = [1920, 1080]          # canvas; it adapts to each screen

[[layer]]                    # layers are drawn in order
type = "image"
file = "background.png"

[[layer]]
type = "character"
x = 300
y = 200
width = 1300
zone = [770, 250, 380, 650]  # where it is clicked: x, y, width, height
state = [
  { when = "rest", file = "still.tpz" },
  { when = "music", file = "dance.tpz", beats = 2 },  # one loop every 2 beats
  { when = "click", file = "wave.tpz" },
]
```

| `type` | What it does | Fields |
|---|---|---|
| `image` | Image or animation | `file`, `area`, `add` (as light), `base`, `strength`, `react`, `scroll` (pixels per second, repeats endlessly), `jump` and `pulse` (on every beat), `float` (pixels and seconds), `tilt`, `spin` (degrees per second), `from_level` |
| `effect` | GLSL code | `file`, `picture` and `mask` (images the code reads with `picture(uv)` and `mask(uv)`), `area`, `settings` (a value for each `uniform`), `add`, `base`, `strength`, `react`, `event`, `from_level` |
| `text` | Text, date or time | `text`, `clock` (`text` is a `strftime` format), `x`, `y`, `height`, `align`, `color`, `font`, `weight`, `outline`, `pulse`, `base`, `strength`, `react`, `from_level` |
| `light` | Glow | `center`, `radius`, `color`, `base`, `strength`, `react`, `from_level` |
| `character` | Animations for each state | `x`, `y`, `width`, `zone`, `bounce`, `sway`, `emits`, `level_down_every`, `wobble`, `state` |
| `object` | Something that jumps when clicked and moves to its next image | `files`, `area`, `tilt`, `jump`, `emits` |
| `particles` | Notes, sparks, etc. | `files`, `origin`, `spread`, `per_second`, `always` (also in silence), `per_beat`, `life`, `speed`, `angle`, `fan`, `gravity`, `sway`, `size` (height), `colors`, `follow`, `event`, `per_event`, `delay`, `duration` |
| `race` | Runners that compete; one folder for each | `folder`, `runners`, `lanes`, `scale`, `speed`, `length`, `start`, `finish`, `shadow`, `dust`, `cheer`, `board`, `board_at`, `emits`. Each folder has the strips `wait`, `ready`, `run`, `sprint`, `skill`, `stumble`, `victory`, `greeting`, `tired` and `crying` |
| `button` | Area with an action | `zone`, `action`: `pause-music` or `next-track`, `emits` |

- Any layer accepts `name` (the one the editor shows) and `hidden = true`.
- `when`: `rest` (required), `hover`, `music`, `energy`, `click`. Repeating one alternates between them.
- `emits = "something"` sends a signal when clicked. The `click` states and the particles that have `event = "something"` respond.
- `hold`: seconds a state stays on its last frame; `repeat`: loops it makes.
- `level`: the state only counts at that level (it starts at 0). Several `click` with the same `event` and `level` follow one
  another in order, and `next = [6, 7]` goes to another level, at random if there are several.
- `when = "enter"`: what it does by itself on reaching its `level`. It cannot be interrupted.
- `react`: `bass`, `mids`, `treble`, `volume`, `beat` or `candle`. The opacity is `base + strength × value`.

Up to 0.1.0 this format was in Spanish (`fondo.toml`, `[[capa]]`, `vec4 efecto`). Those wallpapers still work, and the editor
saves them in the new one.

## Development

To build and install from the source code on Linux (it needs Rust):

```bash
git clone https://github.com/Vasitos/vitral && cd vitral && ./install.sh
```

- `cargo test --workspace` runs the tests. The design is in [docs/design.md](docs/design.md).
- **What changes between systems** lives only in `src/platform/` and `panel/src/platform/`, behind the same traits. The tests
  fail if a system does not fulfil them or if something of one system ends up outside those folders, and nothing is published
  until they pass on Linux and on Windows. [How to add another system](docs/design.md#systems).
- **Texts** go in English inside `tr!("…")`, and their translations in `languages/`. A test tells which ones are missing. To add
  a language, copy one of those files and add it to the list in `src/i18n.rs`.
- For the editor to show a new field of the engine, add it to the list of its layer in `panel/src/fields.rs`.
- `docs/gifs.sh` makes the GIFs of this page again.
- Wallpapers you cannot publish go in `private/`: git ignores it, and `install.sh` installs them too.
- **To publish a version:** raise `version` in both `Cargo.toml`. When it reaches `main`, GitHub Actions tests it, builds the packages
  for Linux and Windows, installs each one to check it, and creates the tag and the release.

## License

[GPL-3.0](LICENSE): you can use it, change it and share it. If you share a version of yours, it must carry this same
license and its code.
