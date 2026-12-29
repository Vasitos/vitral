//! Linux: Wayland, PipeWire and systemd.
mod covered;
mod icons;
mod menu;
mod native;
mod sound;
mod tray;
#[allow(unsafe_code)] // EGL takes the pointers of Wayland.
mod window;

use super::{Files, Load, Locale, Place, Processes, Res, Screen, Sound};
use crate::{audio::Ear, config::Config, gfx::Gfx};
use std::{env, fs::{self, File}, io::{BufRead, BufReader}, path::PathBuf, process::Command, sync::Arc};

pub struct Os;

fn is_desktop(name: &str) -> bool {
    env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains(name))
}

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
}

impl Load for Os {
    const NVML: &str = "libnvidia-ml.so.1";

    /// Total and idle time.
    type Cpu = Option<(u64, u64)>;

    fn cpu(last: &mut Self::Cpu) -> Option<f32> {
        // Only the first line is needed, and with many cores the file is long.
        let mut line = String::new();
        BufReader::with_capacity(256, File::open("/proc/stat").ok()?).read_line(&mut line).ok()?;
        let now = parse_stat(&line);
        let ((total, idle), (total_now, idle_now)) = std::mem::replace(last, now).zip(now)?;
        let passed = total_now.checked_sub(total).filter(|t| *t > 0)? as f32;
        Some((1. - idle_now.saturating_sub(idle) as f32 / passed).clamp(0., 1.) * 100.)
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
