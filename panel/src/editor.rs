//! The wallpaper editor: layers on the left, preview in the center and options on the right.
use crate::platform::{Desktop, Dialogs, Os};
use crate::{
    fields::{self, STATE, GROUPS, Request},
    document::{self, Document, Piece, catalog, real},
    system,
    theme::{Theme, strong, mix},
    preview::{Sound, Preview},
};
use eframe::egui::{self, Align, Color32, CornerRadius, Key, Layout, Modifiers, Pos2, Rect, RichText, Role, Sense, Stroke, StrokeKind, TextureHandle, Ui, WidgetInfo, pos2, vec2};
use egui_phosphor::regular as glyph;
use std::{
    collections::HashMap,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::{Duration, Instant},
};
use vitral::{i18n, tr, install, effect::TEMPLATE, import::Cut};
use toml::{Table, Value};

/// Narrower than this, layers and options share one side.
const WIDE: f32 = 1060.;
const SIDE: f32 = 300.;
/// Half the side of the draggable corners, in points.
const CORNER: f32 = 6.;
/// How close it must be to snap to the center or the edge, in points.
const SNAP: f32 = 7.;
const SECTIONS: [(&str, &str); 6] = [("backgrounds", "Animated backgrounds"), ("weather", "Weather and mood"), ("music", "Music"), ("interactive", "Things to click"), ("text", "Text"), ("mine", "Your pieces")];

/// What the editor tells the panel on each frame.
#[derive(Default)]
pub struct Output {
    /// It was saved in this folder; `true` to set it as the wallpaper now.
    pub saved: Option<(String, bool)>,
    pub close: bool,
}

/// Where the file being chosen will go.
#[derive(Clone)]
enum Target {
    Layer,
    /// Layer, character animation, key and place in the list.
    Field(usize, Option<usize>, &'static str, Option<usize>),
    Animation(usize),
}

enum Incoming {
    File(Target, Result<Option<String>, String>),
    Mini(String, image::RgbaImage),
}

struct Drag {
    layer: usize,
    /// The corner that was grabbed (0 left or top, 1 right or bottom); without it the whole layer moves.
    corner: Option<[usize; 2]>,
    original: Table,
    bounds: [f32; 4],
    from: [f32; 2],
}

#[derive(PartialEq, Clone, Copy)]
enum Dialog {
    None,
    Catalog,
    Leave,
}

pub struct Editor {
    doc: Document,
    selected: Option<usize>,
    testing: bool,
    dialog: Dialog,
    /// After asking, the whole panel must close, not just the editor.
    close_all: bool,
    code: Option<String>,
    drag: Option<Drag>,
    guides: [Option<f32>; 2],
    /// Where each layer ended up on the last frame, to show it in numbers.
    layer_bounds: Vec<Option<[f32; 4]>>,
    pieces: Vec<Piece>,
    thumbs: HashMap<String, Option<TextureHandle>>,
    busy: bool,
    error: Option<String>,
    notice: Option<(String, Instant)>,
    receiver: Receiver<Incoming>,
    sender: Sender<Incoming>,
}

fn name_of(layer: &Table) -> String {
    let own = layer.get("name").and_then(Value::as_str).filter(|n| !n.is_empty());
    let first = layer.get("files").and_then(|a| a.get(0));
    let file = layer.get("file").or(first).or(layer.get("action")).or(layer.get("emits").filter(|_| document::kind(layer) == "button")).and_then(Value::as_str).map(|f| f.rsplit('/').next().unwrap_or(f).split('.').next().unwrap_or(f));
    let kind = i18n::tr(fields::describe(document::kind(layer)).1);
    own.map(Into::into).or(file.map(|f| format!("{kind}: {f}"))).unwrap_or(kind.into())
}

fn parse_table(text: &str) -> Table {
    toml::from_str(text).expect("template")
}

pub fn with_icon(name: &str, tex: &str) -> String {
    format!("{name}  {tex}")
}

impl Editor {
    pub fn new(doc: Document) -> Self {
        let (sender, receiver) = channel();
        Editor {
            doc,
            selected: None,
            testing: false,
            dialog: Dialog::None,
            close_all: false,
            code: None,
            drag: None,
            guides: [None; 2],
            layer_bounds: Vec::new(),
            pieces: Vec::new(),
            thumbs: HashMap::new(),
            busy: false,
            error: None,
            notice: None,
            receiver,
            sender,
        }
    }

    #[cfg(test)]
    pub fn test_state(&mut self, selected: Option<usize>, notice: &str) {
        (self.selected, self.dialog, self.pieces) = (selected, Dialog::None, catalog());
        self.notice = None;
        if !notice.is_empty() {
            self.say(notice);
        }
    }

