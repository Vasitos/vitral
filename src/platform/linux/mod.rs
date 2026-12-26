//! Linux: Wayland, PipeWire and systemd.
mod covered;
mod icons;
mod sound;
mod window;

use super::{Files, Load, Locale, Place, Processes, Res, Screen, Sound};
use crate::{audio::Ear, config::Config, gfx::Gfx};
use std::{env, fs, path::PathBuf, process::Command, sync::Arc};

pub struct Os;

impl Files for Os {
    fn home(place: Place) -> PathBuf {
        let folder = match place {
            Place::Config => ".config",
            Place::Cache => ".cache",
            Place::Data => ".local/share",
        };
        PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(folder)
    }

    fn runtime() -> Option<PathBuf> {
        env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)
    }

    /// The packages leave them there; `install.sh` puts them straight in the person's folder.
    fn bundled() -> Option<PathBuf> {
        env::current_exe().ok()?.ancestors().map(|d| d.join("share/vitral/bundled")).find(|d| d.is_dir())
    }
}

impl Locale for Os {
    fn language(dates: bool) -> String {
        let category = if dates { "LC_TIME" } else { "LC_MESSAGES" };
        ["LC_ALL", category, "LANG"].iter().find_map(|v| env::var(v).ok().filter(|v| !v.is_empty())).unwrap_or_default()
    }

    fn date(format: &str) -> String {
        static LOCALE: std::sync::Once = std::sync::Once::new();
        let Ok(format) = std::ffi::CString::new(format) else { return String::new() };
        let mut buf = [0u8; 512];
        let n = unsafe {
            LOCALE.call_once(|| {
                libc::setlocale(libc::LC_TIME, c"".as_ptr());
            });
            let now = libc::time(std::ptr::null_mut());
            let mut tm = std::mem::zeroed();
            if libc::localtime_r(&now, &mut tm).is_null() {
                return String::new();
            }
            libc::strftime(buf.as_mut_ptr().cast(), buf.len(), format.as_ptr(), &tm)
        };
        String::from_utf8_lossy(&buf[..n]).into_owned()
    }
}

impl Processes for Os {
    /// Here they never open one.
    fn quiet(cmd: &mut Command) {
        let _ = cmd;
    }

    fn limit_memory(bytes: u64) -> Result<(), String> {
        use rustix::process::{DumpableBehavior, Resource, Rlimit, set_dumpable_behavior, setrlimit};
        setrlimit(Resource::Data, Rlimit { current: Some(bytes), maximum: Some(bytes) }).map_err(|e| e.to_string())?;
        // When it is exceeded Rust aborts the program: keep Plasma from reporting it as a Vitral crash.
        set_dumpable_behavior(DumpableBehavior::NotDumpable).map_err(|e| e.to_string())
    }

    fn return_memory() {
        #[cfg(target_env = "gnu")]
        // SAFETY: it only touches memory nobody uses.
        unsafe { libc::malloc_trim(0) };
    }
}

impl Load for Os {
    const NVML: &str = "libnvidia-ml.so.1";

    fn cpu_times() -> Option<(u64, u64)> {
        parse_stat(&fs::read_to_string("/proc/stat").ok()?)
    }

    /// AMD and Intel publish it.
    fn gpu_file() -> Option<PathBuf> {
        let cards = fs::read_dir("/sys/class/drm").ok()?.flatten();
        cards.map(|c| c.path().join("device/gpu_busy_percent")).find(|p| p.exists())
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

fn parse_stat(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().next()?.strip_prefix("cpu ")?;
    // user nice system idle iowait irq softirq steal
    let v: Vec<u64> = line.split_whitespace().take(8).map(|n| n.parse().ok()).collect::<Option<_>>()?;
    Some((v.iter().sum(), v.get(3)? + v.get(4)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_processor_times() {
        assert_eq!(parse_stat("cpu  10 0 10 70 10 0 0 0 0 0\ncpu0 1"), Some((100, 80)));
        assert_eq!(parse_stat("none"), None);
    }
}
