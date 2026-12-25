//! Everything the panel needs from the operating system. It works like `platform` in the engine: the traits are the
//! contract, and `Os` is the implementation of the system it runs on. None of this runs on the window's thread.
#[cfg_attr(unix, path = "linux.rs")]
#[cfg_attr(windows, path = "windows.rs")]
mod os;

pub use os::Os;

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug)]
pub enum Order {
    Start,
    Stop,
    /// Start with the session.
    Enable,
    Disable,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct State {
    pub running: bool,
    pub at_login: bool,
    pub cpu_ns: Option<u64>,
    pub memory: Option<u64>,
}

/// The wallpaper, which goes on when the panel is closed.
pub trait Service {
    /// What the engine may use at most, in MB.
    const MEMORY_LIMIT: f32;
    /// Who enforces it.
    const NAME: &str;
    fn order(order: Order) -> Result<(), String>;
    fn state() -> Result<State, String>;
    /// Whether the program with that number is still open.
    fn alive(pid: u32) -> bool;
    /// If this program was replaced while open, the path of the new one.
    fn newer_version() -> Option<PathBuf>;
}

/// `None` when the person closes them without choosing.
pub trait Dialogs {
    /// `types` looks like `*.png *.jpg`.
    fn choose_file(title: &str, types: &str) -> Result<Option<String>, String>;
    /// Asks where to save a file.
    fn choose_target(title: &str, name: &str) -> Result<Option<String>, String>;
}

pub trait Desktop {
    /// Whether the wallpaper has to draw the icons, because it covers them.
    const DRAWS_ICONS: bool;
    /// What is seen while Vitral is off.
    fn without_vitral() -> &'static str;
    /// Connected monitors: name for the settings (DP-2) and description.
    fn monitors() -> Vec<(String, String)>;
    /// Moves a folder to the trash.
    fn throw(dir: &Path) -> Result<(), String>;
    fn open_folder(dir: &Path);
    /// The font of the interface, regular or bold.
    fn font(family: &str, bold: bool) -> Option<Vec<u8>>;
}

/// These run on every system: whatever they check holds on all of them.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_system_keeps_the_contract() {
        assert!(Os::alive(std::process::id()) && !Os::alive(u32::MAX - 8));
        assert!(Os::font("Noto Sans", false).is_none_or(|f| f.len() > 1000));
        assert!(Os::monitors().iter().all(|(name, _)| !name.is_empty()));
        assert!(!Os::without_vitral().is_empty() && Os::MEMORY_LIMIT > 0.);
        assert_eq!(Os::newer_version(), None);
        let missing = std::env::temp_dir().join(format!("vitral-nothing-{}", std::process::id()));
        assert!(Os::throw(&missing).is_err(), "an error must be told");
    }
}
