//! Copies the wallpapers and pieces that come with Vitral to the person's data folder.
use crate::{config::{config_file, pieces, wallpapers, write_file}, legacy::{manifest_file, read_manifest}, platform::{Files, Os}, share::used_files};
use std::{fs, path::Path};

/// Whatever has this marker belongs to Vitral, and is replaced on update.
pub const MARKER: &str = ".bundled";
const OLD_MARKER: &str = ".incluido";

pub fn marked(dir: &Path) -> bool {
    dir.join(MARKER).exists() || dir.join(OLD_MARKER).exists()
}

/// A copy that stops being Vitral's.
pub fn unmark(dir: &Path) {
    [MARKER, OLD_MARKER].iter().for_each(|m| drop(fs::remove_file(dir.join(m))));
}

fn group(dir: &Path) -> Option<String> {
    Some(read_manifest(dir).ok()?.get("group")?.as_str()?.into())
}

/// Pieces used to have no marker: among those, the person's are the ones the editor saved.
pub fn ours(dir: &Path) -> bool {
    marked(dir) || group(dir).is_some_and(|g| g != "mine")
}

/// Installs what came with this version of the program, once per version. Tells whether this is the first time ever.
pub fn refresh() -> Result<bool, String> {
    let first = !config_file().exists() && !wallpapers().exists();
    let Some(from) = Os::bundled().filter(|d| d.join("wallpapers").is_dir()) else { return Ok(false) };
    let to = wallpapers();
    let done = to.with_file_name("bundled.version");
    if fs::read_to_string(&done).is_ok_and(|v| v == env!("CARGO_PKG_VERSION")) {
        return Ok(false);
    }
    for (name, to) in [("wallpapers", to), ("pieces", pieces())] {
        copy(&from.join(name), &to)?;
    }
    write_file(&done, env!("CARGO_PKG_VERSION"))?;
    Ok(first)
}

/// Copies each folder from `from` to `to`. Never replaces something of the person's, nor copies a wallpaper whose art is missing.
/// Returns what it did not copy and why.
pub fn copy(from: &Path, to: &Path) -> Result<Vec<String>, String> {
    let mut told = Vec::new();
    for e in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?.flatten() {
        let (dir, id) = (e.path(), e.file_name().to_string_lossy().into_owned());
        if !manifest_file(&dir).exists() {
            continue;
        }
        let out = to.join(&id);
        if out.exists() && !(marked(&out) || group(&dir).is_some() && ours(&out)) {
            told.push(tr!("“{0}” is yours and stays as it is: the one bundled with Vitral is not copied.", id));
            continue;
        }
        if let Some(name) = used_files(&dir)?.into_iter().find(|n| !dir.join(n).exists()) {
            told.push(tr!("“{0}” is not copied: its art is missing ({1}).", id, name));
            continue;
        }
        // Files that are no longer part of it must not stay behind.
        if marked(&out) {
            fs::remove_dir_all(&out).map_err(|e| format!("{id}: {e}"))?;
        }
        // The marker goes first: if the copy is cut short, the next run completes it.
        write_file(&out.join(MARKER), "")?;
        copy_all(&dir, &out).map_err(|e| format!("{id}: {e}"))?;
    }
    Ok(told)
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let out = to.join(e.file_name());
        if e.path().is_dir() {
            copy_all(&e.path(), &out)?;
        } else {
            fs::copy(e.path(), out)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_your_files_and_skips_wallpapers_without_art() {
        let base = std::env::temp_dir().join(format!("vitral-copy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let put = |file: &str, text: &str| write_file(&base.join(file), text).unwrap();
        let new = |name: &str| format!("name = \"{name}\"\n");
        put("from/lake/wallpaper.toml", &new("the bundled one"));
        put("to/lake/wallpaper.toml", &new("mine"));
        put("from/city/wallpaper.toml", &new("new"));
        put("to/city/wallpaper.toml", &new("old"));
        put("to/city/.bundled", "");
        put("from/bar/wallpaper.toml", "[[layer]]\nfile = \"here.svg\"\nstate = [{ file = \"missing.tpz\" }]\n");
        put("from/bar/here.svg", "");
        put("from/track/wallpaper.toml", "[[layer]]\nfolder = \"runners\"\n");
        put("from/complete/wallpaper.toml", "# \"nothing.png\"\n[[layer]]\nfile = \"sub/here.svg\"\n");
        put("from/complete/sub/here.svg", "");
        put("from/rain/wallpaper.toml", "name = \"new\"\ngroup = \"weather\"\n");
        put("to/rain/wallpaper.toml", "name = \"old\"\ngroup = \"weather\"\n");
        put("from/lights/wallpaper.toml", "name = \"new\"\ngroup = \"weather\"\n");
        put("to/lights/wallpaper.toml", "name = \"mine\"\ngroup = \"mine\"\n");
        let told = copy(&base.join("from"), &base.join("to")).unwrap().join("\n");
        let has = |id: &str, text: &str| fs::read_to_string(base.join("to").join(id).join("wallpaper.toml")).is_ok_and(|t| t.contains(text));
        assert!(has("lake", "mine") && has("lights", "mine"), "what is yours stays");
        assert!(has("city", "new") && has("rain", "new") && has("complete", "sub"), "what is Vitral's is updated");
        assert!(base.join("to/complete/sub/here.svg").exists());
        assert!(!base.join("to/bar").exists() && !base.join("to/track").exists(), "without its art it is not copied");
        assert!(told.contains("missing.tpz") && told.contains("runners") && told.contains("“lake” is yours"), "{told}");
        fs::remove_dir_all(&base).unwrap();
    }
}
