//! The panel on Windows: the registry, the system dialogs and the recycle bin.
use super::{Desktop, Dialogs, Order, Service, State};
use crate::system;
use std::{env, fs, mem::size_of, os::windows::ffi::OsStrExt, path::{Path, PathBuf}, process::Command, ptr::{null, null_mut}};
use vitral::{
    config::Status,
    platform::os::{self, Turn, number, wide},
    tr,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, FILETIME},
    System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW},
        Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
    UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW, SHFileOperationW},
};

pub struct Os;

/// The programs Windows opens when the person's session starts.
const AUTOSTART: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Processor time in nanoseconds and memory in bytes.
fn usage(pid: u32) -> Option<(u64, u64)> {
    // SAFETY: everything points to our own memory, and what is opened gets closed.
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let [mut a, mut b, mut kernel, mut user] = [FILETIME::default(); 4];
        let mut memory = PROCESS_MEMORY_COUNTERS::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let ok = GetProcessTimes(p, &mut a, &mut b, &mut kernel, &mut user) != 0 && GetProcessMemoryInfo(p, &mut memory, size) != 0;
        CloseHandle(p);
        // Windows counts time in units of 100 nanoseconds.
        ok.then_some(((number(kernel) + number(user)) * 100, memory.WorkingSetSize as u64))
    }
}

impl Service for Os {
    const MEMORY_LIMIT: f32 = 1024.;
    const NAME: &str = "Windows";

    fn order(order: Order) -> Result<(), String> {
        let (key, name) = (wide(AUTOSTART), wide("Vitral"));
        // SAFETY: zero-terminated texts that live during the call.
        let code = match order {
            Order::Start if Turn::other(false) => return Ok(()),
            Order::Start => {
                let engine = system::engine();
                return vitral::no_console(&mut Command::new(&engine)).spawn().map(drop).map_err(|e| format!("{}: {e}", engine.display()));
            }
            Order::Stop => {
                Turn::other(true);
                return Ok(());
            }
            // The panel opens it, because the engine alone would show a black window.
            Order::Enable => {
                let me = env::current_exe().map_err(|e| e.to_string())?;
                let line = wide(&format!("\"{}\" --background", me.display()));
                unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, line.as_ptr().cast(), line.len() as u32 * 2) }
            }
            Order::Disable => match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) } {
                ERROR_FILE_NOT_FOUND => 0,
                code => code,
            },
        };
        if code == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(code as i32).to_string()) }
    }

    fn state() -> Result<State, String> {
        let (key, name) = (wide(AUTOSTART), wide("Vitral"));
        let at_login = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) } == 0;
        let running = Turn::other(false);
        let (cpu_ns, memory) = running.then(|| usage(Status::load().pid)).flatten().unzip();
        Ok(State { running, at_login, cpu_ns, memory })
    }

    fn alive(pid: u32) -> bool {
        os::alive(pid)
    }

    /// On Windows an open program cannot be replaced.
    fn newer_version() -> Option<PathBuf> {
        None
    }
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
        // The list ends with one extra zero.
        let from: Vec<u16> = dir.as_os_str().encode_wide().chain([0, 0]).collect();
        let flags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as u16;
        // SAFETY: `from` lives during the call; the rest being zero means "nothing".
        let code = unsafe {
            let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: from.as_ptr(), pTo: null(), fFlags: flags, ..std::mem::zeroed() };
            SHFileOperationW(&mut op)
        };
        if code == 0 { Ok(()) } else { Err(tr!("Windows could not move the wallpaper to the recycle bin ({0})", code)) }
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
