//! The panel on Linux: systemd, kdialog or zenity, and gio.
use super::{Desktop, Dialogs, Order, Service, State};
use crate::system::run;
use std::{env, fs, path::{Path, PathBuf}, process::Command};
use vitral::tr;

pub struct Os;

impl Service for Os {
    const MEMORY_LIMIT: f32 = 512.;
    const NAME: &str = "Linux";

    fn order(order: Order) -> Result<(), String> {
        let action = match order {
            Order::Start => "start",
            Order::Stop => "stop",
            Order::Enable => "enable",
            Order::Disable => "disable",
        };
        // On GNOME the wallpaper only shows with the extension, and packages leave it installed but off.
        if matches!(order, Order::Start) && env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("GNOME")) {
            run("gnome-extensions", &["enable", "vitral@vasitos.github.io"])
                .map_err(|_| tr!("GNOME needs the Vitral extension: turn it on in “Extensions” (GNOME 49 or newer), and log out and back in if it is not there"))?;
        }
        run("systemctl", &["--user", action, "vitral.service"]).map(drop)
    }

    fn state() -> Result<State, String> {
        let fields = "ActiveState,UnitFileState,CPUUsageNSec,MemoryCurrent";
        Ok(parse(&run("systemctl", &["--user", "show", "vitral.service", "-p", fields])?))
    }

    fn alive(pid: u32) -> bool {
        Path::new(&format!("/proc/{pid}")).exists()
    }

    fn newer_version() -> Option<PathBuf> {
        let now = fs::read_link("/proc/self/exe").ok()?;
        let new = PathBuf::from(now.to_str()?.strip_suffix(" (deleted)")?);
        new.exists().then_some(new)
    }
}

impl Dialogs for Os {
    fn choose_file(title: &str, types: &str) -> Result<Option<String>, String> {
        let home = env::var("HOME").unwrap_or_default();
        ask(&["--title", title, "--getopenfilename", &home, types], &["--file-selection", "--title", title, "--file-filter", types])
    }

    fn choose_target(title: &str, name: &str) -> Result<Option<String>, String> {
        let start = PathBuf::from(env::var("HOME").unwrap_or_default()).join(name).to_string_lossy().into_owned();
        ask(
            &["--title", title, "--getsavefilename", &start, "*.vitral"],
            &["--file-selection", "--save", "--confirm-overwrite", "--title", title, "--filename", &start],
        )
    }
}

impl Desktop for Os {
    const DRAWS_ICONS: bool = true;

    fn without_vitral() -> &'static str {
        tr!("Showing the desktop's own wallpaper")
    }

    fn monitors() -> Vec<(String, String)> {
        let one = |e: fs::DirEntry| {
            let read = |f| fs::read_to_string(e.path().join(f)).unwrap_or_default();
            let name = e.file_name().into_string().ok()?;
            let (card, output) = name.split_once('-')?;
            let on = card.starts_with("card") && read("status").trim() == "connected";
            let size = read("modes").lines().next().unwrap_or_default().replace('x', " × ");
            let model = fs::read(e.path().join("edid")).ok().and_then(|b| monitor_model(&b));
            on.then(|| (output.to_string(), model.into_iter().chain([size]).collect::<Vec<_>>().join(", ")))
        };
        let mut all: Vec<_> = fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().filter_map(one).collect();
        all.sort();
        all
    }

    fn throw(dir: &Path) -> Result<(), String> {
        run("gio", &["trash", &dir.to_string_lossy()]).map(drop)
    }

    fn open_folder(dir: &Path) {
        vitral::spawn(Command::new("xdg-open").arg(dir));
    }

    fn font(family: &str, bold: bool) -> Option<Vec<u8>> {
        let pattern = if bold { format!("{family}:bold") } else { family.into() };
        let out = Command::new("fc-match").args(["-f", "%{file}", &pattern]).output().ok()?;
        let file = String::from_utf8(out.stdout).ok()?;
        let known = [".ttf", ".otf"].iter().any(|e| file.ends_with(e));
        fs::read(&file).ok().filter(|_| known)
    }
}

fn parse(text: &str) -> State {
    let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
    // When it is off, systemd answers "[not set]" or the biggest possible number.
    let num = |key| get(key).and_then(|v| v.parse().ok()).filter(|n| *n != u64::MAX);
    State {
        running: matches!(get("ActiveState"), Some("active" | "activating" | "reloading")),
        at_login: get("UnitFileState") == Some("enabled"),
        cpu_ns: num("CPUUsageNSec"),
        memory: num("MemoryCurrent"),
    }
}

/// The model the monitor declares in its EDID.
fn monitor_model(edid: &[u8]) -> Option<String> {
    let block = edid.get(54..126)?.chunks(18).find(|b| b.starts_with(&[0, 0, 0, 0xfc]))?;
    let name = String::from_utf8_lossy(&block[5..]).split('\n').next()?.trim().to_string();
    (!name.is_empty()).then_some(name)
}

/// What kdialog or zenity asks. `None` if it is closed without choosing.
fn ask(kde: &[&str], other: &[&str]) -> Result<Option<String>, String> {
    let out = Command::new("kdialog").args(kde).output().or_else(|_| Command::new("zenity").args(other).output());
    let out = out.map_err(|_| tr!("Choosing files needs kdialog or zenity.").to_string())?;
    let path = String::from_utf8_lossy(&out.stdout).trim_end_matches('\n').to_string();
    Ok(Some(path).filter(|p| out.status.success() && !p.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_systemd() {
        let on = parse("ActiveState=active\nUnitFileState=enabled\nCPUUsageNSec=1200\nMemoryCurrent=39755776");
        assert_eq!(on, State { running: true, at_login: true, cpu_ns: Some(1200), memory: Some(39755776) });
        let off = parse("ActiveState=inactive\nUnitFileState=\nCPUUsageNSec=[not set]\nMemoryCurrent=18446744073709551615");
        assert_eq!(off, State::default());
    }

    #[test]
    fn reads_the_monitor_model() {
        let mut edid = vec![0; 128];
        assert_eq!(monitor_model(&edid), None);
        edid[72..90].copy_from_slice(b"\0\0\0\xfc\0LG ULTRA\n    ");
        assert_eq!(monitor_model(&edid).as_deref(), Some("LG ULTRA"));
        assert_eq!(monitor_model(&edid[..60]), None);
    }
}