    fn say(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    fn choose(&mut self, ctx: &egui::Context, to: Target, cut: Cut) {
        self.busy = true;
        let (tx, ctx, dir) = (self.sender.clone(), ctx.clone(), self.doc.dir.clone());
        thread::spawn(move || {
            let file = Os::choose_file(tr!("Choose an image, a GIF or a video"), system::IMAGES).and_then(|f| f.map(|f| install::bring(f.as_ref(), &dir, cut)).transpose());
            let _ = tx.send(Incoming::File(to, file));
            ctx.request_repaint();
        });
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.receiver.try_recv() {
            match m {
                Incoming::Mini(key, img) => {
                    let pixels = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img);
                    let tex = ctx.load_texture(&key, pixels, egui::TextureOptions::LINEAR);
                    self.thumbs.insert(key, Some(tex));
                }
                Incoming::File(to, result) => {
                    self.busy = false;
                    match result {
                        Ok(None) => {}
                        Ok(Some(name)) => {
                            self.doc.brought(&name);
                            self.place_file(to, name);
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
            }
        }
    }

    fn place_file(&mut self, to: Target, name: String) {
        self.doc.commit();
        match to {
            Target::Layer => {
                let mut layer = parse_table("type = \"image\"");
                layer.insert("file".into(), name.clone().into());
                if let Ok(a) = vitral::asset::Asset::load(&self.doc.dir.join(&name)) {
                    let area = fit_area(a.canvas.map(|v| v as f32), self.doc.size());
                    layer.insert("area".into(), Value::Array(area.iter().map(|v| real(v.round() as f64)).collect()));
                }
                self.selected = Some(self.doc.add(layer));
            }
            Target::Animation(layer) => {
                let mut state = parse_table("when = \"music\"");
                state.insert("file".into(), name.into());
                if let Some(Value::Array(a)) = self.doc.layer_mut(layer).and_then(|c| c.get_mut("state")) {
                    a.push(Value::Table(state));
                }
            }
            Target::Field(layer, state, key, at) => {
                let Some(mut t) = self.doc.layer_mut(layer) else { return };
                if let Some(i) = state {
                    let Some(s) = t.get_mut("state").and_then(|e| e.get_mut(i)).and_then(Value::as_table_mut) else { return };
                    t = s;
                }
                match (at, t.get_mut(key)) {
                    (Some(i), Some(Value::Array(a))) if i < a.len() => a[i] = name.into(),
                    (Some(_), Some(Value::Array(a))) => a.push(name.into()),
                    _ => drop(t.insert(key.into(), name.into())),
                }
            }
        }
        self.doc.commit();
    }

    pub fn paint(&mut self, ui: &mut Ui, t: Theme, preview: &mut Preview) -> Output {
        let ctx = ui.ctx().clone();
        self.receive(&ctx);
        let mut out = Output::default();
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.doc.dirty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                (self.dialog, self.close_all) = (Dialog::Leave, true);
            } else {
                self.doc.discard();
            }
        }
        if self.busy {
            // The file being chosen goes to a layer by its number: nothing may move until it arrives.
            ui.disable();
        } else if self.dialog == Dialog::None {
            self.shortcuts(&ctx, &mut out);
        }

        let bar = egui::Frame::new().fill(t.toolbar).inner_margin(egui::Margin::symmetric(14, 9));
        egui::Panel::top("editor-bar").frame(bar).show(ui, |ui| self.toolbar(ui, t, preview, &mut out));
        // On the right, room for the scroll bar so it does not cover the controls.
        let side = egui::Frame::new().fill(t.toolbar).inner_margin(egui::Margin { left: 12, right: 2, top: 10, bottom: 10 });
        let room = |ui: &mut Ui| ui.set_width(ui.available_width() - 10.);
        if ui.available_width() >= WIDE {
            egui::Panel::left("editor-layers").exact_size(250.).resizable(false).frame(side).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    room(ui);
                    self.layers(ui, t);
                });
            });
            egui::Panel::right("editor-options").exact_size(SIDE).resizable(false).frame(side).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt(self.selected).auto_shrink(false).show(ui, |ui| {
                    room(ui);
                    self.options(ui, t);
                });
            });
        } else {
            egui::Panel::right("editor-all").exact_size(SIDE).resizable(false).frame(side).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    room(ui);
                    self.layers(ui, t);
                    ui.add_space(10.);
                    ui.separator();
                    self.options(ui, t);
                });
            });
        }
        if let Some(name) = self.code.clone() {
            let frame = egui::Frame::new().fill(t.toolbar).inner_margin(egui::Margin::symmetric(14, 10));
            egui::Panel::bottom("editor-code").default_size(280.).size_range(160.0..=520.).resizable(true).frame(frame).show(ui, |ui| self.code_editor(ui, t, &name));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(t.background).inner_margin(16)).show(ui, |ui| self.canvas(ui, t, preview));

        match self.dialog {
            Dialog::Catalog => self.catalog(&ctx, t),
            Dialog::Leave => self.leave(&ctx, t, &mut out),
            Dialog::None => {}
        }
        self.doc.settle(self.drag.is_none() && !ctx.input(|i| i.pointer.any_down()));
        // Code is tried once typing stops; everything else, right away.
        let writing = self.code.is_some() && self.doc.unsettled() && self.doc.idle_for() < Duration::from_millis(300);
        if !writing {
            preview.show(&self.doc.current, &self.doc.dir);
        }
        let calm = ctx.input(|i| i.focused);
        ctx.request_repaint_after(Duration::from_millis(if calm { 33 } else { 100 }));
        if out.close {
            self.doc.discard();
            if self.close_all {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        out
    }

    fn save(&mut self, apply: bool, out: &mut Output) -> bool {
        match self.doc.save() {
            Ok(id) => {
                self.error = None;
                self.say(if apply { tr!("Saved and applied") } else { tr!("Saved") });
                out.saved = Some((id, apply));
                true
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }

    fn leave_or_ask(&mut self, out: &mut Output) {
        if self.doc.dirty() {
            (self.dialog, self.close_all) = (Dialog::Leave, false);
        } else {
            out.close = true;
        }
    }

    fn undo(&mut self, back: bool) {
        if back { self.doc.undo() } else { self.doc.redo() }
        self.selected = self.selected.filter(|i| *i < self.doc.layers().len());
        self.code = self.code.take().filter(|c| self.doc.code(c).is_ok());
    }

    fn shortcuts(&mut self, ctx: &egui::Context, out: &mut Output) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
            self.save(false, out);
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let key = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || key(Modifiers::COMMAND, Key::Y) {
            self.undo(false);
        } else if key(Modifiers::COMMAND, Key::Z) {
            self.undo(true);
        }
        let Some(i) = self.selected else { return };
        if key(Modifiers::NONE, Key::Delete) {
            self.remove(i);
        } else if key(Modifiers::COMMAND, Key::D) {
            self.duplicate(i);
        } else if key(Modifiers::NONE, Key::Escape) {
            self.selected = None;
        }
    }

    fn remove(&mut self, i: usize) {
        self.doc.commit();
        self.doc.remove(i);
        self.doc.commit();
        self.selected = None;
        self.say(tr!("Layer deleted. Ctrl+Z brings it back"));
    }

    fn duplicate(&mut self, i: usize) {
        self.doc.commit();
        self.selected = self.doc.duplicate(i);
        self.doc.commit();
    }

    fn toolbar(&mut self, ui: &mut Ui, t: Theme, preview: &mut Preview, out: &mut Output) {
        // If it does not fit in one row, the preview controls go down to a second one.
        let wide = ui.available_width() >= 960.;
        ui.horizontal(|ui| {
            ui.set_height(40.);
            if ui.button(with_icon(glyph::ARROW_LEFT, tr!("Wallpapers"))).clicked() {
                self.leave_or_ask(out);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(t.primary(tr!("Set as wallpaper").into())).on_hover_text(tr!("Saves it and puts it on your desktop")).clicked() {
                    self.save(true, out);
                }
                let dirty = self.doc.dirty() || self.doc.id.is_none();
                if ui.add_enabled(dirty, egui::Button::new(if dirty { tr!("Save") } else { tr!("Saved") }).min_size(vec2(96., 40.))).on_hover_text("Ctrl+S").clicked() {
                    self.save(false, out);
                }
                if wide {
                    ui.add_space(4.);
                    ui.allocate_ui_with_layout(vec2(400., 40.), Layout::left_to_right(Align::Center), |ui| self.controls(ui, t, preview));
                }
                let mut name = self.doc.name().to_string();
                let edit = egui::TextEdit::singleline(&mut name).hint_text(tr!("Wallpaper name")).margin(vec2(10., 9.)).desired_width(ui.available_width() - 20.);
                let r = ui.add(edit);
                r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, tr!("Wallpaper name")));
                if r.changed() {
                    self.doc.current.table.insert("name".into(), name.into());
                }
            });
        });
        if !wide {
            ui.horizontal(|ui| self.controls(ui, t, preview));
        }
    }

    fn controls(&mut self, ui: &mut Ui, t: Theme, preview: &mut Preview) {
        let (back, forward) = self.doc.can();
        if t.icon_button(ui, glyph::ARROW_COUNTER_CLOCKWISE, tr!("Undo"), back) {
            self.undo(true);
        }
        if t.icon_button(ui, glyph::ARROW_CLOCKWISE, tr!("Redo"), forward) {
            self.undo(false);
        }
        let sounds = [(Sound::Silence, tr!("Silence")), (Sound::Music, tr!("With music")), (Sound::Party, tr!("Loud music")), (Sound::Real, tr!("What is playing"))];
        let now = sounds.iter().find(|s| s.0 == preview.sound).unwrap().1;
        let list = egui::ComboBox::from_id_salt("sound").width(168.).selected_text(with_icon(glyph::MUSIC_NOTE, now)).show_ui(ui, |ui| {
            for (kind, name) in sounds {
                if t.list_row(ui, preview.sound == kind, name) {
                    preview.sound = kind;
                }
            }
        });
        list.response.on_hover_text(tr!("The music the preview pretends to hear"));
        let (icon, name) = if self.testing { (glyph::STOP, tr!("Finish")) } else { (glyph::PLAY, tr!("Try it")) };
        let button = if self.testing { t.primary(with_icon(icon, name)) } else { egui::Button::new(with_icon(icon, name)) }.min_size(vec2(112., 40.));
        if ui.add(button).on_hover_text(tr!("The mouse works as it does on the desktop")).clicked() {
            self.testing = !self.testing;
            self.drag = None;
        }
    }

    fn layers(&mut self, ui: &mut Ui, t: Theme) {
        ui.horizontal(|ui| {
            ui.label(strong(tr!("Layers"), 17.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.busy {
                    ui.add(egui::Spinner::new().size(18.).color(t.accent));
                } else if ui.add(t.primary(with_icon(glyph::PLUS, tr!("Add")))).clicked() {
                    self.open_catalog(ui.ctx());
                }
            });
        });
        ui.add_space(4.);
        if self.doc.layers().is_empty() {
            t.note(ui, tr!("Nothing here yet. Use “Add” for an image, an effect or text."));
        }
        ui.spacing_mut().item_spacing.y = 3.;
        let mut hide = None;
        // Top of the list is the front of the wallpaper, as in any image editor.
        for i in (0..self.doc.layers().len()).rev() {
            let Some(layer) = self.doc.layer(i) else { continue };
            let (icon, _, _) = fields::describe(document::kind(layer));
            let (name, hidden) = (name_of(layer), layer.get("hidden").and_then(Value::as_bool) == Some(true));
            let on = self.selected == Some(i);
            let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::click());
            r.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, tr!("Layer {0}", name)));
            if on || r.hovered() {
                ui.painter().rect_filled(rect, CornerRadius::same(8), if on { mix(t.toolbar, t.accent, 0.18) } else { mix(t.toolbar, t.text, 0.07) });
            }
            t.focus_ring(ui, &r, rect.shrink(2.), 8);
            let color = if hidden { t.muted } else if on { t.accent_text } else { t.text };
            ui.painter().text(rect.left_center() + vec2(10., 0.), egui::Align2::LEFT_CENTER, icon, egui::FontId::proportional(18.), color);
            let mut row = ui.new_child(egui::UiBuilder::new().id_salt(i).max_rect(Rect::from_min_max(rect.min + vec2(38., 0.), rect.max - vec2(3., 0.))).layout(Layout::right_to_left(Align::Center)));
            row.style_mut().interaction.selectable_labels = false;
            let (eye, verb) = if hidden { (glyph::EYE_SLASH, tr!("Show")) } else { (glyph::EYE, tr!("Hide")) };
            if t.icon_button(&mut row, eye, &format!("{verb} {name}"), true) {
                hide = Some((i, !hidden));
            }
            row.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(&name).size(14.).color(color)).truncate()));
            if r.clicked() {
                self.selected = if on { None } else { Some(i) };
            }
        }
        if let Some((i, hidden)) = hide {
            let layer = self.doc.layer_mut(i).unwrap();
            if hidden { drop(layer.insert("hidden".into(), true.into())) } else { drop(layer.remove("hidden")) }
        }
    }

    fn options(&mut self, ui: &mut Ui, t: Theme) {
        ui.spacing_mut().item_spacing.y = 6.;
        match self.selected.filter(|i| self.doc.layer(*i).is_some()) {
            Some(i) => self.layer_options(ui, t, i),
            None => self.wallpaper_options(ui, t),
        }
    }

    fn wallpaper_options(&mut self, ui: &mut Ui, t: Theme) {
        ui.label(strong(tr!("The wallpaper"), 17.));
        t.note(ui, tr!("Choose a layer to change it, or drag it in the preview."));
        ui.add_space(8.);
        ui.label(RichText::new(tr!("Canvas size")).size(14.));
        let mut size = self.doc.size().map(f64::from);
        if fields::number_pair(ui, &[tr!("width"), tr!("height")], &mut size, 64.0..=7680.) {
            self.doc.current.table.insert("size".into(), Value::Array(size.iter().map(|v| real(v.round())).collect()));
        }
        let mut sharp = self.doc.current.table.get("pixelated").and_then(Value::as_bool) == Some(true);
        if t.toggle_row(ui, tr!("Pixel art"), tr!("Small images are enlarged with sharp pixels."), &mut sharp) {
            self.doc.current.table.insert("pixelated".into(), sharp.into());
        }
        ui.add_space(8.);
        let all: Vec<usize> = (0..self.doc.layers().len()).collect();
        if ui.add_enabled(!all.is_empty(), egui::Button::new(tr!("Save everything as a piece"))).on_hover_text(tr!("To use all these layers together in another wallpaper")).clicked() {
            self.make_piece(self.doc.name().to_string(), &all);
        }
    }

    fn make_piece(&mut self, name: String, which: &[usize]) {
        match self.doc.save_piece(&name, which) {
            Ok(()) => self.say(tr!("“{0}” is now in “Add”, under your pieces", name)),
            Err(e) => self.error = Some(tr!("Could not save the piece: {0}", e)),
        }
    }

    fn layer_options(&mut self, ui: &mut Ui, t: Theme, i: usize) {
        let mut layer = self.doc.layer(i).unwrap().clone();
        let kind = document::kind(&layer).to_string();
        let (icon, title, fields) = fields::describe(&kind);
        ui.label(strong(with_icon(icon, i18n::tr(title)), 17.));
        let (mut up, mut down, mut copy, mut out, mut piece) = (false, false, false, false, false);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            up = t.icon_button(ui, glyph::ARROW_UP, tr!("Bring forward"), i + 1 < self.doc.layers().len());
            down = t.icon_button(ui, glyph::ARROW_DOWN, tr!("Send back"), i > 0);
            copy = t.icon_button(ui, glyph::COPY, tr!("Duplicate"), true);
            piece = t.icon_button(ui, glyph::PUZZLE_PIECE, tr!("Save as a piece"), true);
            out = t.icon_button(ui, glyph::TRASH, tr!("Delete the layer"), true);
        });
        let id = ui.label(RichText::new(tr!("Name")).size(14.)).id;
        let mut name = layer.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
        if ui.add(egui::TextEdit::singleline(&mut name).hint_text(name_of(&layer)).desired_width(f32::INFINITY).margin(vec2(10., 8.))).labelled_by(id).changed() {
            if name.is_empty() { drop(layer.remove("name")) } else { drop(layer.insert("name".into(), name.into())) }
        }
        let signals = self.doc.signals();
        let mut asks = None;
        for f in fields::in_group(fields, "") {
            asks = fields::field(ui, t, f, &mut layer, &signals).or(asks);
        }
        // When the clock is turned on, any other text does not tell the time: replace it.
        let clock = |c: &Table| c.get("clock").and_then(Value::as_bool) == Some(true);
        if clock(&layer) && !self.doc.layer(i).is_some_and(clock) && !layer.get("text").and_then(Value::as_str).is_some_and(|t| t.contains('%')) {
            layer.insert("text".into(), "%H:%M".into());
        }
        if kind == "effect" {
            let file = layer.get("file").and_then(Value::as_str).unwrap_or_default().to_string();
            let result = self.doc.code(&file).and_then(|code| fields::effect_settings(ui, &code, &mut layer));
            if let Err(e) = result {
                ui.label(RichText::new(e).size(13.).color(t.error));
            }
            ui.add_space(4.);
            if ui.button(with_icon(glyph::CODE, tr!("Edit the code"))).clicked() {
                self.code = Some(file);
            }
        }
        if kind == "character" {
            asks = self.animations(ui, t, i, &mut layer, &signals).or(asks);
        }
        self.position(ui, i, &kind, &mut layer);
        for group in GROUPS.iter().skip(1) {
            if fields::in_group(fields, group).next().is_some() {
                egui::CollapsingHeader::new(strong(i18n::tr(group), 14.5)).id_salt((*group, kind.as_str())).show_unindented(ui, |ui| {
                    for f in fields::in_group(fields, group) {
                        asks = fields::field(ui, t, f, &mut layer, &signals).or(asks.take());
                    }
                });
            }
        }
        if Some(&layer) != self.doc.layer(i) {
            *self.doc.layer_mut(i).unwrap() = layer.clone();
        }
        if let Some(Request::File(key, at)) = asks {
            self.choose(ui.ctx(), Target::Field(i, None, key, at), Cut::Nothing);
        }
        if up || down {
            let other = if up { i + 1 } else { i - 1 };
            self.doc.commit();
            if self.doc.swap(i, other) {
                self.selected = Some(other);
            }
            self.doc.commit();
        }
        if copy {
            self.duplicate(i);
        }
        if piece {
            self.make_piece(name_of(&layer), &[i]);
        }
        if out {
            self.remove(i);
        }
    }

    fn animations(&mut self, ui: &mut Ui, t: Theme, i: usize, layer: &mut Table, signals: &[String]) -> Option<Request> {
        ui.add_space(6.);
        ui.label(strong(tr!("Animations"), 14.5));
        t.note(ui, tr!("With several of the same kind, it alternates between them."));
        let mut out = None;
        let states = layer.get_mut("state").and_then(Value::as_array_mut)?;
        // Without one for calm, the engine does not know what to show.
        let calm = states.iter().filter(|s| s.get("when").and_then(Value::as_str) == Some("rest")).count();
        for (n, s) in states.iter_mut().enumerate() {
            let Some(s) = s.as_table_mut() else { continue };
            let rest = s.get("when").and_then(Value::as_str) == Some("rest");
            let file = s.get("file").and_then(Value::as_str).unwrap_or_default().split('.').next().unwrap_or_default().to_string();
            egui::CollapsingHeader::new(RichText::new(format!("{}. {file}", n + 1)).size(14.)).id_salt(("state", n)).show(ui, |ui| {
                for f in STATE {
                    if let Some(Request::File(key, _)) = fields::field(ui, t, f, s, signals) {
                        self.choose(ui.ctx(), Target::Field(i, Some(n), key, None), Cut::Nothing);
                    }
                }
                let last = rest && calm == 1;
                let r = ui.add_enabled(!last, egui::Button::new(with_icon(glyph::TRASH, tr!("Remove"))));
                if r.on_disabled_hover_text(tr!("At least one “At rest” is needed")).clicked() {
                    out = Some(n);
                }
            });
        }
        if let Some(n) = out {
            states.remove(n);
        }
        if ui.button(with_icon(glyph::PLUS, tr!("Add animation"))).clicked() {
            self.choose(ui.ctx(), Target::Animation(i), Cut::Nothing);
        }
        None
    }

    /// Position and size in numbers: the same as dragging, for those who cannot or want to be exact.
    fn position(&mut self, ui: &mut Ui, i: usize, kind: &str, layer: &mut Table) {
        let Some(now) = self.layer_bounds.get(i).copied().flatten().filter(|_| document::movable(kind)) else { return };
        ui.add_space(6.);
        ui.label(strong(tr!("Position and size"), 14.5));
        let mut v = now.map(f64::from);
        let moved = fields::number_pair(ui, &["x", "y"], &mut v[..2], -20000.0..=20000.);
        let (w, h) = (v[2], v[3]);
        let sized = fields::number_pair(ui, &[tr!("width"), tr!("height")], &mut v[2..], 4.0..=20000.);
        if sized && document::proportional(kind) {
            if v[2] != w { v[3] = h * v[2] / w } else { v[2] = w * v[3] / h }
        }
        let mut to = v.map(|v| v as f32);
        let mut set = moved || sized;
        ui.horizontal_wrapped(|ui| {
            let [w, h] = self.doc.size();
            if matches!(kind, "image" | "effect") && ui.button(tr!("Fill")).on_hover_text(tr!("Covers the whole wallpaper")).clicked() {
                let k = if kind == "effect" { [w / now[2], h / now[3]] } else { [(w / now[2]).max(h / now[3]); 2] };
                let size = [now[2] * k[0], now[3] * k[1]];
                (to, set) = ([(w - size[0]) / 2., (h - size[1]) / 2., size[0], size[1]], true);
            }
            if ui.button(tr!("Center")).clicked() {
                (to, set) = ([(w - now[2]) / 2., (h - now[3]) / 2., now[2], now[3]], true);
            }
        });
        if set {
            *layer = document::move_to(layer, now, to);
        }
    }

    fn code_editor(&mut self, ui: &mut Ui, t: Theme, name: &str) {
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(strong(with_icon(glyph::CODE, name), 15.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| close = ui.button(tr!("Close")).clicked());
        });
        match self.doc.code(name) {
            Ok(mut code) => {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    let edit = egui::TextEdit::multiline(&mut code).code_editor().desired_width(f32::INFINITY).desired_rows(12);
                    let r = ui.add(edit);
                    r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, tr!("Effect code")));
                    if r.changed() {
                        self.doc.current.codes.insert(name.into(), code);
                    }
                });
            }
            Err(e) => drop(ui.label(RichText::new(e).color(t.error))),
        }
        if close {
            self.code = None;
        }
    }

    fn canvas(&mut self, ui: &mut Ui, t: Theme, preview: &mut Preview) {
        let [w, h] = self.doc.size();
        let error = self.error.clone().or(preview.error().filter(|_| preview.up_to_date(&self.doc.current)));
        if let Some(e) = error {
            let frame = egui::Frame::new().fill(mix(t.background, t.error, 0.12)).stroke(Stroke::new(1., t.error)).corner_radius(10).inner_margin(12);
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical().max_height(110.).show(ui, |ui| ui.add(egui::Label::new(with_icon(glyph::WARNING, &e)).wrap()));
                if self.error.is_some() && ui.button(tr!("Close")).clicked() {
                    self.error = None;
                }
            });
        }
        let note = if self.testing { tr!("Trying it: the mouse works as it does on the desktop.") } else { tr!("Drag to move and use the corners to resize. The arrow keys move one pixel at a time.") };
        t.note(ui, note);
        let room = ui.available_rect_before_wrap();
        let k = (room.width() / w).min(room.height() / h).max(0.01);
        let rect = Rect::from_center_size(pos2(room.center().x, room.top() + h * k / 2.), vec2(w, h) * k);
        let r = ui.allocate_rect(rect, Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Image, true, tr!("Preview")));
        ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
        preview.paint(ui, rect);
        self.layer_bounds = (0..self.doc.layers().len()).map(|i| preview.bounds(i)).collect();
        let to_scene = |p: Pos2| [(p.x - rect.left()) / k, (p.y - rect.top()) / k];
        if self.testing {
            preview.mouse(r.hover_pos().map(to_scene));
            if let Some(p) = r.interact_pointer_pos().filter(|_| r.clicked()) {
                match preview.click(to_scene(p)) {
                    Some(vitral::scene::Action::PauseMusic) => self.say(tr!("On the desktop, this pauses the music")),
                    Some(vitral::scene::Action::NextTrack) => self.say(tr!("On the desktop, this skips to the next song")),
                    None => {}
                }
            }
        } else {
            preview.mouse(None);
            self.direct_edit(ui, t, preview, &r, rect, k);
        }
        ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1., if self.testing { t.accent } else { t.border }), StrokeKind::Outside);
        self.toast(ui, t, rect);
    }

    /// Select, move and resize layers over the preview.
    fn direct_edit(&mut self, ui: &mut Ui, t: Theme, preview: &Preview, r: &egui::Response, rect: Rect, k: f32) {
        let to_scene = |p: Pos2| [(p.x - rect.left()) / k, (p.y - rect.top()) / k];
        let to_screen = |[x, y, w, h]: [f32; 4]| Rect::from_min_size(rect.min + vec2(x, y) * k, vec2(w, h) * k);
        let size = self.doc.size();
        let movable = |d: &Document, i: usize| d.layer(i).is_some_and(|c| document::movable(document::kind(c)));
        let corner = |b: Rect, p: Pos2| {
            let all = [[0, 0], [1, 0], [0, 1], [1, 1]];
            all.into_iter().find(|c| Rect::from_center_size(corner_at(b, *c), egui::Vec2::splat(CORNER * 2. + 10.)).contains(p))
        };
        let selected = self.selected.filter(|i| movable(&self.doc, *i)).and_then(|i| Some((i, preview.bounds(i)?)));

        let press = ui.input(|i| i.pointer.press_origin());
        let hover = r.hover_pos().and_then(|p| selected.and_then(|(_, b)| corner(to_screen(b), p)));
        if let Some(c) = hover.or(self.drag.as_ref().and_then(|a| a.corner)) {
            ui.set_cursor_icon(if c[0] == c[1] { egui::CursorIcon::ResizeNwSe } else { egui::CursorIcon::ResizeNeSw });
        }
        if let Some(p) = press.filter(|_| r.drag_started()) {
            let grabbed = selected.and_then(|(i, b)| Some((i, b, corner(to_screen(b), p)?)));
            // What is already selected can be grabbed even if something is in front of it.
            let keep = selected.filter(|(_, b)| to_screen(*b).contains(p));
            let hit = grabbed.map(|(i, b, c)| (i, b, Some(c))).or(keep.map(|(i, b)| (i, b, None))).or_else(|| {
                let i = self.layer_at(preview, to_scene(p))?;
                let b = preview.bounds(i)?;
                self.selected = Some(i);
                // What covers everything is only selected: moving it by accident breaks the wallpaper.
                (movable(&self.doc, i) && !covers(b, size)).then_some((i, b, None))
            });
            if let Some((layer, bounds, corner)) = hit {
                self.doc.commit();
                self.drag = Some(Drag { layer, corner, original: self.doc.layer(layer).unwrap().clone(), bounds, from: to_scene(p) });
            }
        }
        if let (Some(a), Some(p)) = (&self.drag, r.interact_pointer_pos().filter(|_| r.dragged())) {
            let now = to_scene(p);
            let by = [now[0] - a.from[0], now[1] - a.from[1]];
            let fixed = document::proportional(document::kind(&a.original)) != ui.input(|i| i.modifiers.shift);
            let (to, guides) = match a.corner {
                None => snap([a.bounds[0] + by[0], a.bounds[1] + by[1], a.bounds[2], a.bounds[3]], size, SNAP / k),
                Some(c) => (enlarge(a.bounds, c, by, fixed), [None; 2]),
            };
            let (i, new) = (a.layer, document::move_to(&a.original, a.bounds, to));
            self.guides = guides;
            if let Some(c) = self.doc.layer_mut(i) {
                *c = new;
            }
        }
        if r.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
            if self.drag.take().is_some() {
                self.doc.commit();
            }
            self.guides = [None; 2];
        }
        if let Some(p) = r.interact_pointer_pos().filter(|_| r.clicked()) {
            self.selected = self.layer_at(preview, to_scene(p));
        }
        if let Some((i, b)) = selected.filter(|_| ui.is_enabled() && !ui.ctx().egui_wants_keyboard_input()) {
            let step = if ui.input(|i| i.modifiers.shift) { 10. } else { 1. };
            let press = |k| ui.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, k) + i.count_and_consume_key(Modifiers::SHIFT, k)) as f32 * step;
            let by = [press(Key::ArrowRight) - press(Key::ArrowLeft), press(Key::ArrowDown) - press(Key::ArrowUp)];
            if by != [0.; 2] {
                let new = document::move_to(self.doc.layer(i).unwrap(), b, [b[0] + by[0], b[1] + by[1], b[2], b[3]]);
                *self.doc.layer_mut(i).unwrap() = new;
            }
        }

        let p = ui.painter().with_clip_rect(rect.expand(CORNER + 2.));
        for (axis, guide) in self.guides.iter().enumerate() {
            if let Some(v) = guide {
                let line = Stroke::new(1., t.accent);
                if axis == 0 { p.vline(rect.left() + v * k, rect.y_range(), line) } else { p.hline(rect.x_range(), rect.top() + v * k, line) };
            }
        }
        let over = r.hover_pos().filter(|_| self.drag.is_none() && hover.is_none()).and_then(|p| self.layer_at(preview, to_scene(p))).filter(|i| self.selected != Some(*i));
        if let Some(b) = over.and_then(|i| preview.bounds(i)) {
            p.rect_stroke(to_screen(b), CornerRadius::ZERO, Stroke::new(1., t.accent.gamma_multiply(0.6)), StrokeKind::Inside);
        }
        if let Some((_, b)) = selected {
            let b = to_screen(b);
            // Double line: visible over light and dark backgrounds.
            p.rect_stroke(b, CornerRadius::ZERO, Stroke::new(3., Color32::from_black_alpha(140)), StrokeKind::Middle);
            p.rect_stroke(b, CornerRadius::ZERO, Stroke::new(1.5, t.accent), StrokeKind::Middle);
            for c in [[0, 0], [1, 0], [0, 1], [1, 1]] {
                let handle = Rect::from_center_size(corner_at(b, c), egui::Vec2::splat(CORNER * 2.));
                p.rect(handle, CornerRadius::same(3), Color32::WHITE, Stroke::new(1.5, t.accent), StrokeKind::Inside);
            }
        }
    }

    /// The frontmost layer at that point. First what is visible, then zones and particles, and last what covers everything.
    fn layer_at(&self, preview: &Preview, p: [f32; 2]) -> Option<usize> {
        let size = self.doc.size();
        let inside = |b: &[f32; 4]| p[0] >= b[0] && p[0] < b[0] + b[2] && p[1] >= b[1] && p[1] < b[1] + b[3];
        let all: Vec<_> = (0..self.doc.layers().len()).rev().filter_map(|i| Some((i, preview.bounds(i).filter(inside)?))).collect();
        let rank = |(i, b): &&(usize, [f32; 4])| {
            let faint = self.doc.layer(*i).is_some_and(|c| matches!(document::kind(c), "button" | "particles" | "light"));
            if covers(*b, size) { 2 } else { faint as u8 }
        };
        // With the same rank the first wins, which is the frontmost.
        all.iter().min_by_key(rank).map(|(i, _)| *i)
    }

    fn toast(&mut self, ui: &mut Ui, t: Theme, rect: Rect) {
        let Some((text, since)) = &self.notice else { return };
        if since.elapsed() > Duration::from_secs(4) {
            self.notice = None;
            return;
        }
        let galley = egui::WidgetText::from(RichText::new(with_icon(glyph::CHECK, text)).color(t.background)).into_galley(ui, Some(egui::TextWrapMode::Truncate), rect.width() - 60., egui::TextStyle::Body);
        let at = Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 34.), galley.size() + vec2(32., 20.));
        ui.painter().rect_filled(at, CornerRadius::same(10), t.text);
        ui.painter().galley(at.min + vec2(16., 10.), galley, t.background);
    }

    fn open_catalog(&mut self, ctx: &egui::Context) {
        self.dialog = Dialog::Catalog;
        self.pieces = catalog();
        let new: Vec<Piece> = self.pieces.iter().filter(|p| !self.thumbs.contains_key(&key(p))).cloned().collect();
        self.thumbs.extend(new.iter().map(|p| (key(p), None)));
        let (tx, ctx) = (self.sender.clone(), ctx.clone());
        // One at a time, to avoid loading the computer.
        thread::spawn(move || {
            for p in new {
                match system::thumbnail(&p.dir, &key(&p), &["music", "3"]) {
                    Ok(img) => drop(tx.send(Incoming::Mini(key(&p), img))),
                    Err(e) => eprintln!("vitral-panel: {}: {e}", p.name),
                }
                ctx.request_repaint();
            }
        });
    }

    pub fn catalog(&mut self, ctx: &egui::Context, t: Theme) {
        let screen = ctx.content_rect().size();
        let size = vec2((screen.x - 80.).min(880.), (screen.y - 140.).min(640.));
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(20);
        let mut done = false;
        let modal = egui::Modal::new(egui::Id::unique("catalog")).frame(frame).show(ctx, |ui| {
            ui.set_width(size.x);
            ui.horizontal(|ui| {
                ui.label(strong(tr!("Add to the wallpaper"), 20.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| done = t.icon_button(ui, glyph::X, tr!("Close"), true));
            });
            ui.add_space(6.);
            egui::ScrollArea::vertical().max_height(size.y).min_scrolled_height(size.y - 60.).auto_shrink(false).show(ui, |ui| {
                ui.set_width(ui.available_width() - 12.);
                ui.label(strong(tr!("Your own"), 15.));
                let own: [(&str, &str, &str); 8] = [
                    (glyph::IMAGE, tr!("Image or GIF"), tr!("PNG, JPG, WebP or SVG")),
                    (glyph::SCISSORS, tr!("GIF without background"), tr!("Removes its white background")),
                    (glyph::TEXT_T, tr!("Text"), tr!("Whatever you want to write")),
                    (glyph::PERSON_SIMPLE_RUN, tr!("Character"), tr!("Changes animation with music and clicks")),
                    (glyph::SUN, tr!("Light"), tr!("A glow that pulses")),
                    (glyph::SPARKLE, tr!("Particles"), tr!("Sparkles on every beat")),
                    (glyph::CURSOR_CLICK, tr!("Click area"), tr!("Pauses the music, etc.")),
                    (glyph::CODE, tr!("Effect with code"), tr!("Write your own in GLSL")),
                ];
                let mut chosen = None;
                grid(ui, own.len(), |ui, n, w| {
                    let (icon, name, note) = own[n];
                    if t.icon_card(ui, vec2(w, 72.), icon, name, note) {
                        chosen = Some(n);
                    }
                });
                if let Some(n) = chosen {
                    done = true;
                    self.add_own(ui.ctx(), n);
                }
                let mut piece = None;
                for (key, title) in SECTIONS {
                    // An unknown group, from someone else's piece, falls in with yours.
                    let known = |g: &str| SECTIONS.iter().any(|s| s.0 == g);
                    let all: Vec<&Piece> = self.pieces.iter().filter(|p| p.group == key || key == "mine" && !known(&p.group)).collect();
                    if all.is_empty() {
                        continue;
                    }
                    ui.add_space(12.);
                    ui.label(strong(i18n::tr(title), 15.));
                    grid(ui, all.len(), |ui, n, w| {
                        if self.card(ui, t, all[n], w) {
                            piece = Some(all[n].clone());
                        }
                    });
                }
                if let Some(p) = piece {
                    done = true;
                    self.doc.commit();
                    match self.doc.piece(&p.dir) {
                        Ok(i) => self.selected = Some(i).filter(|i| self.doc.layer(*i).is_some()),
                        Err(e) => self.error = Some(e),
                    }
                    self.doc.commit();
                }
                ui.add_space(12.);
                ui.horizontal_wrapped(|ui| {
                    if ui.button(with_icon(glyph::FOLDER_OPEN, tr!("Open the pieces folder"))).clicked() {
                        let dir = vitral::config::pieces();
                        let _ = std::fs::create_dir_all(&dir);
                        Os::open_folder(&dir);
                    }
                    t.note(ui, tr!("Every folder you put there shows up in this list."));
                });
            });
        });
        if done || modal.should_close() {
            self.dialog = Dialog::None;
        }
    }

    fn card(&self, ui: &mut Ui, t: Theme, p: &Piece, width: f32) -> bool {
        let picture = width * 9. / 16.;
        let text = |s: RichText, ui: &Ui| egui::WidgetText::from(s).into_galley(ui, Some(egui::TextWrapMode::Truncate), width - 20., egui::TextStyle::Body);
        let name = text(strong(&p.name, 14.), ui);
        let mut about = egui::text::LayoutJob::simple(p.description.clone(), egui::FontId::proportional(12.5), t.muted, width - 20.);
        about.wrap.max_rows = 2;
        let about = ui.fonts_mut(|f| f.layout_job(about));
        let (rect, r) = ui.allocate_exact_size(vec2(width, picture + 70.), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, tr!("Add {0}: {1}", p.name, p.description)));
        let hot = r.hovered() || r.has_focus();
        let paint = ui.painter();
        paint.rect_filled(rect, CornerRadius::same(10), mix(t.card, t.text, if hot { 0.1 } else { 0.04 }));
        let top = Rect::from_min_size(rect.min, vec2(width, picture));
        let round = CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 };
        match self.thumbs.get(&key(p)) {
            Some(Some(tex)) => egui::Image::new(tex).corner_radius(round).paint_at(ui, top),
            _ => drop(paint.rect_filled(top, round, Color32::BLACK)),
        }
        ui.painter().rect_stroke(rect, CornerRadius::same(10), Stroke::new(1., if hot { t.muted } else { t.border }), StrokeKind::Inside);
        ui.painter().galley(pos2(rect.left() + 10., top.bottom() + 7.), name, t.text);
        ui.painter().galley(pos2(rect.left() + 10., top.bottom() + 28.), about, t.muted);
        t.focus_ring(ui, &r, rect, 10);
        r.on_hover_text(&p.description).clicked()
    }

    /// What is added without starting from a piece, in catalog order.
    fn add_own(&mut self, ctx: &egui::Context, n: usize) {
        let [w, h] = self.doc.size();
        let at = |v: f32| v.round();
        let table = match n {
            0 => return self.choose(ctx, Target::Layer, Cut::Nothing),
            1 => return self.choose(ctx, Target::Layer, Cut::Holes),
            2 => parse_table(&format!("type = \"text\"\ntext = \"{}\"\nx = {}\ny = {}\nheight = {}\nalign = \"center\"", tr!("Write here"), at(w / 2.), at(h * 0.42), at(h * 0.09))),
            4 => parse_table(&format!("type = \"light\"\ncenter = [{}, {}]\nradius = [{}, {}]\ncolor = [1.0, 0.75, 0.45]\nbase = 0.35\nstrength = 0.5\nreact = \"bass\"", at(w / 2.), at(h / 2.), at(h * 0.35), at(h * 0.35))),
            6 => parse_table(&format!("type = \"button\"\nzone = [{}, {}, {}, {}]\naction = \"pause-music\"", at(w * 0.42), at(h * 0.42), at(w * 0.16), at(h * 0.16))),
            _ => {
                let made = match n {
                    3 => self.starter_file("character.svg", CHARACTER_SVG).map(|f| parse_table(&format!("type = \"character\"\nx = {}\ny = {}\nwidth = {}\nzone = [{}, {}, {}, {}]\nbounce = 0.05\nstate = [{{ when = \"rest\", file = \"{f}\" }}]", at(w / 2. - h * 0.2), at(h * 0.3), at(h * 0.4), at(w / 2. - h * 0.2), at(h * 0.3), at(h * 0.4), at(h * 0.4)))),
                    5 => self.starter_file("sparkle.svg", SPARKLE_SVG).map(|f| parse_table(&format!("type = \"particles\"\nfiles = [\"{f}\"]\norigin = [{}, {}]\nspread = [{}, {}]\nper_second = 6.0\nalways = true\nper_beat = 4\nlife = 2.5\nspeed = 90.0\nangle = 90.0\nfan = 360.0\nsize = [18.0, 46.0]\ncolors = [[1.0, 0.9, 0.55], [0.7, 0.85, 1.0]]", at(w / 2.), at(h / 2.), at(w * 0.3), at(h * 0.3)))),
                    _ => self.doc.create_code("my-effect", TEMPLATE).map(|f| {
                        self.code = Some(f.clone());
                        parse_table(&format!("name = \"Mi efecto\"\ntype = \"effect\"\nfile = \"{f}\""))
                    }),
                };
                match made {
                    Ok(t) => t,
                    Err(e) => return self.error = Some(e),
                }
            }
        };
        self.doc.commit();
        self.selected = Some(self.doc.add(table));
        self.doc.commit();
    }

    fn starter_file(&mut self, name: &str, svg: &str) -> Result<String, String> {
        if !self.doc.dir.join(name).exists() {
            std::fs::write(self.doc.dir.join(name), svg).map_err(|e| format!("{name}: {e}"))?;
            self.doc.brought(name);
        }
        Ok(name.into())
    }

    fn leave(&mut self, ctx: &egui::Context, t: Theme, out: &mut Output) {
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(22);
        let modal = egui::Modal::new(egui::Id::unique("leave")).frame(frame).show(ctx, |ui| {
            ui.set_width(400.);
            ui.label(strong(tr!("Save the changes?"), 18.));
            t.note(ui, tr!("If you leave without saving, your changes are lost."));
            ui.add_space(10.);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let save = ui.add(t.primary(tr!("Save").into())).clicked();
                let stay = ui.button(tr!("Keep editing")).clicked();
                (save, stay, ui.button(RichText::new(tr!("Don't save")).color(t.error)).clicked())
            })
            .inner
        });
        let (save, stay, lose) = modal.inner;
        if save && self.save(false, out) || lose {
            out.close = true;
        }
        if save || stay || lose || modal.should_close() {
            self.dialog = Dialog::None;
        }
        if stay || modal.should_close() {
            self.close_all = false;
        }
    }
}

