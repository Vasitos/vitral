//! Everything the engine needs from the operating system.
//!
//! The traits are the contract and `Os` is the only implementation compiled: `linux/` or `windows/`. The rest of the
//! code talks to `Os` and never asks which system it runs on, so a change for one system stays inside its folder.
//! To support another system, write another folder with these same traits.
#[cfg_attr(unix, path = "linux/mod.rs")]
#[cfg_attr(windows, path = "windows/mod.rs")]
pub mod os;

pub use os::Os;

use crate::{audio::Ear, config::Config, gfx::Gfx};
use std::{path::PathBuf, process::Command, sync::Arc};

pub type Res<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Copy)]
pub enum Place {
    Config,
    /// What can be made again.
    Cache,
    Data,
}

/// What the icon next to the clock asks for.
#[derive(Clone, Copy)]
pub enum Order {
    /// Show the panel, or bring it to the front if it is already open.
    Open,
    Quit,
}

pub trait Files {
    /// Where programs keep this kind of file, without Vitral's own folder.
    fn home(place: Place) -> PathBuf;
    /// For small files that are gone when the session ends.
    fn runtime() -> Option<PathBuf>;
    /// The folder with the `wallpapers` and `pieces` that were installed with the program.
    fn bundled() -> Option<PathBuf>;
}

pub trait Locale {
    /// Such as `es_CO` or `es-CO`. People can choose apart the language of `dates`.
    fn language(dates: bool) -> String;
}

pub trait Processes {
    /// Keeps a console program from opening a window of its own.
    fn quiet(cmd: &mut Command);
    /// From here on this process cannot use more memory than this.
    fn limit_memory(bytes: u64) -> Result<(), String>;
}

pub trait Load {
    /// The library of the NVIDIA driver.
    const NVML: &str;
    /// What it has to remember between two looks.
    type Cpu: Default;
    /// Use of the processor since the last look, in percent.
    fn cpu(last: &mut Self::Cpu) -> Option<f32>;
    /// A file with how busy the graphics card is, in percent.
    fn gpu_file() -> Option<PathBuf>;
}

pub trait Sound {
    /// Gives `ear` what the computer is playing until it stops listening. The error is why it could not go on.
    fn capture(ear: &Arc<Ear>) -> Result<(), String>;
}

pub trait Screen {
    /// Shows the wallpaper on the desktop, until asked to quit.
    fn run(config: Config) -> Res<()>;
    /// Draws without opening windows.
    fn offscreen<T>(draw: impl FnOnce(&mut Gfx) -> Result<T, String>) -> Res<T>;
}

/// These run on every system: whatever they check holds on all of them.
#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    #[test]
    fn every_system_keeps_the_contract() {
        for place in [Place::Config, Place::Cache, Place::Data] {
            assert!(Os::home(place).is_absolute());
        }
        let mut last = Default::default();
        Os::cpu(&mut last);
        std::thread::sleep(std::time::Duration::from_millis(250));
        assert!(Os::cpu(&mut last).is_some_and(|p| (0. ..=100.).contains(&p)));
    }

    /// Only what talks to the graphics card or to the windows of the system can skip the checks of the compiler.
    #[test]
    fn unsafe_code_stays_where_it_is_needed() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut all = Vec::new();
        sources(&root.join("src"), &mut all);
        sources(&root.join("panel/src"), &mut all);
        let needed = ["src/gfx.rs", "src/platform/linux/window.rs", "src/platform/windows/window.rs", "src/platform/windows/limits.rs"].map(|f| root.join(f));
        // Written like this so it does not find itself.
        let word = ["un", "safe "].concat();
        all.retain(|f| !needed.contains(f) && fs::read_to_string(f).unwrap().lines().any(|l| l.contains(&word) && !l.trim_start().starts_with("//")));
        assert!(all.is_empty(), "{all:?}");
    }

    fn sources(dir: &Path, all: &mut Vec<PathBuf>) {
        for e in fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
            if e.is_dir() {
                sources(&e, all);
            } else if e.extension().is_some_and(|x| x == "rs") {
                all.push(e);
            }
        }
    }

    #[test]
    fn only_this_folder_knows_the_system() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut all = Vec::new();
        sources(&root.join("src"), &mut all);
        sources(&root.join("panel/src"), &mut all);
        let mut bad = Vec::new();
        for f in all.iter().filter(|f| !f.components().any(|c| c.as_os_str() == "platform")) {
            for (n, line) in fs::read_to_string(f).unwrap().lines().enumerate() {
                // This one can only go at the start of the program.
                let allowed = line.starts_with("#![cfg_attr(windows, windows_subsystem");
                let words = ["(windows", "(unix", "target_os", "windows_sys", "wayland_client", "std::os::", "libc::", "rustix::"];
                if !allowed && words.iter().any(|w| line.contains(w)) {
                    bad.push(format!("{}:{}: {}", f.display(), n + 1, line.trim()));
                }
            }
        }
        assert!(bad.is_empty(), "move this to a `platform` folder:\n{}", bad.join("\n"));
    }

    /// The compiler only checks the system it runs on. This finds what is missing for the other ones.
    #[test]
    fn every_system_has_every_function() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let read = |f: &Path| fs::read_to_string(f).unwrap().replace("\r\n", "\n");
        let engine = ["src/platform/linux/mod.rs", "src/platform/windows/mod.rs"];
        let panel = ["panel/src/platform/linux.rs", "panel/src/platform/windows.rs"];
        let mut seen = 0;
        for (contract, systems) in [("src/platform/mod.rs", engine), ("panel/src/platform/mod.rs", panel)] {
            let contract = read(&root.join(contract));
            let traits = contract.split("\npub trait ").skip(1).map(|t| t.split("\n}").next().unwrap());
            for (body, system) in traits.flat_map(|t| systems.map(|s| (t, s))) {
                let name = body.split(' ').next().unwrap();
                let code = read(&root.join(system));
                let code = code.split(&format!("\nimpl {name} for Os {{")).nth(1).unwrap_or_else(|| panic!("{system}: no `impl {name} for Os`"));
                let code = code.split("\n}").next().unwrap();
                for item in body.lines().map(str::trim).filter(|l| l.starts_with("fn ") || l.starts_with("const ")) {
                    seen += 1;
                    assert!(code.contains(item.trim_end_matches(';')), "{system}: `{name}` needs `{item}`");
                }
            }
        }
        assert!(seen > 30, "{seen}");
    }
}
