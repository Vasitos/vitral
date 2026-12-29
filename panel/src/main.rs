//! Vitral's panel: chooses wallpapers, creates them and sets how much they consume.
// On Windows, no black console window behind.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![forbid(unsafe_code)]
mod platform;
mod change;
mod fields;
mod document;
mod editor;
mod system;
mod theme;
mod preview;
mod rename;

use eframe::egui::{self, Align, CornerRadius, Layout, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, WidgetInfo, Role, pos2, vec2};
use egui_phosphor::regular as glyph;
use document::Document;
use editor::Editor;
use platform::{Desktop, Dialogs, Order, Os, Service, State};
use std::{
    collections::HashMap,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::{Duration, Instant},
};
use vitral::{config::{Change, Status, Config, wallpapers, list}, i18n, online::{self, Entry}, tr};
use theme::{Theme, strong};
use preview::Preview;

/// The same limits `vitral.service` sets.
const CPU_LIMIT: f32 = 50.;
/// Width of the sidebar.
const SIDEBAR: f32 = 224.;
const EVERY: Duration = Duration::from_secs(2);
const SMOOTHNESS: [(u32, &str, &str); 3] = [
    (15, "Saver", "15 frames per second, to use as little as possible."),
    (30, "Balanced", "30 frames per second, the middle ground."),
    (60, "Smooth", "60 frames per second, the one that uses the most."),
];

const DETAIL: [(u32, &str, &str); 3] = [
    (100, "Full", "Every pixel of the screen."),
    (75, "Medium", "Almost the same, with half the work."),
    (50, "Low", "A quarter of the work: for 4K screens and laptops."),
];

enum Event {
    State(Result<State, String>),
    Mini(String, Result<image::RgbaImage, String>),
    Gallery(Result<Vec<Entry>, String>),
    /// There is a newer version to download.
    Newer(String),
    /// Finished adding: the name of its folder, or nothing if canceled.
    Added(Result<Option<String>, String>),
    /// A wallpaper ready to edit.
    Opened(Result<Document, String>),
    /// It was saved to a file with that name, or nothing if canceled.
    Exported(Result<Option<String>, String>),
    /// Something finished, with a message if it needs saying.
    Done(Result<Option<String>, String>),
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Wallpapers,
    Gallery,
    Change,
    Performance,
    Settings,
}

struct Panel {
    theme: Theme,
    page: Page,
    config: Config,
    /// The settings file is broken: it is not touched until the person decides.
    broken_config: Option<String>,
    unsaved: bool,
    wallpapers: Vec<(String, String)>,
    thumbs: HashMap<String, Option<TextureHandle>>,
    monitors: Vec<(String, String)>,
    /// The monitor being chosen for; none for all of them.
    monitor: Option<String>,
    state: State,
    notice: Status,
    cpu: Option<f32>,
    measured: Option<(Instant, u64)>,
    /// Nothing until its page is opened.
    gallery: Option<Result<Vec<Entry>, String>>,
    looking: bool,
    /// The one being downloaded.
    getting: String,
    newer: Option<String>,
    adding: bool,
    opening: bool,
    sharing: bool,
    /// The program that replaced this one while it was open.
    fresh: Option<std::path::PathBuf>,
    logo: Option<TextureHandle>,
    editor: Option<Editor>,
    preview: Preview,
    to_delete: Option<(String, String)>,
    error: Option<String>,
    toast: Option<(String, Instant)>,
    notices: Receiver<Event>,
    sender: Sender<Event>,
    ctx: egui::Context,
}

impl Panel {
    fn new(ctx: &egui::Context) -> Self {
        let (sender, notices) = channel();
        let (config, broken_config) = match Config::load() {
            Ok(c) => (c, None),
            Err(e) => (Config::default(), Some(e)),
        };
        Panel {
            theme: theme::apply(ctx),
            page: Page::Wallpapers,
            config,
            broken_config,
            unsaved: false,
            wallpapers: Vec::new(),
            thumbs: HashMap::new(),
            monitors: Vec::new(),
            monitor: None,
            state: State::default(),
            notice: Status::default(),
            cpu: None,
            measured: None,
            gallery: None,
            looking: false,
            getting: String::new(),
            newer: None,
            adding: false,
            opening: false,
            sharing: false,
            fresh: None,
            logo: logo(ctx),
            editor: None,
            preview: Preview::default(),
            to_delete: None,
            error: None,
            toast: None,
            notices,
            sender,
            ctx: ctx.clone(),
        }
    }

    /// Starts watching the system every so often.
    fn watch(mut self) -> Self {
        self.reload();
        let (tx, ctx) = (self.sender.clone(), self.ctx.clone());
        thread::spawn(move || {
            while tx.send(Event::State(Os::state())).is_ok() {
                ctx.request_repaint();
                thread::sleep(EVERY);
            }
        });
        if self.config.updates {
            let (tx, ctx) = (self.sender.clone(), self.ctx.clone());
            thread::spawn(move || {
                if let Some(new) = online::newer() {
                    let _ = tx.send(Event::Newer(new));
                    ctx.request_repaint();
                }
            });
        }
        self
    }

    fn in_background(&self, work: impl FnOnce() -> Event + Send + 'static) {
        let (tx, ctx) = (self.sender.clone(), self.ctx.clone());
        thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
    }

    /// Looks again at which wallpapers and monitors there are, and requests missing thumbnails.
    fn reload(&mut self) {
        self.wallpapers = list();
        self.monitors = Os::monitors();
        let new: Vec<_> = self.wallpapers.iter().map(|f| f.0.clone()).filter(|id| !self.thumbs.contains_key(id)).collect();
        if new.is_empty() {
            return;
        }
        self.thumbs.extend(new.iter().map(|id| (id.clone(), None)));
        // One at a time: drawing several at once would load the computer.
        let (tx, ctx) = (self.sender.clone(), self.ctx.clone());
        thread::spawn(move || {
            for id in new {
                let img = system::thumbnail(&wallpapers().join(&id), &id, &[]);
                let _ = tx.send(Event::Mini(id, img));
                ctx.request_repaint();
            }
        });
    }

