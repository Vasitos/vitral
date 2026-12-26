//! Windows: the desktop behind the icons, WASAPI and job objects.
mod sound;
mod system;
mod window;

pub use system::{Turn, alive, number, wide};
pub use window::monitors;

use super::{Files, Load, Locale, Place, Processes, Res, Screen, Sound};
use crate::{audio::Ear, config::Config, gfx::Gfx};
use std::{env, os::windows::process::CommandExt, path::PathBuf, process::Command, sync::Arc};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

pub struct Os;

impl Files for Os {
    fn home(place: Place) -> PathBuf {
        let folder = match place {
            Place::Config | Place::Data => "APPDATA",
            // The part Windows does not carry to other computers.
            Place::Cache => "LOCALAPPDATA",
        };
        PathBuf::from(env::var_os(folder).unwrap_or_default())
    }

    fn runtime() -> Option<PathBuf> {
        Some(env::var_os("XDG_RUNTIME_DIR").map_or_else(env::temp_dir, PathBuf::from))
    }

    /// Next to the program.
    fn bundled() -> Option<PathBuf> {
        Some(env::current_exe().ok()?.parent()?.into())
    }
}

impl Locale for Os {
    fn language(dates: bool) -> String {
        system::language(dates)
    }

    fn date(format: &str) -> String {
        system::date(format)
    }
}

impl Processes for Os {
    fn quiet(cmd: &mut Command) {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    fn limit_memory(bytes: u64) -> Result<(), String> {
        system::limit(bytes, None)
    }

    /// Windows does it by itself.
    fn return_memory() {}
}

impl Load for Os {
    const NVML: &str = "nvml.dll";

    fn cpu_times() -> Option<(u64, u64)> {
        system::cpu_times()
    }

    /// shortcut: only NVIDIA cards are measured here; the others need the performance counters of Windows.
    fn gpu_file() -> Option<PathBuf> {
        None
    }
}

impl Sound for Os {
    fn capture(ear: &Arc<Ear>) -> Result<(), String> {
        sound::capture(ear)
    }
}

impl Screen for Os {
    fn run(config: Config) -> Res<()> {
        window::run(config)
    }

    fn offscreen<T>(draw: impl FnOnce(&mut Gfx) -> Result<T, String>) -> Res<T> {
        window::offscreen(draw)
    }
}
