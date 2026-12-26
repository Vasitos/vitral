//! What takes a while: other programs, dialogs and files. None of this runs on the window's thread.
use crate::platform::{Desktop, Dialogs, Os};
use std::{env, fs, path::{Path, PathBuf}, process::Command};
use vitral::{
    tr,
    install::free_name,
    share,
    config::{cache, is_path, wallpapers},
};

pub fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let out = vitral::no_console(Command::new(program).args(args)).output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim_end().into());
    }
    let text = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if text.is_empty() { tr!("{0} failed", program) } else { text })
}

/// The program that draws, installed next to this one.
pub fn engine() -> PathBuf {
    let beside = env::current_exe().ok().map(|p| p.with_file_name(format!("vitral{}", env::consts::EXE_SUFFIX))).filter(|p| p.exists());
    beside.unwrap_or_else(|| "vitral".into())
}

pub fn add(file: &str) -> Result<String, String> {
    let much = |e: String| if e.contains("memory allocation") { tr!("that wallpaper needs too much memory").into() } else { e };
    run(&engine().to_string_lossy(), &["add", file]).map_err(much)
}

/// Installs a wallpaper of the gallery.
pub fn get(id: &str) -> Result<String, String> {
    run(&engine().to_string_lossy(), &["get", id])
}

pub const IMAGES: &str = "*.png *.jpg *.jpeg *.webp *.gif *.svg *.tpz *.strip *.tira *.mp4 *.webm *.mkv *.mov";

/// Asks where and saves the wallpaper in a single file. Returns the name it ended up with.
pub fn share(id: &str) -> Result<Option<String>, String> {
    let to = Os::choose_target(tr!("Save the wallpaper to share it"), &format!("{id}.{}", share::EXTENSION))?;
    let Some(mut to) = to.map(PathBuf::from) else { return Ok(None) };
    if to.extension().is_none_or(|e| e != share::EXTENSION) {
        // If the name differs from the confirmed one, nothing existing gets replaced.
        let dir = to.parent().unwrap_or(Path::new("/")).to_path_buf();
        to = dir.join(free_name(&dir, &to.file_name().unwrap_or_default().to_string_lossy(), &format!(".{}", share::EXTENSION)));
    }
    share::save(&wallpapers().join(id), &to)?;
    Ok(Some(to.file_name().unwrap_or_default().to_string_lossy().into_owned()))
}

pub fn trash(id: &str) -> Result<(), String> {
    // Only folders of installed wallpapers, never a path.
    if id.is_empty() || id.starts_with('.') || is_path(id) {
        return Err(tr!("“{0}” is not an installed wallpaper", id));
    }
    Os::throw(&wallpapers().join(id))
}

/// Small image of a wallpaper or a piece, stored as `key` so it is not drawn every time.
pub fn thumbnail(from: &Path, key: &str, how: &[&str]) -> Result<image::RgbaImage, String> {
    let dir = cache().join("thumbnails");
    let file = dir.join(format!("{key}.png"));
    let time = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
    if time(&file) > time(&vitral::legacy::manifest_file(from))
        && let Ok(img) = image::open(&file)
    {
        return Ok(img.into_rgba8());
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let big = dir.join(format!(".{key}.png"));
    let done = run(&engine().to_string_lossy(), &[&["snapshot", &from.to_string_lossy(), &big.to_string_lossy()], how].concat()).and_then(|_| image::open(&big).map_err(|e| e.to_string()));
    let _ = fs::remove_file(&big);
    let small = done?.resize_to_fill(640, 360, image::imageops::FilterType::Triangle).into_rgba8();
    small.save(&file).map_err(|e| e.to_string())?;
    Ok(small)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trash_rejects_paths() {
        for id in ["", ".", "..", "../x", "/etc", ".hidden"] {
            assert!(trash(id).unwrap_err().contains("is not an installed"), "{id}");
        }
    }
}