    /// Asks what is in the gallery, and then for its pictures one by one.
    fn look_at_gallery(&mut self) {
        self.looking = true;
        let (tx, ctx) = (self.sender.clone(), self.ctx.clone());
        thread::spawn(move || {
            let all = online::gallery();
            let entries = all.clone().unwrap_or_default();
            let _ = tx.send(Event::Gallery(all));
            ctx.request_repaint();
            for e in entries {
                let img = online::preview(&e).and_then(|jpg| image::load_from_memory(&jpg).map_err(|e| e.to_string()));
                let _ = tx.send(Event::Mini(in_gallery(&e.id), img.map(|i| i.thumbnail(640, 640).into_rgba8())));
                ctx.request_repaint();
            }
        });
    }

    /// Opens the editor; copying a big wallpaper can take a while, so it runs in the background.
    fn edit(&mut self, id: Option<String>) {
        self.opening = true;
        self.in_background(move || Event::Opened(id.map_or_else(Document::blank, |id| Document::open(&id))));
    }

    /// Installs a `.vitral`, or creates a wallpaper from an image. Without a file, asks which one.
    fn add_file(&mut self, file: Option<String>) {
        self.adding = true;
        self.in_background(move || {
            let types = format!("*.vitral {}", system::IMAGES);
            let file = file.map_or_else(|| Os::choose_file(tr!("Choose a shared wallpaper, an image or a video"), &types), |f| Ok(Some(f)));
            Event::Added(file.and_then(|f| f.map(|f| system::add(&f)).transpose()))
        });
    }

    fn service(&mut self, order: Order) {
        self.in_background(move || Event::Done(Os::order(order).map(|_| None)));
    }