const CHARACTER_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400"><ellipse cx="200" cy="372" rx="110" ry="14" fill="#000" opacity=".25"/><path d="M200 60c80 0 120 70 120 160s-40 150-120 150S80 310 80 220 120 60 200 60z" fill="#8fd6c4"/><circle cx="160" cy="190" r="16" fill="#24433c"/><circle cx="240" cy="190" r="16" fill="#24433c"/><path d="M165 245c20 22 50 22 70 0" stroke="#24433c" stroke-width="10" fill="none" stroke-linecap="round"/></svg>"##;
const SPARKLE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><path d="M32 2c3 20 10 27 30 30-20 3-27 10-30 30-3-20-10-27-30-30 20-3 27-10 30-30z" fill="#fff"/></svg>"##;

fn key(p: &Piece) -> String {
    format!("piece-{}", p.dir.file_name().unwrap_or_default().to_string_lossy())
}

fn corner_at(b: Rect, [x, y]: [usize; 2]) -> Pos2 {
    pos2(if x == 0 { b.left() } else { b.right() }, if y == 0 { b.top() } else { b.bottom() })
}

fn covers([x, y, w, h]: [f32; 4], size: [f32; 2]) -> bool {
    x <= 1. && y <= 1. && x + w >= size[0] - 1. && y + h >= size[1] - 1.
}

