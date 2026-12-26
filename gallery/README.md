# The gallery

The wallpapers in this folder are the ones the **Gallery** page of the panel offers, and the ones `vitral get` installs.

## How to send yours

1. Make it in the editor. Share it to a `.vitral` file: it is a `.tar.gz` with only what the wallpaper needs.
2. Unpack it in `gallery/<name>/`, with a name like `night-drive`: `mkdir gallery/night-drive && tar -xzf night-drive.vitral -C gallery/night-drive`
3. Make its picture, `preview.jpg`, of 640 × 360:
   `vitral snapshot ./gallery/night-drive /tmp/a.png music 6 && ffmpeg -i /tmp/a.png -vf scale=640:360 -q:v 4 gallery/night-drive/preview.jpg`
4. Describe it in `index.toml`: name (the same as in its `wallpaper.toml`), a short description in English, who made it, its license and its files.
5. Open a pull request. `cargo test online` says whether anything is missing.

To see it in the panel first: `VITRAL_GALLERY="file://$PWD/gallery" vitral-panel`

## What can be here

- Only what you made, or what its license lets you share: say where it comes from in the pull request. No characters, logos,
  music or images of games, films or brands.
- Nothing sexual, violent or hateful, and no personal data.
- It has to run well on a laptop: no more than about 2 ms per frame at 4K on a mid-range card.

Licenses: any that allows sharing and changing it, such as CC0, CC BY 4.0 or CC BY-SA 4.0.