    fn say(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    /// With a broken settings file nothing changes: saving now would erase the person's.
    fn apply(&mut self, id: String) -> bool {
        let ok = self.broken_config.is_none();
        if ok {
            self.config.choose(id, self.monitor.as_deref());
            self.unsaved = true;
        }
        ok
    }

    fn receive(&mut self) {
        while let Ok(notice) = self.notices.try_recv() {
            match notice {
                Event::State(Ok(e)) => {
                    let now = Instant::now();
                    self.cpu = match (self.measured, e.cpu_ns) {
                        (Some((then, before)), Some(ns)) if ns >= before => Some((ns - before) as f32 / (now - then).as_nanos().max(1) as f32 * 100.),
                        _ => None,
                    };
                    self.measured = e.cpu_ns.map(|ns| (now, ns));
                    self.state = e;
                    self.fresh = Os::newer_version();
                    self.notice = if self.state.running { Status::load() } else { Status::default() };
                    self.reload();
                    // Someone may have changed the settings from the terminal.
                    if !self.unsaved {
                        match Config::load() {
                            Ok(c) => (self.config, self.broken_config) = (c, None),
                            Err(e) => self.broken_config = Some(e),
                        }
                    }
                }
                Event::Mini(id, Ok(img)) => {
                    let size = [img.width() as usize, img.height() as usize];
                    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &img);
                    let tex = self.ctx.load_texture(&id, pixels, egui::TextureOptions::LINEAR);
                    self.thumbs.insert(id, Some(tex));
                }
                Event::Mini(id, Err(e)) => eprintln!("vitral-panel: {id}: {e}"),
                Event::Gallery(all) => (self.looking, self.gallery) = (false, Some(all)),
                Event::Newer(version) => self.newer = Some(version),
                Event::Added(result) => {
                    self.adding = false;
                    self.getting.clear();
                    match result {
                        Ok(Some(id)) => {
                            self.reload();
                            if self.apply(id) {
                                self.say(tr!("Wallpaper added and applied"));
                            } else {
                                self.say(tr!("Wallpaper added. To apply it, fix the settings first"));
                            }
                        }
                        Ok(None) => {}
                        Err(e) => self.error = Some(tr!("Could not add the wallpaper: {0}", e)),
                    }
                }
                Event::Exported(result) => {
                    self.sharing = false;
                    match result {
                        Ok(Some(name)) => self.say(tr!("Ready to share: {0}", name)),
                        Ok(None) => {}
                        Err(e) => self.error = Some(tr!("Could not save the file: {0}", e)),
                    }
                }
                Event::Opened(result) => {
                    self.opening = false;
                    match result {
                        Ok(doc) => self.editor = Some(Editor::new(doc)),
                        Err(e) => self.error = Some(tr!("Could not open the editor: {0}", e)),
                    }
                }
                Event::Done(Ok(text)) => {
                    self.reload();
                    if let Some(text) = text {
                        self.say(text);
                    }
                }
                Event::Done(Err(e)) => self.error = Some(e),
                Event::State(Err(e)) => self.error = Some(e),
            }
        }
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.add_space(8.);
            if let Some(logo) = &self.logo {
                ui.add(egui::Image::new(logo).fit_to_exact_size(vec2(34., 34.)));
            }
            ui.label(strong("Vitral", 22.));
        });
        ui.add_space(12.);
        ui.spacing_mut().item_spacing.y = 4.;
        for (page, icon, title) in [
            (Page::Wallpapers, glyph::IMAGES, tr!("Wallpapers")),
            (Page::Gallery, glyph::STOREFRONT, tr!("Gallery")),
            (Page::Change, glyph::CLOCK_CLOCKWISE, tr!("Automatic")),
            (Page::Performance, glyph::GAUGE, tr!("Performance")),
            (Page::Settings, glyph::SLIDERS_HORIZONTAL, tr!("Settings")),
        ] {
            if self.theme.nav(ui, self.page == page, icon, title) {
                self.page = page;
            }
        }
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            let mut on = self.state.running;
            let busy = |name: &str, v: Option<u32>| tr!("Paused: {0} at {1}", name, percent(v.unwrap_or(0)));
            let note = match self.cpu {
                _ if on && self.notice.pause.is_some() => match self.notice.pause.as_deref() {
                    Some("cpu") => busy(tr!("processor"), self.notice.cpu),
                    Some("gpu") => busy(tr!("graphics"), self.notice.gpu),
                    _ => tr!("Paused: a game is fullscreen").into(),
                },
                Some(cpu) if on => tr!("{0} CPU", format!("{cpu:.1}\u{a0}%")),
                _ if on => tr!("Running").into(),
                _ => Os::without_vitral().into(),
            };
            let width = ui.available_width();
            ui.allocate_ui(vec2(width, 72.), |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 0)).show(ui, |ui| {
                    if self.theme.toggle_row(ui, if on { tr!("On") } else { tr!("Off") }, &note, &mut on) {
                        self.state.running = on;
                        self.service(if on { Order::Start } else { Order::Stop });
                    }
                });
            });
        });
    }

    fn title(&self, ui: &mut Ui, title: &str, note: &str) {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            ui.label(strong(title, 25.));
            self.theme.note(ui, note);
        });
    }

    fn wallpapers(&mut self, ui: &mut Ui) {
        let title = |ui: &mut Ui| ui.label(strong(tr!("Wallpapers"), 25.));
        // In some languages the title and the buttons do not fit together in a small window.
        let wide = ui.available_width() >= 430.;
        if !wide {
            title(ui);
        }
        ui.horizontal(|ui| {
            if wide {
                title(ui);
            }
            let free = self.free();
            ui.with_layout(if wide { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) }, |ui| {
                let r = ui.add_enabled(free, self.theme.primary(format!("{}  {}", glyph::PAINT_BRUSH, tr!("Create"))));
                if r.on_hover_text(tr!("Build a wallpaper from images, effects and text")).clicked() {
                    self.edit(None);
                }
                let r = ui.add_enabled(free, egui::Button::new(tr!("Open file")).min_size(vec2(0., 40.)));
                if r.on_hover_text(tr!("A shared wallpaper (.vitral), an image, a GIF or a video")).clicked() {
                    self.add_file(None);
                }
                if !free {
                    ui.add(egui::Spinner::new().size(18.).color(self.theme.accent));
                }
            });
        });
        // Below the buttons: next to them it does not fit in a small window.
        self.theme.note(ui, tr!("Click one to apply it."));
        ui.add_space(14.);
        self.monitor_tabs(ui);
        if self.wallpapers.is_empty() {
            self.empty(ui, glyph::IMAGE, tr!("No wallpapers yet"), tr!("Use “Create” to build one, or open one someone shared with you."));
            return;
        }
        let (columns, width) = grid(ui);
        let all = self.wallpapers.clone();
        let showing: Vec<_> = self.shown_on().iter().map(|m| self.config.wallpaper_on(m)).collect();
        for row in all.chunks(columns) {
            ui.horizontal(|ui| row.iter().for_each(|(id, name)| self.wallpaper(ui, width, id, name, showing.contains(id))));
        }
    }

    fn empty(&self, ui: &mut Ui, icon: &str, title: &str, note: &str) {
        self.theme.card(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(30.);
                ui.label(RichText::new(icon).size(40.).color(self.theme.muted));
                ui.label(strong(title, 17.));
                self.theme.note(ui, note);
                ui.add_space(30.);
            });
        });
    }

    fn gallery(&mut self, ui: &mut Ui) {
        self.title(ui, tr!("Gallery"), tr!("Wallpapers people share. They are checked before they get here."));
        ui.add_space(6.);
        ui.hyperlink_to(tr!("How to send yours"), format!("{}/tree/main/gallery", online::HOME));
        ui.add_space(14.);
        if self.gallery.is_none() && !self.looking {
            self.look_at_gallery();
        }
        match self.gallery.clone() {
            None => {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(18.).color(self.theme.accent));
                    self.theme.note(ui, tr!("Looking for wallpapers…"));
                });
            }
            Some(Err(e)) => {
                self.empty(ui, glyph::CLOUD_SLASH, tr!("The gallery could not be opened"), &e);
                ui.add_space(10.);
                if ui.button(tr!("Try again")).clicked() {
                    self.gallery = None;
                }
            }
            Some(Ok(all)) => {
                let (columns, width) = grid(ui);
                for row in all.chunks(columns) {
                    ui.horizontal(|ui| row.iter().for_each(|e| self.offer(ui, width, e)));
                }
            }
        }
    }

    /// A wallpaper of the gallery.
    fn offer(&mut self, ui: &mut Ui, width: f32, e: &Entry) {
        let t = self.theme;
        let picture = width * 9. / 16.;
        let (rect, _) = ui.allocate_exact_size(vec2(width, picture + 158.), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(12), t.card);
        self.picture(ui, &in_gallery(&e.id), Rect::from_min_size(rect.min, vec2(width, picture)));
        ui.painter().rect_stroke(rect, CornerRadius::same(12), Stroke::new(1., t.border), StrokeKind::Inside);

        let inside = Rect::from_min_max(pos2(rect.left() + 14., rect.top() + picture + 10.), rect.max - vec2(14., 12.));
        let mut foot = ui.new_child(egui::UiBuilder::new().max_rect(inside).layout(Layout::top_down(Align::LEFT)));
        foot.spacing_mut().item_spacing = vec2(8., 3.);
        let name = i18n::tr(&e.name);
        foot.add(egui::Label::new(strong(name, 15.)).truncate());
        let text = RichText::new(i18n::tr(&e.description)).size(13.5).color(t.muted);
        foot.allocate_ui(vec2(inside.width(), 56.), |ui| ui.add(egui::Label::new(text).wrap()));
        let mut last = foot.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(inside.left(), inside.bottom() - 34.), inside.max)).layout(Layout::right_to_left(Align::Center)));
        let mine = self.wallpapers.iter().any(|w| w.0 == e.id);
        if self.getting == e.id {
            last.add(egui::Spinner::new().size(18.).color(t.accent));
        } else if mine && self.shown_on().iter().any(|m| self.config.wallpaper_on(m) == e.id) {
            last.label(RichText::new(format!("{} {}", glyph::CHECK_CIRCLE, tr!("In use"))).size(13.5).color(t.accent_text));
        } else {
            let text = if mine { editor::with_icon(glyph::CHECK, tr!("Use")) } else { editor::with_icon(glyph::DOWNLOAD_SIMPLE, tr!("Add")) };
            let r = last.add_enabled(self.free(), egui::Button::new(text).min_size(vec2(0., 34.)));
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{}: {name}", if mine { tr!("Use") } else { tr!("Add") })));
            if r.clicked() && mine {
                self.apply(e.id.clone());
                self.say(tr!("Now showing “{0}”", name));
            } else if r.clicked() {
                (self.adding, self.getting) = (true, e.id.clone());
                let id = e.id.clone();
                self.in_background(move || Event::Added(system::get(&id).map(Some)));
            }
        }
        let who = format!("{} · {}", e.author, e.license);
        last.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(who).size(12.5).color(t.muted)).truncate()));
    }

    /// The top of the card of a wallpaper.
    fn picture(&self, ui: &Ui, key: &str, top: Rect) {
        let t = self.theme;
        let round = CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 };
        match self.thumbs.get(key) {
            Some(Some(tex)) => egui::Image::new(tex).corner_radius(round).paint_at(ui, top),
            _ => {
                ui.painter().rect_filled(top, round, theme::mix(t.card, t.text, 0.08));
                ui.painter().text(top.center(), egui::Align2::CENTER_CENTER, glyph::IMAGE, egui::FontId::proportional(32.), t.muted);
            }
        }
    }

    /// The monitors the page is about.
    fn shown_on(&self) -> Vec<String> {
        let on = self.monitors.iter().map(|m| m.0.clone()).filter(|m| !self.config.disabled_monitors.contains(m));
        let all: Vec<_> = on.filter(|m| self.monitor.as_ref().is_none_or(|one| one == m)).collect();
        // If none was detected, what the settings say for any.
        if all.is_empty() { vec![String::new()] } else { all }
    }

    /// With several monitors, for which one to choose.
    fn monitor_tabs(&mut self, ui: &mut Ui) {
        let on: Vec<_> = self.monitors.iter().filter(|m| !self.config.disabled_monitors.contains(&m.0)).cloned().collect();
        if self.monitor.as_ref().is_some_and(|m| !on.iter().any(|o| o.0 == *m)) || on.len() < 2 {
            self.monitor = None;
        }
        if on.len() < 2 {
            return;
        }
        let t = self.theme;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8., 8.);
            let all = (None, tr!("All monitors").to_string(), String::new());
            for (monitor, name, note) in [all].into_iter().chain(on.into_iter().map(|(m, note)| (Some(m.clone()), m, note))) {
                let now = self.monitor == monitor;
                let text = RichText::new(editor::with_icon(if monitor.is_none() { glyph::SQUARES_FOUR } else { glyph::MONITOR }, &name)).color(if now { t.on_accent } else { t.text });
                let r = ui.add(egui::Button::new(text).truncate().fill(if now { t.accent } else { t.card }).min_size(vec2(0., 34.)));
                r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, now, &name));
                let r = if note.is_empty() { r } else { r.on_hover_text(note) };
                if r.clicked() {
                    self.monitor = monitor;
                }
            }
        });
        if let Some(m) = self.monitor.clone().filter(|m| self.config.monitor_wallpapers.contains_key(m)) {
            ui.add_space(4.);
            if ui.button(tr!("Same as the other monitors")).clicked() {
                self.config.monitor_wallpapers.remove(&m);
            }
        }
        ui.add_space(12.);
    }

    fn wallpaper(&mut self, ui: &mut Ui, width: f32, id: &str, name: &str, on: bool) {
        let t = self.theme;
        let picture = width * 9. / 16.;
        let (rect, r) = ui.allocate_exact_size(vec2(width, picture + 52.), Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), on, tr!("Wallpaper {0}", name)));
        let hot = r.hovered() || r.has_focus();
        ui.painter().rect_filled(rect, CornerRadius::same(12), theme::mix(t.card, t.text, if hot { 0.07 } else { 0. }));
        let top = Rect::from_min_size(rect.min, vec2(width, picture));
        self.picture(ui, id, top);
        let line = Stroke::new(if on { 2. } else { 1. }, if on { t.accent } else if hot { t.muted } else { t.border });
        ui.painter().rect_stroke(rect, CornerRadius::same(12), line, StrokeKind::Inside);
        t.focus_ring(ui, &r, rect, 12);

        let bottom = Rect::from_min_max(pos2(rect.left() + 14., top.bottom()), pos2(rect.right() - 8., rect.bottom()));
        let mut foot = ui.new_child(egui::UiBuilder::new().max_rect(bottom).layout(Layout::right_to_left(Align::Center)));
        foot.style_mut().interaction.selectable_labels = false;
        foot.spacing_mut().item_spacing.x = 4.;
        if on {
            foot.add_space(6.);
            foot.label(RichText::new(format!("{} {}", glyph::CHECK_CIRCLE, tr!("In use"))).size(13.5).color(t.accent_text));
        } else if t.icon_button(&mut foot, glyph::TRASH, &tr!("Remove {0}", name), true) {
            self.to_delete = Some((id.into(), name.into()));
        }
        if t.icon_button(&mut foot, glyph::PENCIL_SIMPLE, &tr!("Edit {0}", name), self.free()) {
            self.edit(Some(id.into()));
        }
        if t.icon_button(&mut foot, glyph::SHARE_NETWORK, &tr!("Share {0}", name), self.free()) {
            self.sharing = true;
            let id = id.to_string();
            self.in_background(move || Event::Exported(system::share(&id)));
        }
        foot.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(strong(name, 15.)).truncate()));
        // In use on one monitor, it can still be chosen for all.
        let whole = on && self.shown_on().iter().all(|m| self.config.wallpaper_on(m) == id);
        if r.clicked() && (!whole || self.config.change != Change::Never) {
            let stops = self.monitor.is_none() && self.config.change != Change::Never;
            self.apply(id.into());
            self.say(if stops { tr!("Now showing “{0}”. It no longer changes by itself", name) } else { tr!("Now showing “{0}”", name) });
        }
    }

    fn performance(&mut self, ui: &mut Ui) {
        let t = self.theme;
        self.title(ui, tr!("Performance"), tr!("How much the wallpaper may use on your computer."));
        ui.add_space(14.);
        ui.columns(2, |c| {
            let cpu = self.cpu.filter(|_| self.state.running);
            let mem = self.state.memory.filter(|_| self.state.running).map(|m| m as f32 / 1_048_576.);
            let show = |v: Option<f32>, f: fn(f32) -> String| v.map_or("—".into(), f);
            t.card(&mut c[0], |ui| t.meter(ui, tr!("Use of one core"), &show(cpu, |v| format!("{v:.1}\u{a0}%")), &tr!("limit {0}", percent(CPU_LIMIT as u32)), cpu.unwrap_or(0.) / CPU_LIMIT));
            t.card(&mut c[1], |ui| t.meter(ui, tr!("Memory"), &show(mem, |v| format!("{v:.0} MB")), &tr!("limit {0}", format!("{:.0} MB", Os::MEMORY_LIMIT)), mem.unwrap_or(0.) / Os::MEMORY_LIMIT));
        });
        t.note(ui, tr!("{0} enforces these limits: even if something fails, the wallpaper cannot go over them.", Os::NAME));
        ui.add_space(14.);

        for (title, options, now) in [(tr!("Smoothness"), SMOOTHNESS, &mut self.config.fps), (tr!("Detail"), DETAIL, &mut self.config.detail)] {
            ui.label(strong(title, 17.));
            let wide = (ui.available_width() - 24.) / 3.;
            let size = if wide >= 190. { vec2(wide, 88.) } else { vec2(ui.available_width(), 80.) };
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing = vec2(12., 10.);
                ui.horizontal_wrapped(|ui| {
                    for (value, title, note) in options {
                        if t.option_card(ui, size, *now == value, i18n::tr(title), i18n::tr(note)) {
                            *now = value;
                        }
                    }
                });
            });
            ui.add_space(14.);
        }

        t.card(ui, |ui| {
            t.toggle_row(ui, tr!("Pause while gaming"), tr!("With a fullscreen game, the wallpaper pauses on every monitor. An editor or a video does not count."), &mut self.config.pause_in_games);
            ui.separator();
            let c = &mut self.config;
            t.toggle_row(ui, tr!("Pause when the computer is busy"), tr!("It pauses when usage goes over the limit and comes back on its own. A click on the wallpaper wakes it for 30 seconds."), &mut c.pause_on_load);
            ui.add_enabled_ui(c.pause_on_load, |ui| {
                let now = |v: Option<u32>| v.map_or(tr!("not measured").into(), |v| tr!("now {0}", percent(v)).replace(' ', "\u{a0}"));
                t.percent_row(ui, tr!("Processor limit"), &now(self.notice.cpu), &mut c.cpu_limit, 20);
                t.percent_row(ui, tr!("Graphics limit"), &now(self.notice.gpu), &mut c.gpu_limit, 20);
            });
            ui.separator();
            let mut percent = (c.brightness * 100.).round() as u32;
            if t.percent_row(ui, tr!("Wallpaper brightness"), "", &mut percent, 20) {
                c.brightness = percent as f32 / 100.;
            }
        });
        t.note(ui, tr!("Nothing is drawn on a monitor covered by a window."));
    }

    fn settings(&mut self, ui: &mut Ui) {
        let t = self.theme;
        self.title(ui, tr!("Settings"), tr!("Saved automatically and applied right away."));
        ui.add_space(14.);
        let title = ui.label(strong(tr!("Language"), 17.));
        t.card(ui, |ui| {
            let now = i18n::LANGUAGES.iter().position(|l| l.0 == self.config.language);
            let system = tr!("Same as the system");
            let mut chosen = None;
            let list = egui::ComboBox::from_id_salt("language").width(240.).selected_text(editor::with_icon(glyph::TRANSLATE, now.map_or(system, |i| i18n::LANGUAGES[i].1)));
            let r = list.show_ui(ui, |ui| {
                for (i, (code, name)) in [("", system)].into_iter().chain(i18n::LANGUAGES).enumerate() {
                    if t.list_row(ui, now.map_or(0, |n| n + 1) == i, name) {
                        chosen = Some(code);
                    }
                }
            });
            r.response.labelled_by(title.id);
            if let Some(code) = chosen {
                self.config.language = code.into();
                i18n::set(code);
                self.wallpapers = vitral::config::list();
            }
        });
        ui.add_space(14.);
        ui.label(strong(tr!("The wallpaper"), 17.));
        t.card(ui, |ui| {
            t.toggle_row(ui, tr!("Dance to the music"), tr!("Listens to what your speakers play, never the microphone."), &mut self.config.music);
            ui.separator();
            t.toggle_row(ui, tr!("Respond to clicks"), tr!("The interactive areas of the wallpaper, like the water in the lake."), &mut self.config.clicks);
            if Os::DRAWS_ICONS {
                ui.separator();
                t.toggle_row(ui, tr!("Desktop icons"), tr!("Shows what is in your Desktop folder."), &mut self.config.icons);
            }
        });
        ui.add_space(14.);
        ui.label(strong(tr!("Monitors"), 17.));
        t.card(ui, |ui| {
            if self.monitors.is_empty() {
                t.note(ui, tr!("No monitor was detected."));
            }
            for (i, (name, size)) in self.monitors.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                let off = &mut self.config.disabled_monitors;
                let mut on = !off.contains(name);
                if t.toggle_row(ui, name, size, &mut on) {
                    off.retain(|m| m != name);
                    if !on {
                        off.push(name.clone());
                    }
                }
            }
        });
        ui.add_space(14.);
        ui.label(strong(tr!("Startup"), 17.));
        t.card(ui, |ui| {
            let mut on = self.state.at_login;
            if t.toggle_row(ui, tr!("Start at login"), tr!("The wallpaper starts when you log in."), &mut on) {
                self.state.at_login = on;
                self.service(if on { Order::Enable } else { Order::Disable });
            }
            ui.separator();
            t.toggle_row(ui, tr!("Icon next to the clock"), tr!("Shows that Vitral is on, even with this window closed. A click opens it."), &mut self.config.tray);
            ui.separator();
            t.toggle_row(ui, tr!("Tell me about new versions"), tr!("Asks GitHub once a day, when you open this window."), &mut self.config.updates);
        });
    }

    /// Nothing else is in progress with the wallpapers.
    fn free(&self) -> bool {
        !self.adding && !self.opening && !self.sharing
    }

    fn problems(&mut self, ui: &mut Ui) {
        let t = self.theme;
        if let Some(new) = self.fresh.clone() {
            let accent = egui::Frame::new().fill(theme::mix(t.background, t.accent, 0.12)).stroke(Stroke::new(1., t.accent)).corner_radius(10).inner_margin(14);
            accent.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(strong(tr!("A new version was installed"), 15.));
                t.note(ui, tr!("This window is still the old one."));
                if ui.button(tr!("Open the new one")).clicked() {
                    vitral::spawn(&mut std::process::Command::new(new));
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.add_space(12.);
        }
        if let Some(new) = self.newer.clone().filter(|_| self.fresh.is_none() && self.config.updates) {
            t.card(ui, |ui| {
                ui.label(strong(tr!("Vitral {0} is out", new), 15.));
                ui.hyperlink_to(tr!("See what is new"), format!("{}/releases/latest", online::HOME));
            });
            ui.add_space(12.);
        }
        let frame = || egui::Frame::new().fill(theme::mix(t.background, t.error, 0.12)).stroke(Stroke::new(1., t.error)).corner_radius(10).inner_margin(14);
        if let Some(e) = self.broken_config.clone() {
            frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(strong(format!("{}  {}", glyph::WARNING, tr!("The settings file has an error")), 15.));
                t.note(ui, format!("{e}\n{}", tr!("Fix it by hand, or go back to the default settings.")));
                if ui.button(tr!("Restore default settings")).clicked() {
                    self.config = Config::default();
                    self.broken_config = None;
                    self.unsaved = true;
                }
            });
            ui.add_space(12.);
        }
        if let Some(e) = self.error.clone() {
            frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(tr!("Close")).clicked() {
                            self.error = None;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(format!("{}  {e}", glyph::WARNING)).wrap());
                        });
                    });
                });
            });
            ui.add_space(12.);
        }
    }

    fn confirm(&mut self, ctx: &egui::Context) {
        let Some((id, name)) = self.to_delete.clone() else { return };
        let modal = egui::Modal::new(egui::Id::unique("remove")).frame(egui::Frame::popup(&ctx.global_style()).inner_margin(22)).show(ctx, |ui| {
            ui.set_width(360.);
            ui.label(strong(tr!("Remove “{0}”?", name), 18.));
            self.theme.note(ui, tr!("It goes to the trash; you can restore it from there."));
            ui.add_space(10.);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let yes = ui.button(RichText::new(tr!("Move to trash")).color(self.theme.error)).clicked();
                (yes, ui.button(tr!("Cancel")).clicked())
            }).inner
        });
        let (yes, no) = modal.inner;
        if yes {
            self.thumbs.remove(&id);
            self.config.forget(&id);
            self.unsaved |= self.broken_config.is_none();
            self.in_background(move || Event::Done(system::trash(&id).map(|_| Some(tr!("“{0}” is in the trash", name)))));
        }
        if yes || no || modal.should_close() {
            self.to_delete = None;
        }
    }

    fn toast(&mut self, ctx: &egui::Context) {
        let Some((text, since)) = &self.toast else { return };
        let left = Duration::from_secs(4).saturating_sub(since.elapsed());
        if left.is_zero() {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(left);
        // Centered over the page, without covering the sidebar.
        let room = ctx.content_rect().width() - SIDEBAR;
        egui::Area::new(egui::Id::unique("message")).anchor(egui::Align2::CENTER_BOTTOM, vec2(SIDEBAR / 2., -20.)).interactable(false).show(ctx, |ui| {
            ui.set_max_width(room - 48.);
            egui::Frame::new().fill(self.theme.text).corner_radius(10).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(format!("{}  {text}", glyph::CHECK)).color(self.theme.background)).truncate());
            });
        });
    }
}

