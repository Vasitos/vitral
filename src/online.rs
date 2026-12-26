//! What Vitral takes from the internet: whether there is a new version, and the gallery. The system's `curl` does it.
use crate::{
    config::{cache, wallpapers, write_file},
    install::slug,
    share,
};
use serde::Deserialize;
use std::{env, fs, process::Command, time::Duration};

pub const HOME: &str = "https://github.com/Vasitos/vitral";
const GALLERY: &str = "https://raw.githubusercontent.com/Vasitos/vitral/main/gallery";
/// The most a file can take.
const LIMIT: usize = 100 << 20;
const DAY: Duration = Duration::from_secs(24 * 3600);

/// A wallpaper of the gallery, as `gallery/index.toml` describes it.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub license: String,
    /// What it needs besides its `wallpaper.toml`.
    pub files: Vec<String>,
}

#[derive(Deserialize)]
struct Index {
    wallpaper: Vec<Entry>,
}

fn curl(args: &[&str], url: &str) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new("curl");
    // Only these two: `file` is to try a gallery before sending it.
    cmd.args(["-fsS", "--proto", "=https,file", "--connect-timeout", "10", "--max-time", "120", "--max-filesize", &LIMIT.to_string()]).args(args).args(["--", url]);
    let out = crate::no_console(&mut cmd).output().map_err(|e| format!("curl: {e}"))?;
    if out.status.success() && out.stdout.len() <= LIMIT {
        return Ok(out.stdout);
    }
    let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(tr!("could not connect: {0}", if why.is_empty() { "curl".into() } else { why }))
}

fn fetch(path: &str) -> Result<Vec<u8>, String> {
    let from = env::var("VITRAL_GALLERY").unwrap_or_else(|_| GALLERY.into());
    curl(&[], &format!("{from}/{path}"))
}

pub fn gallery() -> Result<Vec<Entry>, String> {
    let index = fetch("index.toml")?;
    let mut all = parse(&String::from_utf8_lossy(&index))?;
    all.sort_by_cached_key(|e| crate::i18n::tr(&e.name).to_lowercase());
    Ok(all)
}

/// Nothing in the index is trusted: whatever could leave its folder is left out.
fn parse(index: &str) -> Result<Vec<Entry>, String> {
    let index: Index = toml::from_str(index).map_err(|e| e.to_string())?;
    Ok(index.wallpaper.into_iter().filter(|e| e.id == slug(&e.id) && e.files.iter().all(|f| share::acceptable(f).is_ok())).collect())
}

/// Its picture, in JPEG.
pub fn preview(e: &Entry) -> Result<Vec<u8>, String> {
    fetch(&format!("{}/preview.jpg", e.id))
}

/// Installs a wallpaper of the gallery. Returns the name of its folder.
pub fn get(id: &str) -> Result<String, String> {
    let e = gallery()?.into_iter().find(|e| e.id == id).ok_or_else(|| tr!("“{0}” is not in the gallery", id))?;
    if wallpapers().join(&e.id).exists() {
        return Ok(e.id);
    }
    share::receive(Some(&e.id), |dir| {
        for name in e.files.iter().map(String::as_str).chain(["wallpaper.toml"]) {
            let to = dir.join(name);
            fs::create_dir_all(to.parent().unwrap_or(dir)).map_err(|e| e.to_string())?;
            fs::write(&to, fetch(&format!("{}/{name}", e.id))?).map_err(|e| format!("{name}: {e}"))?;
        }
        share::check(dir)
    })
}

fn version(text: &str) -> Option<[u32; 3]> {
    let numbers: Vec<u32> = text.trim().trim_start_matches('v').split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    numbers.try_into().ok()
}

/// The address `releases/latest` sends to ends with the version.
fn latest(headers: &str) -> Option<[u32; 3]> {
    let line = headers.lines().find(|l| l.to_lowercase().starts_with("location:"))?;
    version(line.rsplit('/').next()?)
}

/// The newest version, if this one is older. It asks at most once a day.
pub fn newer() -> Option<String> {
    let file = cache().join("latest");
    let asked = fs::metadata(&file).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e < DAY));
    if !asked {
        let headers = curl(&["-I"], &format!("{HOME}/releases/latest")).ok()?;
        let [a, b, c] = latest(&String::from_utf8_lossy(&headers))?;
        write_file(&file, &format!("{a}.{b}.{c}")).ok()?;
    }
    let last = fs::read_to_string(file).ok()?;
    (version(&last)? > version(env!("CARGO_PKG_VERSION"))?).then_some(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, path::Path};

    #[test]
    fn knows_what_is_newer() {
        assert!(version("v0.10.0") > version("0.9.12") && version("1.0.0") > version("0.99.99"));
        assert_eq!([version("0.3"), version("v0.3.0-beta"), version(""), version("1.2.3.4")], [None; 4]);
        assert_eq!(latest("HTTP/2 302\r\nserver: x\r\nLocation: https://github.com/Vasitos/vitral/releases/tag/v0.4.1\r\n"), Some([0, 4, 1]));
        assert_eq!(latest("HTTP/2 302\r\nlocation: https://github.com/Vasitos/vitral/releases\r\n"), None);
    }

    #[test]
    fn a_bad_index_cannot_leave_its_folder() {
        let one = |id: &str, file: &str| format!("[[wallpaper]]\nid = '{id}'\nname = ''\ndescription = ''\nauthor = ''\nlicense = ''\nfiles = ['{file}']\n");
        let all = [one("good", "a/b.glsl"), one("../up", "a.png"), one("a", "../a.png"), one("b", "/etc/a.png"), one("c", "run.sh")].concat();
        assert_eq!(parse(&all).unwrap().into_iter().map(|e| e.id).collect::<Vec<_>>(), ["good"]);
    }

    /// What anyone sending a wallpaper has to have right.
    #[test]
    fn the_gallery_is_well_described() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("gallery");
        let all = parse(&fs::read_to_string(root.join("index.toml")).unwrap()).unwrap();
        let folders: BTreeSet<_> = fs::read_dir(&root).unwrap().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().into_string().unwrap()).collect();
        assert_eq!(folders, all.iter().map(|e| e.id.clone()).collect(), "gallery/index.toml has to name every folder, with valid files");
        for e in &all {
            let dir = root.join(&e.id);
            assert_eq!(share::check(&dir).unwrap(), e.name, "{}: another name", e.id);
            let named: BTreeSet<_> = share::contents(&dir).unwrap().into_iter().filter(|f| f != "wallpaper.toml").collect();
            assert_eq!(named, e.files.iter().cloned().collect(), "{}: other files", e.id);
            assert!(!e.author.is_empty() && !e.license.is_empty(), "{}: say who made it and its license", e.id);
            assert!((10..=120).contains(&e.description.chars().count()), "{}: the description has to be short", e.id);
            let picture = image::open(dir.join("preview.jpg")).unwrap_or_else(|x| panic!("{}/preview.jpg: {x}", e.id));
            assert_eq!([picture.width(), picture.height()], [640, 360], "{}: preview.jpg", e.id);
            for f in e.files.iter().filter(|f| f.ends_with(".glsl")) {
                crate::effect::params(&fs::read_to_string(dir.join(f)).unwrap()).unwrap();
            }
        }
    }
}
