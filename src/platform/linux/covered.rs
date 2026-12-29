//! Knows which monitors are covered by windows, to avoid drawing what nobody sees.
//! Plasma tells it itself; on GNOME, the extension leaves the list in a file.
//! KWin keeps asking for frames even if the wallpaper is covered; other compositors stop.
use super::{Files, window::App};
use crate::load::Fullscreen;
use smithay_client_toolkit::dispatch2::Dispatch2;
use std::collections::{HashMap, HashSet};
use wayland_client::{Connection, Proxy, QueueHandle, globals::GlobalList};
use wayland_protocols_plasma::{
    plasma_virtual_desktop::client::{
        org_kde_plasma_virtual_desktop::{self as desktop, OrgKdePlasmaVirtualDesktop},
        org_kde_plasma_virtual_desktop_management::{self as desktops, OrgKdePlasmaVirtualDesktopManagement},
    },
    plasma_window_management::client::{
        org_kde_plasma_window::{self as window, OrgKdePlasmaWindow},
        org_kde_plasma_window_management::{self as windows, OrgKdePlasmaWindowManagement},
    },
};

const ACTIVE: u32 = 0x1;
const MINIMIZED: u32 = 0x2;
const FULLSCREEN: u32 = 0x8;
/// Panels, the desktop itself and invisible layers: they do not count as windows.
const SKIP_TASKBAR: u32 = 0x1000;
/// A maximized window leaves only the taskbar visible.
const ENOUGH: f32 = 0.9;

// shortcut: Plasma "activities" are ignored; handle them if someone uses them and the wallpaper freezes.
#[derive(Default, PartialEq)]
struct Win {
    flags: u32,
    /// x, y, width, height in the space of all screens.
    area: [i32; 4],
    /// Empty: it is on every virtual desktop.
    desktops: HashSet<String>,
    /// Its program is known to be a game.
    game: bool,
    /// Only for the window of the panel, to bring it to the front.
    panel: Option<OrgKdePlasmaWindow>,
}

#[derive(Default)]
pub struct Windows {
    list: HashMap<u32, Win>,
    active: HashSet<String>,
    showing_desktop: bool,
}

/// The windows of the workspace that is seen on GNOME, one per line: x, y, width, height and 1 if it is fullscreen.
/// The first line is only a title.
/// `None`: the extension is not there.
pub fn gnome_list() -> Option<String> {
    std::fs::read_to_string(super::Os::runtime()?.join("vitral-windows")).ok()
}

impl Windows {
    /// Takes what the extension says. True if something changed.
    pub fn read(&mut self, text: &str) -> bool {
        let one = |line: &str| {
            let v: Vec<i32> = line.split(' ').map(|n| n.parse().ok()).collect::<Option<_>>()?;
            let [x, y, w, h, full] = v[..] else { return None };
            Some(Win { flags: if full == 1 { FULLSCREEN } else { 0 }, area: [x, y, w, h], ..Default::default() })
        };
        let new = text.lines().filter_map(one).zip(0..).map(|(w, i)| (i, w)).collect();
        let changed = self.list != new;
        self.list = new;
        changed
    }

    fn here(&self, w: &Win) -> bool {
        let desktop = w.desktops.is_empty() || self.active.is_empty() || !w.desktops.is_disjoint(&self.active);
        desktop && w.flags & (MINIMIZED | SKIP_TASKBAR) == 0 && !self.showing_desktop
    }

    /// Brings the panel to the front, even minimized. False if it is not open.
    // shortcut: only Plasma lets another program do this; elsewhere the icon opens one more window.
    pub fn raise_panel(&self) -> bool {
        let panel = self.list.values().filter(|w| w.flags & SKIP_TASKBAR == 0).find_map(|w| w.panel.as_ref());
        panel.inspect(|w| w.set_state(ACTIVE | MINIMIZED, ACTIVE)).is_some()
    }

    pub fn fullscreen(&self) -> Fullscreen {
        let all = self.list.values().filter(|w| self.here(w) && w.flags & FULLSCREEN != 0);
        all.map(|w| if w.game { Fullscreen::Game } else { Fullscreen::Something }).max().unwrap_or(Fullscreen::Nothing)
    }

    pub fn covers(&self, [sx, sy, sw, sh]: [i32; 4]) -> bool {
        let covers = |w: &Win| {
            let [x, y, ww, wh] = w.area;
            let seen = (x + ww).min(sx + sw) - x.max(sx);
            let tall = (y + wh).min(sy + sh) - y.max(sy);
            self.here(w) && seen.max(0) as f32 * tall.max(0) as f32 >= (sw * sh) as f32 * ENOUGH
        };
        sw * sh > 0 && self.list.values().any(covers)
    }
}

/// How Steam, gamescope and Wine name the windows of their games.
fn is_game(app: &str) -> bool {
    app.starts_with("steam_app_") || app == "gamescope" || app.ends_with(".exe")
}

/// Without these protocols (outside Plasma) it simply does nothing.
pub fn watch(globals: &GlobalList, qh: &QueueHandle<App>) {
    let _ = globals.bind::<OrgKdePlasmaWindowManagement, _, _>(qh, 13..=16, Watch);
    let _ = globals.bind::<OrgKdePlasmaVirtualDesktopManagement, _, _>(qh, 1..=2, Watch);
}