impl eframe::App for Panel {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.receive();
        if self.editor.is_some() {
            self.paint_editor(ui);
        } else {
            self.paint(ui);
            self.preview.release(ui);
        }
        self.save();
    }
}

impl Panel {
    fn paint_editor(&mut self, ui: &mut Ui) {
        let Some(editor) = &mut self.editor else { return };
        let out = editor.paint(ui, self.theme, &mut self.preview);
        if let Some((id, apply)) = out.saved {
            self.thumbs.remove(&id);
            self.reload();
            if apply && !self.apply(id) {
                self.error = Some(tr!("The wallpaper was saved but not applied: the settings must be fixed first.").into());
            }
        }
        if out.close {
            self.editor = None;
        }
    }

    fn paint(&mut self, ui: &mut Ui) {
        let before = self.config.clone();
        let t = self.theme;
        let side = egui::Frame::new().fill(t.toolbar).inner_margin(12);
        egui::Panel::left("sidebar").exact_size(SIDEBAR).resizable(false).frame(side).show(ui, |ui| self.sidebar(ui));
        let body = egui::Frame::new().fill(t.background);
        egui::CentralPanel::default().frame(body).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt(self.page as u8).auto_shrink(false).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(28, 22)).show(ui, |ui| {
                    ui.set_width(ui.available_width().min(1240.));
                    self.problems(ui);
                    if self.broken_config.is_some() {
                        ui.disable();
                    }
                    match self.page {
                        Page::Wallpapers => self.wallpapers(ui),
                        Page::Gallery => self.gallery(ui),
                        Page::Change => {
                            self.title(ui, tr!("Automatic"), tr!("The wallpaper can change by itself."));
                            ui.add_space(14.);
                            change::page(ui, t, &mut self.config, &self.wallpapers);
                        }
                        Page::Performance => self.performance(ui),
                        Page::Settings => self.settings(ui),
                    }
                });
            });
        });
        let ctx = self.ctx.clone();
        self.confirm(&ctx);
        self.toast(&ctx);
        self.unsaved |= self.config != before && self.broken_config.is_none();
    }

    fn save(&mut self) {
        // While dragging the brightness it is saved on release, not on every step.
        if self.unsaved && !self.ctx.input(|i| i.pointer.any_down()) {
            self.unsaved = false;
            if let Err(e) = self.config.save() {
                self.error = Some(tr!("Could not save: {0}", e));
            }
        }
    }
}

