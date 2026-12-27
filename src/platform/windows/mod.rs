//! Windows: the desktop behind the icons, WASAPI and job objects.
#[allow(unsafe_code)]
mod limits;
mod sound;
mod tray;
#[allow(unsafe_code)] // Everything in Windows is asked through C functions.
mod window;

pub use window::monitors;

use super::{Files, Load, Locale, Place, Processes, Res, Screen, Sound};
use crate::{audio::Ear, config::Config, gfx::Gfx};
use std::{env, os::windows::process::CommandExt, path::PathBuf, process::Command, sync::Arc};
use sysinfo::System;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

pub struct Os;

impl Files for Os {
    fn home(place: Place) -> PathBuf {
        // The portable version keeps everything in this folder, next to the program.
        if let Some(own) = Self::bundled().map(|d| d.join("portable")).filter(|d| d.is_dir()) {
            return own;
        }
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
        // Dates go in the language of Windows too.
        let _ = dates;
        sys_locale::get_locale().unwrap_or_default()
    }
}

impl Processes for Os {
    fn quiet(cmd: &mut Command) {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    fn limit_memory(bytes: u64) -> Result<(), String> {
        limits::limit(bytes, None)
    }
}

impl Load for Os {
    const NVML: &str = "nvml.dll";

    type Cpu = Option<System>;

    fn cpu(last: &mut Self::Cpu) -> Option<f32> {
        if last.is_none() {
            *last = System::new().ok();
        }
        let system = last.as_mut()?;
        system.refresh_cpu_usage();
        Some(system.global_cpu_usage())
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
