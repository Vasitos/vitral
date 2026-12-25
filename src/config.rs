//! Settings shared by the engine and the panel.
use crate::{bundled, i18n, legacy::{self, manifest_file, read_manifest}, platform::{Files, Os, Place}};
use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::{Path, PathBuf}};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    /// Empty for the system's.
    pub language: String,
    #[serde(alias = "fondo")]
    pub wallpaper: String,
    #[serde(alias = "iconos")]
    pub icons: bool,
    /// Frames per second, at most.
    pub fps: u32,
    /// 1 is normal; less darkens the wallpaper.
    #[serde(alias = "brillo")]
    pub brightness: f32,
    /// When off nothing is listened to: `pw-record` is not even started.
    #[serde(alias = "musica")]
    pub music: bool,
    #[serde(alias = "clics")]
    pub clicks: bool,
    /// With a fullscreen game it pauses on every monitor.
    #[serde(alias = "pausar_en_juegos")]
    pub pause_in_games: bool,
    /// Pauses when the processor or the graphics card goes over its limit, in percent.
    #[serde(alias = "pausar_con_carga")]
    pub pause_on_load: bool,
    #[serde(alias = "limite_cpu")]
    pub cpu_limit: u32,
    #[serde(alias = "limite_gpu")]
    pub gpu_limit: u32,
    #[serde(alias = "monitores_apagados")]
    pub disabled_monitors: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            language: String::new(),
            // One that needs nothing extra: it is the first thing anyone installing Vitral sees.
            wallpaper: "lake".into(),
            icons: true,
            fps: 30,
            brightness: 1.,
            music: true,
            clicks: true,
            pause_in_games: true,
            pause_on_load: true,
            cpu_limit: 85,
            gpu_limit: 85,
            disabled_monitors: Vec::new(),
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let file = config_file();
        match fs::read_to_string(&file) {
            Ok(text) => Self::parse(&text).map_err(|e| format!("{}:\n{e}", file.display())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", file.display())),
        }
    }

    fn parse(text: &str) -> Result<Self, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        if let Some(new) = legacy::wallpaper_id(&c.wallpaper) {
            c.wallpaper = new.into();
        }
        c.fps = c.fps.clamp(5, 60);
        c.cpu_limit = c.cpu_limit.clamp(20, 100);
        c.gpu_limit = c.gpu_limit.clamp(20, 100);
        c.brightness = if c.brightness.is_finite() { c.brightness.clamp(0.2, 1.) } else { 1. };
        Ok(c)
    }

    /// Writes to the side and renames: the engine never reads a half-written file.
    pub fn save(&self) -> Result<(), String> {
        write_file(&config_file(), &toml::to_string(self).map_err(|e| e.to_string())?)
    }
}

/// Writes next to it and then renames: if something fails, what was there stays intact.
pub fn write_file(file: &Path, text: &str) -> Result<(), String> {
    let temp = file.with_file_name(format!(".{}.new", file.file_name().unwrap_or_default().to_string_lossy()));
    fs::create_dir_all(file.parent().unwrap_or(Path::new("/")))
        .and_then(|_| fs::write(&temp, text))
        .and_then(|_| fs::rename(&temp, file))
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// The variable wins on every system: tests and portable copies use it.
fn folder(var: &str, place: Place) -> PathBuf {
    env::var_os(var).filter(|v| !v.is_empty()).map_or_else(|| Os::home(place), PathBuf::from).join("vitral")
}

pub fn config_file() -> PathBuf {
    folder("XDG_CONFIG_HOME", Place::Config).join("config.toml")
}

/// What the engine tells the panel. It lives in memory and is gone when the session ends.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Status {
    pub cpu: Option<u32>,
    pub gpu: Option<u32>,
    /// Why it is paused: `game`, `cpu`, `gpu`, or nothing.
    pub pause: Option<String>,
    /// Who wrote it: on Windows the panel uses this to measure what the engine consumes.
    pub pid: u32,
}

impl Status {
    fn file() -> Option<PathBuf> {
        Some(Os::runtime()?.join("vitral.status"))
    }

    pub fn load() -> Self {
        Self::file().and_then(|f| fs::read_to_string(f).ok()).and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    /// If it fails, the panel just lacks the detail.
    pub fn save(&self) {
        if let (Some(f), Ok(text)) = (Self::file(), toml::to_string(self)) {
            let _ = fs::write(f, text);
        }
    }
}

pub fn cache() -> PathBuf {
    folder("XDG_CACHE_HOME", Place::Cache)
}

pub fn wallpapers() -> PathBuf {
    folder("XDG_DATA_HOME", Place::Data).join("wallpapers")
}

/// Ready-made parts to add from the editor. Each one is a wallpaper like any other.
pub fn pieces() -> PathBuf {
    folder("XDG_DATA_HOME", Place::Data).join("pieces")
}

pub fn is_path(name: &str) -> bool {
    name.contains(std::path::is_separator)
}

/// An installed name, or the path of a folder.
pub fn wallpaper_dir(name: &str) -> Result<PathBuf, String> {
    let dir = if is_path(name) { PathBuf::from(name) } else { wallpapers().join(name) };
    if manifest_file(&dir).exists() { Ok(dir) } else { Err(tr!("wallpaper “{0}” not found ({1})", name, dir.display())) }
}

/// Installed wallpapers: folder and visible name, in order.
pub fn list() -> Vec<(String, String)> {
    let entry = |e: fs::DirEntry| {
        let id = e.file_name().into_string().ok().filter(|n| !n.starts_with('.'))?;
        if !manifest_file(&e.path()).exists() {
            return None;
        }
        let name = read_manifest(&e.path()).ok().and_then(|t| t.get("name")?.as_str().map(String::from)).unwrap_or(id.clone());
        let name = if bundled::marked(&e.path()) { i18n::tr(&name).into() } else { name };
        Some((id, name))
    };
    let mut all: Vec<_> = fs::read_dir(wallpapers()).into_iter().flatten().flatten().filter_map(entry).collect();
    all.sort_by_key(|(_, name)| name.to_lowercase());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_old_files_and_fixes_absurd_values() {
        let c = Config::parse("fondo = \"x\"\niconos = false").unwrap();
        assert_eq!((c.wallpaper.as_str(), c.icons, c.fps, c.music), ("x", false, 30, true));
        let c = Config::parse("brillo = 0.5\nmusica = false\nclics = false\npausar_en_juegos = false\npausar_con_carga = false\nlimite_cpu = 40\nlimite_gpu = 50\nmonitores_apagados = [\"DP-3\"]").unwrap();
        assert_eq!((c.brightness, c.music, c.clicks, c.pause_in_games, c.pause_on_load, c.cpu_limit, c.gpu_limit, c.disabled_monitors.len()), (0.5, false, false, false, false, 40, 50, 1));
        let c = Config::parse("fps = 9000\nbrightness = nan").unwrap();
        assert_eq!((c.fps, c.brightness), (60, 1.));
        assert!(Config::parse("fps = \"a lot\"").is_err());
        let c = Config { brightness: 0.5, disabled_monitors: vec!["DP-3".into()], ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).unwrap(), c);
    }
}