/// What the picture of a wallpaper of the gallery is stored as: someone could have another with the same name.
fn in_gallery(id: &str) -> String {
    format!("gallery/{id}")
}

/// How many cards fit side by side, and how wide they are.
fn grid(ui: &mut Ui) -> (usize, f32) {
    let gap = 16.;
    let width = ui.available_width();
    let columns = ((width + gap) / (250. + gap)).floor().max(1.);
    ui.spacing_mut().item_spacing = vec2(gap, gap);
    (columns as usize, ((width + gap) / columns - gap).min(380.))
}

fn percent(v: u32) -> String {
    format!("{v}\u{a0}%")
}

fn logo_image() -> Option<vitral::asset::Asset> {
    // The drawing measures 64: that keeps it sharp on dense screens too.
    let svg = include_str!("../vitral.svg").replacen("viewBox", "width=\"128\" height=\"128\" viewBox", 1);
    vitral::asset::render_svg(svg.as_bytes(), &Default::default()).ok()
}

fn logo(ctx: &egui::Context) -> Option<TextureHandle> {
    let img = logo_image()?;
    let size = img.canvas.map(|v| v as usize);
    Some(ctx.load_texture("logo", egui::ColorImage::from_rgba_premultiplied(size, &img.data), egui::TextureOptions::LINEAR))
}

