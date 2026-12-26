#![forbid(unsafe_code)]
use std::{env, path::Path, process::ExitCode};
use vitral::{
    install,
    audio::Snapshot,
    share,
    config::{Config, is_path, wallpaper_dir, list},
    import::{self, Cut},
    online,
    bundled, i18n, legacy, platform::{Os, Processes, Screen}, scene, tr,
};

const HELP: &str = "\
vitral: animated and interactive wallpapers

  vitral                                 shows the chosen wallpaper
  vitral list                            installed wallpapers
  vitral use <wallpaper>                 changes the wallpaper (also the one on screen)
  vitral use <wallpaper> <monitor>       only on that monitor, like DP-2
  vitral add <file>                      installs a .vitral, or makes a wallpaper from an image, a GIF
                                         or a video
  vitral gallery                         wallpapers other people share, to install with `get`
  vitral get <wallpaper>                 installs one from the gallery
  vitral share <wallpaper> <file>        saves the wallpaper in a single .vitral file
  vitral import <gif|folder of svg> <tpz> [--remove-background | --remove-holes]
                                         prepares an animation; removes the white background
                                         around it, or the enclosed holes too
  vitral snapshot <wallpaper> <png> [rest|music|energy|click|x,y[,every]] [seconds]
                                         tries a wallpaper without applying it; if <png> is a folder,
                                         saves every frame there, 15 per second
  vitral bundled <from> <to>             copies the wallpapers that come with Vitral, without touching yours

<wallpaper> is an installed name or the path of a folder with a wallpaper.toml.";

fn snapshot(wallpaper: &str, out: &Path, mode: &str, secs: f32) -> Result<(), String> {
    // "x,y" clicks that point of the wallpaper; "x,y,s" repeats it every s seconds.
    let numbers: Vec<f32> = mode.split(',').filter_map(|v| v.parse().ok()).collect();
    let at = match numbers[..] {
        [x, y] => Some(([x, y], f32::INFINITY)),
        [x, y, every] if every > 0. => Some(([x, y], every)),
        _ => None,
    };
    let (music, energetic) = match mode {
        _ if at.is_some() => (false, false),
        "rest" | "click" => (false, false),
        "music" => (true, false),
        "energy" => (true, true),
        _ => return Err(tr!("unknown mode “{0}”", mode)),
    };
    let scene = scene::Scene::load(&wallpaper_dir(wallpaper)?)?;
    let click = match at {
        Some(p) => Some(p),
        None => scene.hits().next().filter(|_| mode == "click").map(|[x, y, w, h]| ([x + w / 2., y + h / 2.], f32::INFINITY)),
    };
    let audio = |beats| Snapshot::fake(music, energetic, beats);
    let all = out.is_dir();
    let mut n = 0;
    let save = |w: i32, h: i32, px| {
        n += 1;
        let size = resvg::tiny_skia::IntSize::from_wh(w as u32, h as u32).ok_or(tr!("invalid size"))?;
        let pix = resvg::tiny_skia::Pixmap::from_vec(px, size).ok_or(tr!("invalid image"))?;
        pix.save_png(if all { out.join(format!("{n:04}.png")) } else { out.into() }).map_err(|e| e.to_string())
    };
    Os::offscreen(|gfx| gfx.snapshot(scene, audio, secs, click, all, save)).map_err(|e| e.to_string())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    legacy::migrate();
    i18n::set(&Config::load().unwrap_or_default().language);
    // Someone may use the terminal before opening the panel.
    bundled::refresh()?;
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => Os::run(Config::load()?).map_err(|e| e.to_string()),
        ["list"] => {
            list().iter().for_each(|(id, _)| println!("{id}"));
            Ok(())
        }
        ["add", file] => install::run(file.as_ref()).map(|id| println!("{id}")),
        ["gallery"] => online::gallery().map(|all| all.iter().for_each(|e| println!("{}: {}", e.id, i18n::tr(&e.description)))),
        ["get", id] => {
            Os::limit_memory(install::MEMORY)?;
            online::get(id).map(|id| println!("{id}"))
        }
        ["share", wallpaper, out] => {
            let out = Path::new(out).with_extension(share::EXTENSION);
            if out.exists() {
                return Err(tr!("{0} already exists", out.display()));
            }
            share::save(&wallpaper_dir(wallpaper)?, &out).map(|_| println!("{}", out.display()))
        }
        ["use", name, ref monitor @ ..] if monitor.len() < 2 => {
            let dir = wallpaper_dir(name)?;
            scene::Scene::load(&dir)?;
            // A relative path would stop working when started from another folder.
            let wallpaper = if is_path(name) { dir.canonicalize().map_err(|e| e.to_string())?.display().to_string() } else { name.into() };
            let mut config = Config::load()?;
            config.choose(wallpaper, monitor.first().copied());
            config.save()
        }
        ["bundled", from, to] => {
            bundled::copy(from.as_ref(), to.as_ref())?.iter().for_each(|m| eprintln!("{m}"));
            Ok(())
        }
        ["import", gif, out, ref cut @ ..] => {
            let cut = match cut {
                [] => Cut::Nothing,
                ["--remove-background"] => Cut::Outside,
                ["--remove-holes"] => Cut::Holes,
                _ => return Err(HELP.into()),
            };
            import::run(gif.as_ref(), out.as_ref(), cut).map(|s| println!("{s}"))
        }
        ["snapshot", wallpaper, out] => snapshot(wallpaper, out.as_ref(), "rest", 1.),
        ["snapshot", wallpaper, out, mode] => snapshot(wallpaper, out.as_ref(), mode, 1.),
        ["snapshot", wallpaper, out, mode, secs] => snapshot(wallpaper, out.as_ref(), mode, secs.parse().map_err(|_| tr!("the seconds must be a number"))?),
        ["help" | "-h" | "--help"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
