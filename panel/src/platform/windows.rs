//! The panel on Windows: the registry, the system dialogs and the recycle bin.
use super::{Desktop, Dialogs, Order, Service, State};
use crate::system;
use std::{env, fs, path::{Path, PathBuf}, process::Command};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use vitral::{config::Status, platform::os, tr, turn::Turn};
use windows_registry::CURRENT_USER;

pub struct Os;

/// The programs Windows opens when the person's session starts.
const AUTOSTART: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Processor time in nanoseconds and memory in bytes, if it is still open.
fn usage(pid: u32) -> Option<(u64, u64)> {
    let (mut system, pid) = (System::new().ok()?, Pid::from_u32(pid));
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing().with_cpu().with_memory());
    system.process(pid).map(|p| (p.accumulated_cpu_time() * 1_000_000, p.memory()))
}

impl Service for Os {
    const MEMORY_LIMIT: f32 = 1024.;
    const NAME: &str = "Windows";

    fn order(order: Order) -> Result<(), String> {
        match order {
            Order::Start if Turn::taken() => Ok(()),
            Order::Start => {
                let engine = system::engine();
                vitral::no_console(&mut Command::new(&engine)).spawn().map(drop).map_err(|e| format!("{}: {e}", engine.display()))
            }
            Order::Stop => Turn::stop(),
            // The panel opens it, because the engine alone would show a black window.
            Order::Enable => {
                let me = env::current_exe().map_err(|e| e.to_string())?;
                let line = format!("\"{}\" --background", me.display());
                CURRENT_USER.create(AUTOSTART).and_then(|k| k.set_string("Vitral", line)).map_err(|e| e.to_string())
            }
            Order::Disable if !at_login() => Ok(()),
            Order::Disable => CURRENT_USER.create(AUTOSTART).and_then(|k| k.remove_value("Vitral")).map_err(|e| e.to_string()),
        }
    }

    fn state() -> Result<State, String> {
        let running = Turn::taken();
        let (cpu_ns, memory) = running.then(|| usage(Status::load().pid)).flatten().unzip();
        Ok(State { running, at_login: at_login(), cpu_ns, memory })
    }

    fn alive(pid: u32) -> bool {
        usage(pid).is_some()
    }

    /// On Windows an open program cannot be replaced.
    fn newer_version() -> Option<PathBuf> {
        None
    }
}

fn at_login() -> bool {
    CURRENT_USER.open(AUTOSTART).and_then(|k| k.get_string("Vitral")).is_ok()
}

impl Dialogs for Os {
    fn choose_file(title: &str, types: &str) -> Result<Option<String>, String> {
        let kinds: Vec<_> = types.split(' ').map(|t| t.trim_start_matches("*.")).collect();
        let file = rfd::FileDialog::new().set_title(title).add_filter(tr!("Wallpapers and images"), &kinds).pick_file();
        Ok(file.map(|f| f.to_string_lossy().into_owned()))
    }

    fn choose_target(title: &str, name: &str) -> Result<Option<String>, String> {
        let file = rfd::FileDialog::new().set_title(title).set_file_name(name).add_filter(tr!("Vitral wallpaper"), &["vitral"]).save_file();
        Ok(file.map(|f| f.to_string_lossy().into_owned()))
    }
}

impl Desktop for Os {
    const DRAWS_ICONS: bool = false;

    fn without_vitral() -> &'static str {
        tr!("Showing the Windows wallpaper")
    }

    fn monitors() -> Vec<(String, String)> {
        os::monitors().into_iter().map(|(n, r)| (n, format!("{} × {}", r.right - r.left, r.bottom - r.top))).collect()
    }

    fn throw(dir: &Path) -> Result<(), String> {
        trash::delete(dir).map_err(|e| tr!("Windows could not move the wallpaper to the recycle bin ({0})", e))
    }

    fn open_folder(dir: &Path) {
        vitral::spawn(Command::new("explorer").arg(dir));
    }

    fn font(family: &str, bold: bool) -> Option<Vec<u8>> {
        // Here it is always the one Windows uses.
        let _ = family;
        let dir = PathBuf::from(env::var_os("WINDIR")?).join("Fonts");
        fs::read(dir.join(if bold { "segoeuib.ttf" } else { "segoeui.ttf" })).ok()
    }
}