pub struct Watch;
pub struct DesktopId(String);

impl Dispatch2<OrgKdePlasmaWindowManagement, App> for Watch {
    fn event(&self, app: &mut App, m: &OrgKdePlasmaWindowManagement, e: windows::Event, _: &Connection, qh: &QueueHandle<App>) {
        match e {
            windows::Event::WindowWithUuid { uuid, .. } => drop(m.get_window_by_uuid(uuid, qh, Watch)),
            windows::Event::ShowDesktopChanged { state } => {
                app.windows.showing_desktop = state == 1;
                app.windows_changed();
            }
            _ => {}
        }
    }
}

impl Dispatch2<OrgKdePlasmaWindow, App> for Watch {
    fn event(&self, app: &mut App, w: &OrgKdePlasmaWindow, e: window::Event, _: &Connection, _: &QueueHandle<App>) {
        if let window::Event::Unmapped = e {
            app.windows.list.remove(&w.id().protocol_id());
            w.destroy();
            return app.windows_changed();
        }
        let win = app.windows.list.entry(w.id().protocol_id()).or_default();
        match e {
            window::Event::StateChanged { flags } => win.flags = flags,
            window::Event::Geometry { x, y, width, height } => win.area = [x, y, width as i32, height as i32],
            window::Event::AppIdChanged { app_id } => {
                win.game = is_game(&app_id);
                win.panel = (app_id == "vitral").then(|| w.clone());
            }
            window::Event::VirtualDesktopEntered { id } => drop(win.desktops.insert(id)),
            window::Event::VirtualDesktopLeft { is } => drop(win.desktops.remove(&is)),
            _ => return,
        }
        app.windows_changed();
    }
}

impl Dispatch2<OrgKdePlasmaVirtualDesktopManagement, App> for Watch {
    fn event(&self, app: &mut App, m: &OrgKdePlasmaVirtualDesktopManagement, e: desktops::Event, _: &Connection, qh: &QueueHandle<App>) {
        match e {
            desktops::Event::DesktopCreated { desktop_id, .. } => drop(m.get_virtual_desktop(desktop_id.clone(), qh, DesktopId(desktop_id))),
            desktops::Event::DesktopRemoved { desktop_id } => drop(app.windows.active.remove(&desktop_id)),
            _ => {}
        }
    }
}

impl Dispatch2<OrgKdePlasmaVirtualDesktop, App> for DesktopId {
    fn event(&self, app: &mut App, _: &OrgKdePlasmaVirtualDesktop, e: desktop::Event, _: &Connection, _: &QueueHandle<App>) {
        match e {
            desktop::Event::Activated => drop(app.windows.active.insert(self.0.clone())),
            desktop::Event::Deactivated => drop(app.windows.active.remove(&self.0)),
            _ => return,
        }
        app.windows_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_counts_what_really_covers() {
        let left = [0, 0, 1920, 1080];
        let right = [1920, 0, 1920, 1080];
        let maximized = || Win { area: [0, 0, 1920, 1032], ..Default::default() };
        let one = |w: Win| Windows { list: [(0, w)].into(), ..Default::default() };
        assert!(one(maximized()).covers(left));
        assert!(!one(maximized()).covers(right));
        assert_eq!(one(maximized()).fullscreen(), Fullscreen::Nothing);
        assert_eq!(one(Win { flags: FULLSCREEN, ..maximized() }).fullscreen(), Fullscreen::Something);
        assert_eq!(one(Win { flags: FULLSCREEN, game: true, ..maximized() }).fullscreen(), Fullscreen::Game);
        assert_eq!(one(Win { flags: FULLSCREEN | MINIMIZED, game: true, ..maximized() }).fullscreen(), Fullscreen::Nothing);
        assert_eq!(["steam_app_570", "gamescope", "Game.exe", "orca-ide", "firefox", "steam"].map(is_game), [true, true, true, false, false, false]);
        assert!(!one(Win { flags: MINIMIZED, ..maximized() }).covers(left));
        assert!(!one(Win { flags: SKIP_TASKBAR, ..maximized() }).covers(left));
        assert!(!one(Win { area: [0, 0, 960, 1032], ..Default::default() }).covers(left));

        let mut other = one(Win { desktops: ["b".into()].into(), ..maximized() });
        other.active = ["a".into()].into();
        assert!(!other.covers(left));
        other.active = ["b".into()].into();
        assert!(other.covers(left));
        other.showing_desktop = true;
        assert!(!other.covers(left));

        let mut gnome = Windows::default();
        assert!(gnome.read("0 32 1920 1048 0\n1920 0 1920 1080 1\nnonsense\n"));
        assert!(gnome.covers(left) && gnome.covers(right) && gnome.fullscreen() == Fullscreen::Something);
        assert!(!gnome.read("0 32 1920 1048 0\n1920 0 1920 1080 1\n"));
        assert!(gnome.read("") && !gnome.covers(left) && gnome.fullscreen() == Fullscreen::Nothing);
    }
}