/// A big photo covers the whole wallpaper without distortion; a small image stays centered at its size.
fn fit_area([w, h]: [f32; 2], [cw, ch]: [f32; 2]) -> [f32; 4] {
    let big = w >= cw * 0.7 && h >= ch * 0.7;
    let k = if big { (cw / w).max(ch / h) } else { (cw * 0.6 / w).min(ch * 0.6 / h).min(1.) };
    [(cw - w * k) / 2., (ch - h * k) / 2., w * k, h * k]
}

/// If the center or an edge is close to the canvas's, aligns them and tells where to draw the guide.
fn snap(b: [f32; 4], size: [f32; 2], near: f32) -> ([f32; 4], [Option<f32>; 2]) {
    let (mut to, mut guides) = (b, [None; 2]);
    for a in 0..2 {
        let (len, full) = (b[a + 2], size[a]);
        for (own, target) in [(len / 2., full / 2.), (0., 0.), (len, full)] {
            if guides[a].is_none() && (b[a] + own - target).abs() < near {
                (to[a], guides[a]) = (target - own, Some(target));
            }
        }
    }
    (to, guides)
}

fn enlarge(b: [f32; 4], corner: [usize; 2], by: [f32; 2], fixed: bool) -> [f32; 4] {
    let mut size = [0, 1].map(|a| (b[a + 2] + if corner[a] == 1 { by[a] } else { -by[a] }).max(8.));
    if fixed && b[2] > 0. && b[3] > 0. {
        let k = (size[0] / b[2]).max(size[1] / b[3]);
        size = [b[2] * k, b[3] * k];
    }
    // The opposite corner stays still.
    let at = [0, 1].map(|a| if corner[a] == 1 { b[a] } else { b[a] + b[a + 2] - size[a] });
    [at[0], at[1], size[0], size[1]]
}

