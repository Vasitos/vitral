//! The menu of the right click on an icon. It is a popup: it goes over the windows, and a click anywhere else closes it.
use super::{Res, icons::{find, text_width, theme}, window::App};
use crate::{asset::{FONTS, SANS, escape, render_svg}, kde::Kde};
use resvg::usvg;
use smithay_client_toolkit::{
    data_device_manager::{
        DataDeviceManagerState, WritePipe,
        data_device::{DataDevice, DataDeviceHandler},
        data_offer::{DataOfferHandler, DragOffer},
        data_source::{CopyPasteSource, DataSourceHandler},
    },
    dispatch2::Dispatch2,
    seat::pointer::{PointerEvent, PointerEventKind},
    shell::xdg::{XdgShell, popup::{Popup, PopupConfigure, PopupHandler}},
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    os::{fd::AsFd, unix::ffi::OsStrExt},
    path::{Path, PathBuf},
    process::Command,
    thread,
};
use wayland_client::{
    Connection, QueueHandle, WEnum,
    globals::GlobalList,
    protocol::{wl_data_device::WlDataDevice, wl_data_device_manager::DndAction, wl_data_source::WlDataSource, wl_keyboard::{self, WlKeyboard}, wl_seat::WlSeat, wl_shm, wl_surface::WlSurface},
};

pub const LEFT: u32 = 0x110;
pub const RIGHT: u32 = 0x111;
// The measures of the menus of Plasma.
const ROW: f32 = 28.;
const LINE: f32 = 9.;
const EDGE: f32 = 4.;
/// Where the texts start, after the icons.
const TEXT: f32 = 42.;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Order {
    Open,
    OpenWith,
    Cut,
    Copy,
    Rename,
    Trash,
    Properties,
}

/// What can be done with a file; `None` is a line between groups.
fn orders(path: &Path) -> Vec<Option<Order>> {
    use Order::*;
    let mut all = vec![Some(Open), Some(OpenWith), None, Some(Cut), Some(Copy), Some(Rename), None, Some(Trash), None, Some(Properties)];
    // A shortcut already says what it opens.
    if !path.is_file() || path.extension().is_some_and(|e| e == "desktop") {
        all.remove(1);
    }
    all
}

fn label(order: Order) -> &'static str {
    match order {
        Order::Open => tr!("Open"),
        Order::OpenWith => tr!("Open with…"),
        Order::Cut => tr!("Cut"),
        Order::Copy => tr!("Copy"),
        Order::Rename => tr!("Rename…"),
        Order::Trash => tr!("Move to trash"),
        Order::Properties => tr!("Properties"),
    }
}

/// Its name in the icon themes.
fn icon(order: Order) -> &'static str {
    match order {
        Order::Open => "document-open",
        Order::OpenWith => "system-run",
        Order::Cut => "edit-cut",
        Order::Copy => "edit-copy",
        Order::Rename => "edit-rename",
        Order::Trash => "trash-empty",
        Order::Properties => "document-properties",
    }
}

/// The icons of one color say which part takes that of the text, so they are seen on any background.
fn tint(svg: &str, color: &str) -> String {
    let part = |s: &str| {
        let at = s.find(".ColorScheme-Text")?;
        let from = at + s[at..].find("color:#")? + 6;
        Some(format!("{}{color}{}", &s[..from], s.get(from + 7..)?))
    };
    part(svg).unwrap_or_else(|| svg.into())
}

/// How `svg` asks for an icon: `#color|file`.
fn resolvers() -> usvg::Resolvers<'static> {
    let load = |href: &str, options: &usvg::Options, _: &usvg::Resolvers| {
        let (color, file) = href.split_once('|')?;
        let svg = tint(&fs::read_to_string(file).ok()?, color);
        usvg::Tree::from_str(&svg, options, &Default::default()).ok().map(usvg::ImageKind::SVG)
    };
    usvg::Resolvers { font: &*FONTS, image_href: usvg::ImageHrefResolver { resolve_string: Box::new(load), ..Default::default() } }
}

