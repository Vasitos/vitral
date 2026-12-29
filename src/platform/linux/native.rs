//! On Plasma, the menu of an icon is the one of Plasma: its own module opens it, from `menu.qml`, in a program that lives
//! as long as the menu and what was chosen in it. Vitral only draws a menu of its own where this one is not available.
use super::menu::uri;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};

const QML: &str = include_str!("menu.qml");
/// What `menu.qml` imports.
const MODULES: [&str; 3] = ["private/desktopcontainment/folder", "layershell", "kquickcontrolsaddons"];

/// It did not work once: it does not try again.
static FAILED: AtomicBool = AtomicBool::new(false);
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// The program that opens it, if this is Plasma and it has everything.
fn runner() -> Option<PathBuf> {
    // Each family of systems keeps Qt in its own place.
    let libs = ["/usr/lib", "/usr/lib64", "/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu"].map(|l| Path::new(l).join("qt6"));
    let whole = |qt: &&PathBuf| MODULES.iter().all(|m| qt.join("qml/org/kde").join(m).is_dir());
    let qt = libs.iter().find(whole)?;
    [qt.join("bin/qml"), "/usr/bin/qml6".into(), "/usr/bin/qml-qt6".into()].into_iter().find(|p| p.is_file())
}

/// Opens it for `file`, clicked at that point of the monitor. `name` is where its name is: x, y and width.
/// `false` if this system does not have it.
pub fn open(file: &Path, monitor: &str, [x, y]: [f32; 2], name: [f32; 3]) -> bool {
    if FAILED.load(Relaxed) || !super::is_desktop("KDE") {
        return false;
    }
    let (Some(runner), Some(folder), Some(run)) = (runner(), file.parent(), env::var_os("XDG_RUNTIME_DIR")) else { return false };
    let qml = Path::new(&run).join("vitral-menu.qml");
    if fs::write(&qml, QML).is_err() {
        return false;
    }
    // It takes a moment to appear: a second click meanwhile is not for another one.
    if LAST.lock().unwrap().replace(Instant::now()).is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
        return true;
    }
    let numbers = [x, y, name[0], name[1], name[2]].map(|n| n.round().to_string());
    let mut cmd = Command::new("systemd-run");
    // Outside the service of the wallpaper, without its limits. What it opens stays when it ends.
    cmd.args(["--user", "--collect", "--quiet", "--wait", "--property=KillMode=process", "--setenv=WAYLAND_DISPLAY"]);
    cmd.arg(runner).args(["--apptype", "widget"]).arg(qml).args(["--", &uri(folder), &uri(file), monitor]).args(numbers);
    thread::spawn(move || {
        if !cmd.status().is_ok_and(|s| s.success()) {
            eprintln!("vitral: the menu of Plasma did not open: from now on, the one of vitral");
            FAILED.store(true, Relaxed);
        }
    });
    true
}
