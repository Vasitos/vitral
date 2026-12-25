//! Sabe qué monitores están tapados por ventanas, para no dibujar lo que nadie ve.
//! KWin sigue pidiendo cuadros aunque el fondo esté tapado; los demás compositores dejan de hacerlo.
use crate::ventana::App;
use smithay_client_toolkit::dispatch2::Dispatch2;
use std::collections::{HashMap, HashSet};
use wayland_client::{Connection, Proxy, QueueHandle, backend::ObjectId, globals::GlobalList};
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

const MINIMIZED: u32 = 0x2;
const FULLSCREEN: u32 = 0x8;
/// Paneles, el propio escritorio y capas invisibles: no cuentan como ventanas.
const SKIP_TASKBAR: u32 = 0x1000;
/// Una ventana maximizada deja ver solo la barra de tareas.
const ENOUGH: f32 = 0.9;

// shortcut: no mira las «actividades» de Plasma, hacerlo si alguien las usa y el fondo se congela.
#[derive(Default)]
struct Win {
    flags: u32,
    /// x, y, ancho, alto en todo el espacio de pantallas.
    area: [i32; 4],
    /// Vacío: está en todos los escritorios virtuales.
    desktops: HashSet<String>,
}

#[derive(Default)]
pub struct Windows {
    list: HashMap<ObjectId, Win>,
    active: HashSet<String>,
    showing_desktop: bool,
}

impl Windows {
    fn here(&self, w: &Win) -> bool {
        let desktop = w.desktops.is_empty() || self.active.is_empty() || !w.desktops.is_disjoint(&self.active);
        desktop && w.flags & (MINIMIZED | SKIP_TASKBAR) == 0 && !self.showing_desktop
    }

    /// Hay un juego o un video a pantalla completa en algún monitor.
    pub fn fullscreen(&self) -> bool {
        self.list.values().any(|w| self.here(w) && w.flags & FULLSCREEN != 0)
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

/// Sin estos protocolos (fuera de Plasma) simplemente no hace nada.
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
            app.windows.list.remove(&w.id());
            w.destroy();
            return app.windows_changed();
        }
        let win = app.windows.list.entry(w.id()).or_default();
        match e {
            window::Event::StateChanged { flags } => win.flags = flags,
            window::Event::Geometry { x, y, width, height } => win.area = [x, y, width as i32, height as i32],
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
    fn solo_cuenta_lo_que_de_verdad_tapa() {
        let left = [0, 0, 1920, 1080];
        let right = [1920, 0, 1920, 1080];
        let maximized = || Win { area: [0, 0, 1920, 1032], ..Default::default() };
        let one = |w: Win| Windows { list: [(ObjectId::null(), w)].into(), ..Default::default() };
        assert!(one(maximized()).covers(left));
        assert!(!one(maximized()).covers(right));
        assert!(!one(maximized()).fullscreen());
        assert!(one(Win { flags: FULLSCREEN, ..maximized() }).fullscreen());
        assert!(!one(Win { flags: FULLSCREEN | MINIMIZED, ..maximized() }).fullscreen());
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
    }
}