/// The font of the menus of Plasma, as SVG wants it. Its size is in points: 72 are 96 pixels.
fn font(kde: &Kde) -> String {
    let mut parts = kde.get("General", "menuFont").unwrap_or("Noto Sans,10").split(',');
    let name = parts.next().unwrap_or_default();
    let size = parts.next().and_then(|v| v.parse::<f32>().ok()).filter(|v| (6. ..=18.).contains(v)).unwrap_or(10.);
    let weight = parts.nth(2).and_then(|v| v.parse::<u32>().ok()).filter(|v| (100..=900).contains(v)).unwrap_or(400);
    format!(r#"font-family="{}, {SANS}" font-size="{}" font-weight="{weight}""#, escape(name), size * 96. / 72.)
}

/// Where each thing of the menu goes, from top to bottom, and the height of it all.
fn rows(all: Vec<Option<Order>>) -> (Vec<(f32, Option<Order>)>, f32) {
    let mut y = EDGE;
    let place = |o: Option<Order>| {
        let at = y;
        y += if o.is_some() { ROW } else { LINE };
        (at, o)
    };
    (all.into_iter().map(place).collect(), y + EDGE)
}

/// What the menu and the clipboard need from the compositor.
pub struct Tools {
    pub xdg: XdgShell,
    shm: Shm,
    clipboard: DataDeviceManagerState,
    seat: Option<(WlSeat, DataDevice, WlKeyboard)>,
    /// Whoever pastes asks for it here.
    copied: Option<Copied>,
}

struct Copied {
    source: CopyPasteSource,
    path: PathBuf,
    cut: bool,
}

impl Tools {
    pub fn new(globals: &GlobalList, qh: &QueueHandle<App>) -> Res<Self> {
        Ok(Tools { xdg: XdgShell::bind(globals, qh)?, shm: Shm::bind(globals, qh)?, clipboard: DataDeviceManagerState::bind(globals, qh)?, seat: None, copied: None })
    }

    pub fn seat(&self) -> Option<&WlSeat> {
        self.seat.as_ref().map(|s| &s.0)
    }

    pub fn keyboard(&mut self, seat: Option<WlSeat>, qh: &QueueHandle<App>) {
        if let Some((_, _, keys)) = self.seat.take() {
            keys.release();
        }
        self.seat = seat.map(|s| (s.clone(), self.clipboard.get_data_device(qh, &s), s.get_keyboard(qh, Keys)));
    }

    fn copy(&mut self, path: PathBuf, cut: bool, serial: u32, qh: &QueueHandle<App>) {
        let Some((_, device, _)) = &self.seat else { return };
        let source = self.clipboard.create_copy_paste_source(qh, KINDS);
        source.set_selection(device, serial);
        self.copied = Some(Copied { source, path, cut });
    }
}

/// The first ones are for file managers: they tell copied from cut. The last ones are for any text field.
const KINDS: [&str; 5] = ["text/uri-list", "x-special/gnome-copied-files", "application/x-kde-cutselection", "text/plain;charset=utf-8", "text/plain"];

fn clip(kind: &str, path: &Path, cut: bool) -> Vec<u8> {
    match kind {
        "text/uri-list" => format!("{}\r\n", uri(path)).into(),
        "x-special/gnome-copied-files" => format!("{}\n{}", if cut { "cut" } else { "copy" }, uri(path)).into(),
        "application/x-kde-cutselection" => if cut { "1" } else { "0" }.into(),
        _ => path.as_os_str().as_bytes().into(),
    }
}

pub fn uri(path: &Path) -> String {
    let one = |b: &u8| if b.is_ascii_alphanumeric() || b"/-._~".contains(b) { char::from(*b).to_string() } else { format!("%{b:02X}") };
    "file://".chars().map(String::from).chain(path.as_os_str().as_bytes().iter().map(one)).collect()
}

pub struct Menu {
    pub path: PathBuf,
    /// The name seen under the icon.
    name: String,
    rows: Vec<(f32, Option<Order>)>,
    /// The file of the icon of each row, if the theme has it.
    icons: Vec<Option<PathBuf>>,
    kde: Kde,
    font: String,
    size: [f32; 2],
    scale: i32,
    /// The row under the mouse or the arrows.
    chosen: Option<usize>,
    popup: Option<Popup>,
    pool: SlotPool,
}

impl Menu {
    pub fn new(tools: &Tools, path: PathBuf, name: String, scale: i32) -> Res<Self> {
        let (rows, height) = rows(orders(&path));
        let (kde, theme, resolvers) = (Kde::read(), theme(), resolvers());
        let font = font(&kde);
        let icons = rows.iter().map(|r| find(icon(r.1?), &theme, 16).filter(|f| f.extension().is_some_and(|e| e == "svg"))).collect();
        let widest = rows.iter().filter_map(|r| r.1).map(|o| text_width(label(o), &font, &resolvers)).fold(0., f32::max);
        let size = [(TEXT + widest + 32.).max(200.).ceil(), height];
        let bytes = size.iter().map(|v| *v as usize * scale as usize).product::<usize>() * 4;
        Ok(Menu { path, name, rows, icons, kde, font, size, scale, chosen: None, popup: None, pool: SlotPool::new(bytes * 2, &tools.shm)? })
    }

    pub fn size(&self) -> [i32; 2] {
        self.size.map(|v| v as i32)
    }

    pub fn show(&mut self, popup: Popup) {
        self.popup = Some(popup);
    }

    fn is(&self, surface: &WlSurface) -> bool {
        self.popup.as_ref().is_some_and(|p| p.wl_surface() == surface)
    }

    fn at(&self, [x, y]: [f32; 2]) -> Option<usize> {
        let inside = (0. ..self.size[0]).contains(&x);
        self.rows.iter().position(|(top, o)| inside && o.is_some() && (*top..top + ROW).contains(&y))
    }

    fn choose(&mut self, row: Option<usize>) {
        if std::mem::replace(&mut self.chosen, row) != row {
            self.draw();
        }
    }

    /// The next one with the arrows, going around.
    fn step(&mut self, forward: bool) {
        let n = self.rows.len();
        let from = self.chosen.unwrap_or(if forward { n - 1 } else { 0 });
        let next = (1..=n).map(|i| if forward { from + i } else { from + n * 2 - i } % n).find(|&i| self.rows[i].1.is_some());
        self.choose(next);
    }

    fn svg(&self) -> String {
        let color = |section, key, default| format!("#{:06x}", self.kde.color(section, key, default));
        let (back, text) = (color("View", "BackgroundNormal", 0x131318), color("View", "ForegroundNormal", 0xe4e1e9));
        let (accent, on_accent) = (color("Selection", "BackgroundNormal", 0xbabffc), color("Selection", "ForegroundNormal", 0x252b61));
        let [w, h] = self.size;
        let row = |(i, (y, order)): (usize, &(f32, Option<Order>))| {
            let Some(order) = order else {
                return format!(r#"<path d="M13 {}H{}" stroke="{text}" stroke-opacity=".08"/>"#, y + LINE / 2., w - 13.);
            };
            let on = self.chosen == Some(i);
            let mark = if on { format!(r#"<rect x="{EDGE}" y="{y}" width="{}" height="{ROW}" rx="5" fill="{accent}"/>"#, w - EDGE * 2.) } else { String::new() };
            let color = if on { &on_accent } else { &text };
            let file = self.icons[i].as_ref().map(|f| escape(&f.to_string_lossy()));
            let icon = file.map_or(String::new(), |f| format!(r#"<image x="17" y="{}" width="16" height="16" href="{color}|{f}"/>"#, y + ROW / 2. - 8.));
            format!(r#"{mark}{icon}<text x="{TEXT}" y="{}" fill="{color}">{}</text>"#, y + ROW / 2. + 4.5, escape(label(*order)))
        };
        let rows: String = self.rows.iter().enumerate().map(row).collect();
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {w} {h}"><rect x=".5" y=".5" width="{}" height="{}" rx="10" fill="{back}" stroke="{text}" stroke-opacity=".16"/><g {}>{rows}</g></svg>"#,
            w * self.scale as f32,
            h * self.scale as f32,
            w - 1.,
            h - 1.,
            self.font
        )
    }

    fn draw(&mut self) {
        if let Err(e) = self.paint() {
            eprintln!("vitral: menu: {e}");
        }
    }

    fn paint(&mut self) -> Res<()> {
        let Some(popup) = &self.popup else { return Ok(()) };
        let image = render_svg(self.svg().as_bytes(), &resolvers())?;
        let [w, h] = image.canvas.map(|v| v as i32);
        let (buffer, canvas) = self.pool.create_buffer(w, h, w * 4, wl_shm::Format::Argb8888)?;
        for (to, from) in canvas.chunks_exact_mut(4).zip(image.data.chunks_exact(4)) {
            // Both have the color multiplied by the alpha; only the order changes.
            to.copy_from_slice(&u32::from_be_bytes([from[3], from[0], from[1], from[2]]).to_ne_bytes());
        }
        let surface = popup.wl_surface();
        surface.set_buffer_scale(self.scale);
        buffer.attach_to(surface)?;
        surface.damage_buffer(0, 0, w, h);
        surface.commit();
        Ok(())
    }
}

impl App {
    /// Takes what the mouse does over the menu. `false` if it is somewhere else.
    pub fn menu_mouse(&mut self, e: &PointerEvent) -> bool {
        let Some(menu) = self.menu.as_mut().filter(|m| m.is(&e.surface)) else { return false };
        let row = menu.at([e.position.0 as f32, e.position.1 as f32]);
        match e.kind {
            PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => menu.choose(row),
            PointerEventKind::Leave { .. } => menu.choose(None),
            PointerEventKind::Release { button: LEFT, serial, .. } if row.is_some() => {
                menu.chosen = row;
                self.obey_menu(serial);
            }
            _ => {}
        }
        true
    }

    fn obey_menu(&mut self, serial: u32) {
        let Some(menu) = &self.menu else { return };
        let Some(order) = menu.chosen.and_then(|i| menu.rows[i].1) else { return };
        let (path, name) = (menu.path.clone(), menu.name.clone());
        match order {
            Order::Open => super::icons::open(&path),
            // Before the menu closes: only who has the keyboard can use the clipboard.
            Order::Cut | Order::Copy => self.tools.copy(path, order == Order::Cut, serial, &self.qh),
            Order::Rename => self.run_panel(&["--rename".as_ref(), path.as_os_str(), name.as_ref()]),
            Order::OpenWith => ask(path, open_with),
            Order::Trash => ask(path, trash),
            Order::Properties => ask(path, properties),
        }
        self.close_menu();
    }
}

/// In another thread, because other programs can take a while. If it fails, a notification says so.
fn ask(path: PathBuf, what: fn(&Path) -> Res<()>) {
    thread::spawn(move || {
        let Err(e) = what(&path) else { return };
        eprintln!("vitral: {}: {e}", path.display());
        let title = path.file_name().unwrap_or_default().to_string_lossy();
        let note = ("Vitral", 0u32, "vitral", title, e.to_string(), Vec::<String>::new(), HashMap::<String, zbus::zvariant::Value>::new(), -1i32);
        let _ = call("org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify", &note);
    });
}

fn call<B: serde::Serialize + zbus::zvariant::DynamicType>(to: &str, path: &str, interface: &str, method: &str, body: &B) -> Res<()> {
    zbus::blocking::Connection::session()?.call_method(Some(to), path, Some(interface), method, body)?;
    Ok(())
}

/// The window of the system to choose a program.
fn open_with(path: &Path) -> Res<()> {
    let file = fs::File::open(path)?;
    let options = HashMap::from([("ask", zbus::zvariant::Value::from(true))]);
    let body = ("", zbus::zvariant::Fd::from(file.as_fd()), options);
    call("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.OpenURI", "OpenFile", &body)
}

/// The window of the file manager, whichever it is.
fn properties(path: &Path) -> Res<()> {
    call("org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1", "ShowItemProperties", &(vec![uri(path)], ""))
}

fn trash(path: &Path) -> Res<()> {
    let out = Command::new("gio").args(["trash", "--"]).arg(path).output()?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().into()) }
}

/// The keyboard only comes here while the menu is open.
struct Keys;

impl Dispatch2<WlKeyboard, App> for Keys {
    fn event(&self, app: &mut App, _: &WlKeyboard, e: wl_keyboard::Event, _: &Connection, _: &QueueHandle<App>) {
        // These keys have the same number on every keyboard, whatever its language.
        const ESCAPE: u32 = 1;
        const ENTER: u32 = 28;
        const UP: u32 = 103;
        const DOWN: u32 = 108;
        let wl_keyboard::Event::Key { serial, key, state: WEnum::Value(wl_keyboard::KeyState::Pressed), .. } = e else { return };
        let Some(menu) = &mut app.menu else { return };
        match key {
            ESCAPE => app.close_menu(),
            ENTER => app.obey_menu(serial),
            UP | DOWN => menu.step(key == DOWN),
            _ => {}
        }
    }
}

impl PopupHandler for App {
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Popup, _: PopupConfigure) {
        if let Some(menu) = &mut self.menu {
            menu.draw();
        }
    }

    fn done(&mut self, _: &Connection, _: &QueueHandle<Self>, popup: &Popup) {
        if self.menu.as_ref().is_some_and(|m| m.is(popup.wl_surface())) {
            self.close_menu();
        }
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.tools.shm
    }
}

impl DataSourceHandler for App {
    fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource, kind: String, mut to: WritePipe) {
        if let Some(c) = self.tools.copied.as_ref().filter(|c| c.source.inner() == source) {
            // It fits in the pipe: this never waits for the other program.
            let _ = to.write_all(&clip(&kind, &c.path, c.cut));
        }
    }

    /// Something else was copied, here or in another program.
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        self.tools.copied.take_if(|c| c.source.inner() == source);
    }

    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

// Nothing is pasted or dropped here, but the library asks for these.
impl DataDeviceHandler for App {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64, _: &WlSurface) {}
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64) {}
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
}