fn main() -> eframe::Result {
    // This is how the wallpaper starts with the session on Windows.
    if std::env::args().nth(1).is_some_and(|a| a == "--background" || a == "--fondo") {
        if let Err(e) = Os::order(Order::Start) {
            eprintln!("{e}");
        }
        return Ok(());
    }
    vitral::legacy::migrate();
    i18n::set(&Config::load().unwrap_or_default().language);
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|a| a == "--rename") {
        let (Some(file), Some(name)) = (args.next(), args.next()) else { return Ok(()) };
        return rename::run(file.into(), name.to_string_lossy().into_owned());
    }
    document::clean_drafts();
    // The first time, the wallpaper turns on by itself.
    let ready = vitral::bundled::refresh().and_then(|first| if first { Os::order(Order::Start) } else { Ok(()) });
    let view = egui::ViewportBuilder::default().with_app_id("vitral").with_title("Vitral").with_inner_size([1240., 760.]).with_min_inner_size([640., 480.]);
    // On Linux the icon comes from `vitral.desktop`; on Windows it must be given here.
    let icon = logo_image().map(|a| egui::IconData { width: a.canvas[0] as u32, height: a.canvas[1] as u32, rgba: a.data }).unwrap_or_default();
    let view = view.with_icon(icon);
    eframe::run_native("vitral", eframe::NativeOptions { viewport: view, ..Default::default() }, Box::new(|cc| {
        let mut panel = Panel::new(&cc.egui_ctx).watch();
        panel.error = ready.err();
        // This is how a .vitral opened from the file manager arrives.
        if let Some(file) = std::env::args().nth(1) {
            panel.add_file(Some(file));
        }
        Ok(Box::new(panel))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Shape, epaint::ClippedShape, vec2};
    use vitral::config::Slot;

    const LONG: &str = "An extremely long wallpaper name that nobody should choose but someone will";
    const UNBROKEN: &str = "IMG_20261224_WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW";

    fn flatten_shape(shape: &Shape, clip: Rect, texts: &mut Vec<(String, Rect, Rect)>, boxes: &mut Vec<(Rect, usize)>) {
        match shape {
            Shape::Vec(all) => all.iter().for_each(|s| flatten_shape(s, clip, texts, boxes)),
            Shape::Text(t) if !t.galley.text().trim().is_empty() => texts.push((t.galley.text().into(), t.visual_bounding_rect(), clip)),
            Shape::Rect(r) if r.rect.intersect(clip).is_positive() => boxes.push((r.rect.intersect(clip), texts.len())),
            _ => {}
        }
    }

    /// Texts that go out of their button or card, get cut at the sides, overlap another or are covered by something.
    fn overflows(shapes: &[ClippedShape]) -> Vec<String> {
        let (mut texts, mut boxes) = (Vec::new(), Vec::new());
        shapes.iter().for_each(|s| flatten_shape(&s.shape, s.clip_rect, &mut texts, &mut boxes));
        let mut bad = Vec::new();
        for (i, (text, r, clip)) in texts.iter().enumerate() {
            if r.left() < clip.left() - 1. || r.right() > clip.right() + 1. {
                // Text fields scroll inside.
                if clip.height() < 40. {
                    continue;
                }
                bad.push(format!("cut: {text:?} {r:?}"));
            }
            // What the edge of a scrolling list covers does not count.
            let r = &r.intersect(Rect::from_x_y_ranges(r.x_range(), clip.y_range()));
            for (b, _) in boxes.iter().filter(|(b, _)| r.height() > 3. && b.contains(r.center()) && !b.expand(1.).contains_rect(*r)) {
                bad.push(format!("out of its box: {text:?} {r:?} of {b:?}"));
            }
            // What is drawn later goes on top. If it covers it entirely it is a window on top, on purpose.
            for b in boxes.iter().filter(|(b, after)| *after > i && !b.contains_rect(*r)).map(|(b, _)| b.intersect(*r)) {
                if b.width() > 1. && b.height() > 3. {
                    bad.push(format!("covered: {text:?} {r:?} by {b:?}"));
                }
            }
            for (other, o, _) in &texts[..i] {
                let both = r.intersect(*o);
                if both.width() > 1. && both.height() > 3. {
                    bad.push(format!("overlapping: {text:?} and {other:?}"));
                }
            }
        }
        bad
    }

    #[test]
    fn no_text_overflows() {
        // The language is shared by all the tests: this waits its turn.
        let _home = document::tests::Home::fresh();
        let mut bad = Vec::new();
        for (language, _) in i18n::LANGUAGES {
            i18n::set(language);
            bad.extend(panel_overflows().into_iter().map(|e| format!("{language}, {e}")));
        }
        i18n::set("en");
        assert!(bad.is_empty(), "{} overflows:\n{}", bad.len(), bad.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    }

    fn panel_overflows() -> Vec<String> {
        let ctx = egui::Context::default();
        let mut bad = Vec::new();
        for page in [Page::Wallpapers, Page::Gallery, Page::Change, Page::Performance, Page::Settings] {
            for case in 0..6 {
                for width in [640., 700., 780., 900., 1000., 1280., 1920.] {
                    let mut p = Panel::new(&ctx);
                    (p.page, p.config, p.broken_config) = (page, Config::default(), None);
                    p.wallpapers = [("lake", "Aurora lake"), ("a", LONG), ("b", UNBROKEN)].map(|(a, b)| (a.into(), b.into())).into();
                    p.monitors = vec![("DP-2".into(), "LC27T55, 1920 × 1080".into()), ("HDMI-A-1".into(), format!("{UNBROKEN}, 3840 × 2160"))];
                    p.state = State { running: case != 1, at_login: true, cpu_ns: Some(1), memory: Some(536_870_912) };
                    p.config.change = [Change::Never, Change::Turns, Change::Schedule][case % 3];
                    p.config.schedule = ["07:00", "20:00"].map(|t| Slot { from: t.into(), wallpaper: if case == 2 { UNBROKEN } else { "a" }.into() }).into();
                    if case > 2 {
                        p.monitor = Some("HDMI-A-1".into());
                        p.config.monitor_wallpapers.insert("HDMI-A-1".into(), "a".into());
                    }
                    p.newer = Some("0.10.12".into());
                    let entry = |id: &str, name: &str| Entry { id: id.into(), name: name.into(), description: LONG.into(), author: UNBROKEN.into(), license: "CC BY-SA 4.0".into(), files: vec![] };
                    p.gallery = Some(if case == 4 { Err(format!("curl: {UNBROKEN} {LONG}")) } else { Ok(vec![entry("lake", "Adrift"), entry("a", LONG), entry("z", UNBROKEN)]) });
                    if case == 2 {
                        p.getting = "z".into();
                    }
                    p.cpu = Some(100.4);
                    p.notice = Status { cpu: Some(100), gpu: (case != 2).then_some(100), pause: [None, None, Some("cpu"), Some("gpu"), Some("game"), None][case].map(Into::into), pid: 1 };
                    match case {
                        1 => p.wallpapers.clear(),
                        2 => (p.error, p.adding) = (Some(tr!("Could not add the wallpaper: {0}", format!("/home/{UNBROKEN}/{UNBROKEN}.gif: {LONG}"))), true),
                        3 => p.broken_config = Some(format!("/home/{UNBROKEN}/config.toml:\nTOML parse error at line 1, column 7\n{LONG}")),
                        4 => (p.fresh, p.sharing) = (Some("/x".into()), true),
                        5 => p.say(tr!("Now showing “{0}”", LONG)),
                        _ => {}
                    }
                    let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(width, 2400.))), ..Default::default() };
                    let mut shapes = Vec::new();
                    // egui settles the size of some things on the second frame.
                    for _ in 0..3 {
                        let mut out = ctx.run_ui(input(), |ui| p.paint(ui));
                        out.textures_delta.clear();
                        shapes = out.shapes;
                    }
                    bad.extend(overflows(&shapes).into_iter().map(|e| format!("page {}, case {case}, width {width}: {e}", page as u8)));
                    // The confirmation covers the page on purpose: it is checked separately.
                    if case == 0 && page == Page::Wallpapers {
                        p.to_delete = Some(("b".into(), UNBROKEN.into()));
                        for _ in 0..3 {
                            let mut out = ctx.run_ui(input(), |ui| {
                                let ctx = ui.ctx().clone();
                                p.confirm(&ctx);
                            });
                            out.textures_delta.clear();
                            shapes = out.shapes;
                        }
                        bad.extend(overflows(&shapes).into_iter().map(|e| format!("confirm, width {width}: {e}")));
                    }
                }
            }
        }
        bad
    }

    #[test]
    fn tables_are_translated() {
        let texts = SMOOTHNESS.iter().chain(&DETAIL).flat_map(|s| [s.1, s.2]).chain(change::CHANGES.iter().flat_map(|c| [c.1, c.2])).chain(change::EVERY.iter().map(|e| e.1));
        texts.for_each(|t| assert!(i18n::missing(t).is_empty(), "{t}"));
    }

    #[test]
    fn adding_a_wallpaper_does_not_erase_broken_settings() {
        let _home = document::tests::Home::fresh();
        let file = vitral::config::config_file();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        for (text, saved) in [("fps = 60\nbrightness = \"broken", false), ("fps = 60", true)] {
            std::fs::write(&file, text).unwrap();
            let mut p = Panel::new(&egui::Context::default());
            p.sender.send(Event::Added(Ok(Some("new".into())))).unwrap();
            p.receive();
            p.save();
            let now = std::fs::read_to_string(&file).unwrap();
            assert_eq!((now != text, now.contains("\"new\"")), (saved, saved), "{now}");
        }
    }

    #[test]
    fn editor_texts_never_overflow() {
        let _home = document::tests::Home::fresh();
        let mut bad = Vec::new();
        for (language, _) in i18n::LANGUAGES {
            i18n::set(language);
            bad.extend(editor_overflows().into_iter().map(|e| format!("{language}, {e}")));
        }
        i18n::set("en");
        assert!(bad.is_empty(), "{} overflows:\n{}", bad.len(), bad.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    }

    fn editor_overflows() -> Vec<String> {
        let mut bad = Vec::new();
        let ctx = egui::Context::default();
        let t = theme::apply(&ctx);
        let mut doc = Document::blank().unwrap();
        document::catalog().iter().for_each(|p| assert!(doc.piece(&p.dir).is_ok()));
        std::fs::write(doc.dir.join("a.svg"), "<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/>").unwrap();
        for layer in [
            "type = 'character'\nx = 1\ny = 1\nwidth = 50\nzone = [1, 1, 9, 9]\nstate = [{ when = 'rest', file = 'a.svg' }, { when = 'music', file = 'a.svg' }]",
            "type = 'object'\nfiles = ['a.svg', 'a.svg']\narea = [1, 1, 9, 9]",
            "type = 'image'\nfile = 'a.svg'",
            "type = 'button'\nzone = [1, 1, 9, 9]\nemits = 'x'",
            "type = 'light'\ncenter = [1, 1]\nradius = [9, 9]\ncolor = [1, 1, 1]",
        ] {
            doc.add(toml::from_str(layer).unwrap());
        }
        let count = doc.layers().len();
        for i in 0..count {
            let long = if i % 2 == 0 { LONG } else { UNBROKEN };
            doc.layer_mut(i).unwrap().insert("name".into(), long.into());
        }
        let mut editor = Editor::new(doc);
        let mut preview = Preview::default();
        for width in [640., 800., 1059., 1100., 1920.] {
            for i in 0..=count + 1 {
                // At the end, with nothing selected, and the catalog alone: it covers the rest on purpose.
                let catalog = i == count + 1;
                // The toast floats over the frame of the selected layer, so it is checked without it.
                editor.test_state((i < count).then_some(i), if i == count { UNBROKEN } else { "" });
                let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(width, if catalog { 700. } else { 3600. }))), ..Default::default() };
                let mut shapes = Vec::new();
                for _ in 0..3 {
                    let mut out = ctx.run_ui(input(), |ui| {
                        if catalog {
                            let ctx = ui.ctx().clone();
                            editor.catalog(&ctx, t);
                        } else {
                            editor.paint(ui, t, &mut preview);
                        }
                    });
                    out.textures_delta.clear();
                    shapes = out.shapes;
                }
                bad.extend(overflows(&shapes).into_iter().map(|e| format!("width {width}, layer {i}: {e}")));
            }
        }
        editor.test_state(None, "");
        bad
    }
}
