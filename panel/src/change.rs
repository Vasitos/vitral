//! The page that makes the wallpaper change by itself.
use crate::{editor::with_icon, theme::{Theme, strong}};
use eframe::egui::{self, Align, Layout, Ui, vec2};
use egui_phosphor::regular as glyph;
use vitral::{config::{Change, Config, Slot, minutes}, i18n, tr};

pub const CHANGES: [(Change, &str, &str); 3] = [
    (Change::Never, "Never", "The one you choose stays."),
    (Change::Turns, "Take turns", "Another one every so often."),
    (Change::Schedule, "By the time of day", "One for each part of the day."),
];
pub const EVERY: [(u32, &str); 7] = [(5, "5 minutes"), (15, "15 minutes"), (30, "30 minutes"), (60, "1 hour"), (180, "3 hours"), (360, "6 hours"), (1440, "1 day")];
/// What the schedule starts with, if those wallpapers are still there.
const START: [(&str, &str); 3] = [("07:00", "lost-falls"), ("13:00", "crimson-field"), ("20:00", "moonlit-pier")];

type Wallpapers = [(String, String)];

/// A dropdown list. Returns what was chosen.
fn choose(ui: &mut Ui, t: Theme, id: impl egui::AsIdSalt, label: &str, icon: &str, width: f32, now: &str, all: impl Iterator<Item = (String, String)>) -> Option<String> {
    let mut chosen = None;
    let shown = all.collect::<Vec<_>>();
    // One that was deleted by hand still says what it was.
    let name = shown.iter().find(|(id, _)| id == now).map_or(now, |(_, n)| n);
    let text = if icon.is_empty() { name.into() } else { with_icon(icon, name) };
    let r = egui::ComboBox::from_id_salt(id).width(width).truncate().selected_text(text).show_ui(ui, |ui| {
        for (id, name) in &shown {
            if t.list_row(ui, id == now, name) {
                chosen = Some(id.clone());
            }
        }
    });
    r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("{label}: {name}")));
    chosen
}

pub fn page(ui: &mut Ui, t: Theme, config: &mut Config, wallpapers: &Wallpapers) {
    let wide = (ui.available_width() - 24.) / 3.;
    let size = if wide >= 190. { vec2(wide, 88.) } else { vec2(ui.available_width(), 80.) };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(12., 10.);
        ui.horizontal_wrapped(|ui| {
            for (change, title, note) in CHANGES {
                if t.option_card(ui, size, config.change == change, i18n::tr(title), i18n::tr(note)) {
                    config.change = change;
                    if change == Change::Schedule && config.schedule.is_empty() {
                        let there = |id: &str| wallpapers.iter().any(|w| w.0 == id);
                        config.schedule = START.iter().filter(|(_, id)| there(id)).map(|(from, id)| Slot { from: from.to_string(), wallpaper: id.to_string() }).collect();
                    }
                }
            }
        });
    });
    ui.add_space(14.);
    match config.change {
        Change::Never => {}
        Change::Turns => turns(ui, t, config, wallpapers),
        Change::Schedule => schedule(ui, t, config, wallpapers),
    }
    if config.change != Change::Never && !config.monitor_wallpapers.is_empty() {
        t.note(ui, tr!("Monitors with a wallpaper of their own do not change."));
    }
}

fn turns(ui: &mut Ui, t: Theme, config: &mut Config, wallpapers: &Wallpapers) {
    ui.label(strong(tr!("How often"), 17.));
    t.card(ui, |ui| {
        // Someone may have written another number by hand.
        let now = config.change_every.to_string();
        let all = EVERY.iter().map(|(n, name)| (n.to_string(), i18n::tr(name).to_string()));
        if let Some(n) = choose(ui, t, "every", tr!("How often"), glyph::CLOCK, 240., &now, all) {
            config.change_every = n.parse().unwrap_or(30);
        }
    });
    ui.add_space(14.);
    ui.label(strong(tr!("Which ones take turns"), 17.));
    t.card(ui, |ui| {
        for (i, (id, name)) in wallpapers.iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            let mut on = config.playlist.is_empty() || config.playlist.contains(id);
            if t.toggle_row(ui, name, "", &mut on) {
                // The list is only written when some are left out. Leaving out the last one brings all of them back.
                let keep = |w: &String| if w == id { on } else { config.playlist.is_empty() || config.playlist.contains(w) };
                let list: Vec<_> = wallpapers.iter().map(|w| w.0.clone()).filter(keep).collect();
                config.playlist = if list.len() == wallpapers.len() { Vec::new() } else { list };
            }
        }
    });
}

fn schedule(ui: &mut Ui, t: Theme, config: &mut Config, wallpapers: &Wallpapers) {
    ui.label(strong(tr!("Times"), 17.));
    t.card(ui, |ui| {
        let mut gone = None;
        for (i, slot) in config.schedule.iter_mut().enumerate() {
            if i > 0 {
                ui.separator();
            }
            // The button first, at the end of the row: the lists share what is left.
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 36.), Layout::right_to_left(Align::Center), |ui| {
                if t.icon_button(ui, glyph::TRASH, &tr!("Remove {0}", slot.from), true) {
                    gone = Some(i);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let half = |n: u32| format!("{:02}:{:02}", n / 2, n % 2 * 30);
                    if let Some(from) = choose(ui, t, ("from", i), tr!("From"), glyph::CLOCK, 100., &slot.from, (0..48).map(|n| (half(n), half(n)))) {
                        slot.from = from;
                    }
                    let width = (ui.available_width() - 24.).clamp(80., 320.);
                    if let Some(id) = choose(ui, t, ("wallpaper", i), tr!("Wallpaper"), glyph::IMAGE, width, &slot.wallpaper, wallpapers.iter().cloned()) {
                        slot.wallpaper = id;
                    }
                });
            });
        }
        if let Some(i) = gone {
            config.schedule.remove(i);
        }
        if config.schedule.is_empty() {
            t.note(ui, tr!("Without times, the one you chose stays."));
        }
        // They go in order, but not while a list is open: the row would move away from the mouse.
        if !egui::Popup::is_any_open(ui.ctx()) && !config.schedule.is_sorted_by_key(|s| minutes(&s.from)) {
            config.schedule.sort_by_key(|s| minutes(&s.from));
        }
        ui.add_space(6.);
        if ui.add_enabled(!wallpapers.is_empty(), egui::Button::new(with_icon(glyph::PLUS, tr!("Add a time")))).clicked() {
            config.schedule.push(Slot { from: "12:00".into(), wallpaper: wallpapers[0].0.clone() });
        }
    });
    t.note(ui, tr!("Each one stays until the next time, and the last one goes on until morning."));
}
