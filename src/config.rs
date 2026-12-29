//! Settings shared by the engine and the panel.
use crate::{bundled, i18n, legacy::{self, manifest_file, read_manifest}, platform::{Files, Os, Place}};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, env, fs, io, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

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
    /// How many of the screen's pixels are drawn, in percent of each side.
    pub detail: u32,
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
    /// Whether the wallpaper changes by itself.
    pub change: Change,
    /// Minutes each one lasts.
    pub change_every: u32,
    /// The ones that take turns; empty for all of them.
    pub playlist: Vec<String>,
    /// Monitors with a wallpaper of their own, which never changes by itself.
    pub monitor_wallpapers: BTreeMap<String, String>,
    pub schedule: Vec<Slot>,
    /// The panel asks GitHub, once a day, whether there is a new version.
    pub updates: bool,
    /// An icon next to the clock while the wallpaper is on.
    pub tray: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Change {
    #[default]
    Never,
    /// Every `change_every` minutes.
    Turns,
    /// By the time of day.
    Schedule,
}

/// From this time until the next slot.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Slot {
    /// `07:30`
    pub from: String,
    pub wallpaper: String,
}

/// Minutes since midnight.
pub fn minutes(time: &str) -> Option<u32> {
    let (h, m) = time.split_once(':')?;
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

impl Default for Config {
    fn default() -> Self {
        Config {
            language: String::new(),
            // One that needs nothing extra: it is the first thing anyone installing Vitral sees.
            wallpaper: "moonlit-pier".into(),
            icons: true,
            fps: 30,
            detail: 100,
            brightness: 1.,
            music: true,
            clicks: true,
            pause_in_games: true,
            pause_on_load: true,
            cpu_limit: 85,
            gpu_limit: 85,
            disabled_monitors: Vec::new(),
            change: Change::Never,
            change_every: 30,
            playlist: Vec::new(),
            monitor_wallpapers: BTreeMap::new(),
            schedule: Vec::new(),
            updates: true,
            tray: true,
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
        c.detail = c.detail.clamp(25, 100);
        c.cpu_limit = c.cpu_limit.clamp(20, 100);
        c.gpu_limit = c.gpu_limit.clamp(20, 100);
        c.brightness = if c.brightness.is_finite() { c.brightness.clamp(0.2, 1.) } else { 1. };
        c.change_every = c.change_every.clamp(1, 1440);
        if let Some(bad) = c.schedule.iter().find(|s| minutes(&s.from).is_none()) {
            return Err(tr!("“{0}” is not a time like 07:30", bad.from));
        }
        Ok(c)
    }

    /// What this monitor has to show right now.
    pub fn wallpaper_on(&self, monitor: &str) -> String {
        let clock = minutes(&i18n::date("%H:%M")).unwrap_or(0);
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 60);
        self.pick(monitor, clock, since, installed)
    }

    /// It only depends on the clock: after a restart it goes on where it was, and there is nothing to save.
    fn pick(&self, monitor: &str, clock: u32, since: u64, installed: impl Fn() -> Vec<String>) -> String {
        let own = || self.monitor_wallpapers.get(monitor).cloned();
        let turn = || {
            let all = if self.playlist.is_empty() { installed() } else { self.playlist.clone() };
            let n = since / self.change_every as u64;
            (!all.is_empty()).then(|| all[(n % all.len() as u64) as usize].clone())
        };
        let slot = || {
            // Before the first one of the day, the last one of yesterday goes on.
            let key = |s: &&Slot| minutes(&s.from).map(|from| (from <= clock, from));
            self.schedule.iter().max_by_key(key).map(|s| s.wallpaper.clone())
        };
        let by_itself = || match self.change {
            Change::Never => None,
            Change::Turns => turn(),
            Change::Schedule => slot(),
        };
        own().or_else(by_itself).unwrap_or_else(|| self.wallpaper.clone())
    }

    /// The person chose this one for a monitor, or for all of them: it stays until they choose again.
    pub fn choose(&mut self, id: String, monitor: Option<&str>) {
        match monitor {
            Some(m) => drop(self.monitor_wallpapers.insert(m.into(), id)),
            None => {
                self.monitor_wallpapers.clear();
                (self.wallpaper, self.change) = (id, Change::Never);
            }
        }
    }

    /// It was deleted: nothing may name it any more.
    pub fn forget(&mut self, id: &str) {
        self.playlist.retain(|w| w != id);
        self.schedule.retain(|s| s.wallpaper != id);
        self.monitor_wallpapers.retain(|_, w| w != id);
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

/// The folders of the installed wallpapers.
fn installed() -> Vec<String> {
    let all = fs::read_dir(wallpapers()).into_iter().flatten().flatten();
    let mut all: Vec<_> = all.filter(|e| manifest_file(&e.path()).exists()).filter_map(|e| e.file_name().into_string().ok()).filter(|n| !n.starts_with('.')).collect();
    all.sort();
    all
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
        let c = Config::parse("fps = 9000\ndetail = 0\nbrightness = nan").unwrap();
        assert_eq!((c.fps, c.detail, c.brightness), (60, 25, 1.));
        assert!(Config::parse("fps = \"a lot\"").is_err());
        assert!(Config::parse("schedule = [{ from = \"25:00\", wallpaper = \"x\" }]").is_err());
        let c = Config { brightness: 0.5, disabled_monitors: vec!["DP-3".into()], change: Change::Schedule, schedule: vec![Slot { from: "07:30".into(), wallpaper: "x".into() }],
            monitor_wallpapers: [("DP-3".to_string(), "y".to_string())].into(), ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).unwrap(), c);
    }

    #[test]
    fn each_monitor_at_each_time() {
        let slot = |from: &str, wallpaper: &str| Slot { from: from.into(), wallpaper: wallpaper.into() };
        let mut c = Config { schedule: vec![slot("20:00", "night"), slot("07:30", "day")], monitor_wallpapers: [("B".into(), "own".into())].into(), ..Default::default() };
        let pick = |c: &Config, m: &str, clock: &str, since| c.pick(m, minutes(clock).unwrap(), since, || vec!["x".into(), "y".into()]);
        assert_eq!(pick(&c, "A", "12:00", 0), "moonlit-pier");
        c.change = Change::Schedule;
        for (time, id) in [("00:00", "night"), ("07:29", "night"), ("07:30", "day"), ("19:59", "day"), ("20:00", "night"), ("23:59", "night")] {
            assert_eq!(pick(&c, "A", time, 0), id, "{time}");
        }
        assert_eq!(pick(&c, "B", "12:00", 0), "own");
        (c.change, c.change_every) = (Change::Turns, 10);
        assert_eq!([0, 9, 10, 20].map(|since| pick(&c, "A", "12:00", since)), ["x", "x", "y", "x"]);
        c.playlist = vec!["z".into()];
        assert_eq!(pick(&c, "A", "12:00", 10), "z");
        ["night", "z", "own"].iter().for_each(|id| c.forget(id));
        assert_eq!((c.schedule.len(), c.playlist.len(), c.monitor_wallpapers.len()), (1, 0, 0));
        c.choose("lake".into(), Some("B"));
        assert_eq!((c.change, pick(&c, "B", "12:00", 0).as_str()), (Change::Turns, "lake"));
        c.choose("city".into(), None);
        assert_eq!((c.change, pick(&c, "B", "12:00", 0).as_str()), (Change::Never, "city"));
    }
}