impl DataOfferHandler for App {
    fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
    fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_does_not_ask_with_what() {
        let me = std::env::current_exe().unwrap();
        let has = |p: &Path| orders(p).contains(&Some(Order::OpenWith));
        assert_eq!([has(&me), has(me.parent().unwrap()), has(Path::new("/x/a.desktop"))], [true, false, false]);
        for p in [me.as_path(), Path::new("/x/a.desktop")] {
            let all = orders(p);
            assert!(all.windows(2).all(|w| w[0].is_some() || w[1].is_some()) && all.iter().filter(|o| o.is_none()).count() == 3);
            let (rows, height) = rows(all);
            assert!(rows.windows(2).all(|w| w[0].0 < w[1].0) && rows.last().unwrap().0 + ROW + EDGE == height);
        }
    }

    #[test]
    fn takes_the_look_of_plasma() {
        let icon = "<style>.ColorScheme-Text { color:#232629; } .ColorScheme-Highlight { color:#3daee9; }</style>";
        assert_eq!(tint(icon, "#ffffff"), icon.replace("#232629", "#ffffff"));
        for same in ["<svg/>", ".ColorScheme-Text color:#ñ"] {
            assert_eq!(tint(same, "#ffffff"), same);
        }
        assert!(font(&Kde("[General]\nmenuFont=A \"b\",12,-1,5,500,0".into())).ends_with(r#"font-size="16" font-weight="500""#));
        assert!(font(&Kde(String::new())).contains(r#"font-family="Noto Sans, "#));
    }

    #[test]
    fn file_managers_understand_what_is_copied() {
        let path = Path::new("/d/a ñ#1%.txt");
        let text = |kind, cut| String::from_utf8(clip(kind, path, cut)).unwrap();
        assert_eq!(text(KINDS[0], false), "file:///d/a%20%C3%B1%231%25.txt\r\n");
        assert_eq!(text(KINDS[1], true), "cut\nfile:///d/a%20%C3%B1%231%25.txt");
        assert_eq!([text(KINDS[2], true), text(KINDS[2], false)], ["1", "0"]);
        assert_eq!(text(KINDS[4], false), "/d/a ñ#1%.txt");
    }
}
