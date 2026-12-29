//! A wallpaper in a single `.vitral` file: a compressed tar with its `wallpaper.toml` and the files it uses.
//! It can come from anyone, so nothing inside is trusted when opening it.
use crate::{
    install::{free_name, slug},
    config::wallpapers,
    legacy::{MANIFEST, OLD_MANIFEST, manifest_file, read_manifest},
    scene::Scene,
    video,
};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read},
    path::{Component, Path, PathBuf},
};
use toml::{Table, Value};

pub const EXTENSION: &str = "vitral";
/// The most a wallpaper can take once decompressed.
const LIMIT: u64 = 1 << 30;
const MAX_FILES: usize = 5000;

/// Visits every file a layer names.
pub fn each_file(layer: &mut Table, f: &mut dyn FnMut(&mut String) -> Result<(), String>) -> Result<(), String> {
    for key in ["file", "files", "picture", "mask", "folder", "start", "finish", "shadow", "dust", "cheer", "board"] {
        match layer.get_mut(key) {
            Some(Value::String(s)) => f(s)?,
            Some(Value::Array(a)) => {
                for v in a {
                    if let Value::String(s) = v {
                        f(s)?;
                    }
                }
            }
            _ => {}
        }
    }
    for state in layer.get_mut("state").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(t) = state.as_table_mut() {
            each_file(t, f)?;
        }
    }
    Ok(())
}

/// A file in someone else's wallpaper must never point outside its folder.
pub fn stays_inside(name: &str) -> Result<(), String> {
    let ok = !name.is_empty() && Path::new(name).components().all(|c| matches!(c, Component::Normal(_)));
    if ok { Ok(()) } else { Err(tr!("“{0}” points outside its folder", name)) }
}

/// Whether a file with that path can be part of someone else's wallpaper.
pub(crate) fn acceptable(name: &str) -> Result<(), String> {
    stays_inside(name)?;
    if allowed(Path::new(name)) { Ok(()) } else { Err(tr!("that wallpaper contains something it should not: “{0}”", name)) }
}

fn allowed(path: &Path) -> bool {
    [MANIFEST, OLD_MANIFEST].iter().any(|m| path == Path::new(m)) || path.extension().and_then(|e| e.to_str()).is_some_and(|e| ["glsl", "png", "svg", "tpz", "strip", "tira"].contains(&e) || video::KINDS.iter().any(|k| k.0 == e))
}

/// What the manifest in `dir` names, with paths inside the folder.
pub(crate) fn used_files(dir: &Path) -> Result<Vec<String>, String> {
    let mut table = read_manifest(dir)?;
    let mut all = Vec::new();
    for layer in table.get_mut("layer").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_table_mut) {
        each_file(layer, &mut |name| {
            stays_inside(name)?;
            all.push(name.clone());
            Ok(())
        })?;
    }
    Ok(all)
}

fn gather(dir: &Path, name: PathBuf, all: &mut BTreeMap<PathBuf, PathBuf>) -> Result<(), String> {
    let path = dir.join(&name);
    if path.is_dir() {
        for e in fs::read_dir(&path).map_err(|e| format!("{}: {e}", path.display()))?.flatten() {
            gather(dir, name.join(e.file_name()), all)?;
        }
    } else if allowed(&name) {
        all.insert(name, path);
    }
    Ok(())
}

/// Everything the wallpaper in `dir` uses, not whatever else is in its folder.
fn everything(dir: &Path) -> Result<BTreeMap<PathBuf, PathBuf>, String> {
    let mut all = BTreeMap::new();
    for name in used_files(dir)?.into_iter().chain([manifest_file(dir).file_name().unwrap_or_default().to_string_lossy().into_owned()]) {
        gather(dir, name.into(), &mut all)?;
    }
    Ok(all)
}

#[cfg(test)]
pub(crate) fn contents(dir: &Path) -> Result<Vec<String>, String> {
    Ok(everything(dir)?.into_keys().map(|p| p.to_string_lossy().replace('\\', "/")).collect())
}

/// Saves the wallpaper in `dir` to `out`.
pub fn save(dir: &Path, out: &Path) -> Result<(), String> {
    let all = everything(dir)?;
    let temp = out.with_extension("vitral.part");
    let write = || -> io::Result<()> {
        let mut tar = tar::Builder::new(GzEncoder::new(File::create(&temp)?, Compression::default()));
        for (name, path) in &all {
            let file = File::open(path)?;
            // No owner or dates: the file says nothing about who shares it.
            let mut head = tar::Header::new_gnu();
            head.set_size(file.metadata()?.len());
            head.set_mode(0o644);
            tar.append_data(&mut head, name, file)?;
        }
        tar.into_inner()?.finish()?.sync_all()?;
        fs::rename(&temp, out)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&temp);
        format!("{}: {e}", out.display())
    })
}

/// Installs the wallpaper inside `file`. Returns the name of its folder.
pub fn open(file: &Path) -> Result<String, String> {
    receive(None, |dir| extract(file, dir))
}

