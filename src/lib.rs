//! The engine. The panel uses it so the editor's preview is identical to the wallpaper.
// Allowed only in the few modules that talk to the graphics card and the windows of the system.
#![deny(unsafe_code)]
#[macro_use]
pub mod i18n;
pub mod install;
pub mod asset;
pub mod audio;
pub mod legacy;
pub mod kde;
pub mod load;
pub mod share;
mod race;
pub mod config;
pub mod effect;
#[allow(unsafe_code)] // OpenGL has no other way.
pub mod gfx;
pub mod import;
pub mod online;
pub mod platform;
pub mod bundled;
pub mod scene;
pub mod stage;
pub mod turn;
pub mod video;

use platform::{Os, Processes};
use std::{env, path::PathBuf, process::Command, thread};

/// Keeps a console program from opening a window of its own.
pub fn no_console(cmd: &mut Command) -> &mut Command {
    Os::quiet(cmd);
    cmd
}

/// The program with the window: next to this one, or in the `bin` beside the `lib` where Linux keeps the engine.
pub fn panel() -> PathBuf {
    let name = format!("vitral-panel{}", env::consts::EXE_SUFFIX);
    let me = env::current_exe().unwrap_or_default();
    let mut places = me.ancestors().skip(1).flat_map(|d| [d.join(&name), d.join("bin").join(&name)]);
    places.find(|p| p.is_file()).unwrap_or_else(|| name.clone().into())
}

/// Starts a program without waiting for it or leaving zombie processes.
pub fn spawn(cmd: &mut Command) {
    match no_console(cmd).spawn() {
        Ok(mut child) => drop(thread::spawn(move || child.wait())),
        Err(e) => eprintln!("vitral: {:?}: {e}", cmd.get_program()),
    }
}