/// Cards in even columns.
fn grid(ui: &mut Ui, n: usize, mut add: impl FnMut(&mut Ui, usize, f32)) {
    let gap = 12.;
    let columns = ((ui.available_width() + gap) / (190. + gap)).floor().max(1.) as usize;
    let width = (ui.available_width() + gap) / columns as f32 - gap;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        for row in (0..n).collect::<Vec<_>>().chunks(columns) {
            ui.horizontal(|ui| row.iter().for_each(|&i| add(ui, i, width)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::tests::Home;

    #[test]
    fn sections_are_translated() {
        assert!(SECTIONS.iter().all(|s| vitral::i18n::missing(s.1).is_empty()));
    }

    #[test]
    fn moving_snaps_and_resizing_keeps_the_other_corner() {
        let size = [1000., 500.];
        assert_eq!(snap([452., 300., 100., 50.], size, 5.), ([450., 300., 100., 50.], [Some(500.), None]), "to the center");
        assert_eq!(snap([3., 448., 100., 50.], size, 5.), ([0., 450., 100., 50.], [Some(0.), Some(500.)]), "to the edges");
        assert_eq!(snap([20., 20., 100., 50.], size, 5.), ([20., 20., 100., 50.], [None; 2]));
        let b = [100., 100., 200., 100.];
        assert_eq!(enlarge(b, [1, 1], [50., 10.], false), [100., 100., 250., 110.]);
        assert_eq!(enlarge(b, [0, 0], [50., 10.], false), [150., 110., 150., 90.]);
        assert_eq!(enlarge(b, [0, 0], [-200., 0.], true), [-100., 0., 400., 200.], "evenly");
        assert_eq!(enlarge(b, [1, 1], [-900., -900.], false), [100., 100., 8., 8.], "never flips");
        assert_eq!(fit_area([2000., 1000.], size), [0., 0., 1000., 500.]);
        assert_eq!(fit_area([100., 100.], size), [450., 200., 100., 100.]);
    }

    #[test]
    fn layers_are_locked_while_choosing_a_file() {
        let _home = Home::fresh();
        let ctx = egui::Context::default();
        let t = crate::theme::apply(&ctx);
        let mut e = Editor::new(Document::blank().unwrap());
        let mut preview = Preview::default();
        let count = e.doc.layers().len();
        for (busy, left) in [(true, count), (false, count - 1)] {
            (e.busy, e.selected) = (busy, Some(0));
            let events = vec![egui::Event::Key { key: Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }];
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1280., 800.))), events, ..Default::default() };
            ctx.run_ui(input, |ui| drop(e.paint(ui, t, &mut preview))).textures_delta.clear();
            assert_eq!(e.doc.layers().len(), left);
        }
        e.doc.discard();
    }
}