/// `fill` puts a wallpaper in a hidden folder and says its name; it is only installed if all of it went well.
pub(crate) fn receive(id: Option<&str>, fill: impl FnOnce(&Path) -> Result<String, String>) -> Result<String, String> {
    let temp = wallpapers().join(free_name(&wallpapers(), &format!(".received-{}", std::process::id()), ""));
    fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let done = fill(&temp).and_then(|name| {
        let id = free_name(&wallpapers(), &id.map_or_else(|| slug(&name), Into::into), "");
        fs::rename(&temp, wallpapers().join(&id)).map_err(|e| e.to_string())?;
        Ok(id)
    });
    done.inspect_err(|_| drop(fs::remove_dir_all(&temp)))
}

fn extract(file: &Path, dir: &Path) -> Result<String, String> {
    let broken = |_: io::Error| tr!("that file is damaged or is not a Vitral wallpaper").to_string();
    // The limit applies to the decompressed data: a small file can hold a huge amount.
    let raw = GzDecoder::new(File::open(file).map_err(|e| format!("{}: {e}", file.display()))?).take(LIMIT);
    let mut tar = tar::Archive::new(raw);
    for (n, entry) in tar.entries().map_err(broken)?.enumerate() {
        let mut entry = entry.map_err(broken)?;
        let name = entry.path().map_err(broken)?.into_owned();
        if n >= MAX_FILES {
            return Err(tr!("that wallpaper has too many files").into());
        }
        acceptable(&name.to_string_lossy())?;
        if !entry.header().entry_type().is_file() {
            return Err(tr!("that wallpaper contains something it should not: “{0}”", name.display()));
        }
        let to = dir.join(&name);
        fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
        let mut out = File::create_new(&to).map_err(|e| format!("{}: {e}", name.display()))?;
        let size = io::copy(&mut entry, &mut out).map_err(broken)?;
        if size != entry.size() {
            return Err(tr!("that file is incomplete or too big").into());
        }
    }
    check(dir)
}

/// Makes sure someone else's wallpaper works and names nothing outside. Returns its name.
pub(crate) fn check(dir: &Path) -> Result<String, String> {
    used_files(dir)?;
    Ok(Scene::load(dir)?.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tar(files: &[(&str, tar::EntryType, &[u8])]) -> Vec<u8> {
        let mut b = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for (name, kind, data) in files {
            let mut h = tar::Header::new_gnu();
            // By hand, because `tar` refuses to write bad paths.
            h.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
            h.set_entry_type(*kind);
            h.set_size(data.len() as u64);
            h.set_cksum();
            b.append(&h, *data).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn round_trip_with_only_the_files_it_uses() {
        let base = std::env::temp_dir().join(format!("vitral-share-{}", std::process::id()));
        let (from, to) = (base.join("a"), base.join("b"));
        fs::create_dir_all(from.join("sub")).unwrap();
        fs::create_dir_all(&to).unwrap();
        let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/>";
        for f in ["sub/a.svg", "private.svg", ".bundled"] {
            fs::write(from.join(f), svg).unwrap();
        }
        fs::write(from.join("wallpaper.toml"), "name = 'Mío'\n[[layer]]\ntype = 'image'\nfile = 'sub/a.svg'").unwrap();
        let file = base.join("x.vitral");
        save(&from, &file).unwrap();
        assert_eq!(extract(&file, &to).unwrap(), "Mío");
        assert!(to.join("sub/a.svg").exists() && !to.join("private.svg").exists() && !to.join(".bundled").exists());
        // Cut in half, it is rejected.
        let bytes = fs::read(&file).unwrap();
        fs::write(&file, &bytes[..bytes.len() / 2]).unwrap();
        let _ = fs::remove_dir_all(&to);
        fs::create_dir_all(&to).unwrap();
        assert!(extract(&file, &to).is_err());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rejects_malicious_files() {
        use tar::EntryType as E;
        let base = std::env::temp_dir().join(format!("vitral-traps-{}", std::process::id()));
        let good: (&str, E, &[u8]) = ("wallpaper.toml", E::Regular, b"nombre = 'x'");
        for (i, (files, want)) in [
            (vec![good, ("../outside.png", E::Regular, b"x" as &[u8])], "outside its folder"),
            (vec![good, ("/tmp/outside.png", E::Regular, b"x")], "outside its folder"),
            (vec![good, ("a.png", E::Symlink, b"")], "should not"),
            (vec![good, ("a.sh", E::Regular, b"x")], "should not"),
            (vec![good, ("sub/wallpaper.toml", E::Regular, b"x")], "should not"),
            (vec![good, good], "wallpaper.toml"),
            (vec![("wallpaper.toml", E::Regular, b"nombre = 'x'\n[[layer]]\ntype = 'image'\nfile = '/etc/x.png'")], "outside its folder"),
            (vec![], "wallpaper.toml"),
        ]
        .into_iter()
        .enumerate()
        {
            let dir = base.join(format!("{i}/inside"));
            fs::create_dir_all(&dir).unwrap();
            let file = base.join("x.vitral");
            fs::write(&file, tar(&files)).unwrap();
            let e = extract(&file, &dir).unwrap_err();
            assert!(e.contains(want), "{i}: {e}");
            assert!(!base.join(format!("{i}/outside.png")).exists());
        }
        fs::write(base.join("x.vitral"), "this is not a wallpaper").unwrap();
        assert!(extract(&base.join("x.vitral"), &base).unwrap_err().contains("damaged"));
        let _ = fs::remove_dir_all(&base);
    }
}
