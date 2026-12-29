//! What can be changed in each kind of layer, and the controls to do it.
//! To make the editor show a new engine field, just add it to its list.
use crate::{
    document::{number, real},
    theme::Theme,
};
use eframe::egui::{self, RichText, Ui, vec2};
use egui_phosphor::regular as glyph;
use vitral::{effect::{self, Control}, i18n, tr};
use toml::{Table, Value};

pub enum Kind {
    /// Minimum and maximum of the slider; typing the number can go past them.
    Number(f64, f64, &'static str),
    Integer(i64, i64),
    /// From 0 to 1, shown as 0 to 100%.
    Fraction(f64, f64),
    /// Two numbers with their names.
    Pair([&'static str; 2]),
    Color,
    Colors,
    Toggle,
    Line,
    Choice(&'static [(&'static str, &'static str)]),
    File,
    Files,
    Signal,
    /// Several integers separated by commas.
    Integers,
}
use Kind::*;

pub struct Field {
    key: &'static str,
    title: &'static str,
    help: &'static str,
    kind: Kind,
    /// What the engine uses when the field is missing.
    base: f64,
    group: &'static str,
}

const fn c(group: &'static str, key: &'static str, title: &'static str, kind: Kind, base: f64, help: &'static str) -> Field {
    Field { key, title, help, kind, base, group }
}

const REACT: Kind = Choice(&[("none", "Nothing"), ("bass", "Bass"), ("mids", "Mids"), ("treble", "Treble"), ("volume", "Volume"), ("beat", "Every beat"), ("candle", "Candle flicker")]);
const WHEN: Kind = Choice(&[("rest", "At rest"), ("hover", "With the mouse over it"), ("music", "With music"), ("energy", "With loud music"), ("click", "On click"), ("enter", "On reaching its level")]);

pub const GROUPS: [&str; 6] = ["", "Font", "Music", "Movement", "Clicks and signals", "Advanced"];

macro_rules! opacity {
    ($base:expr) => {
        c("", "base", "Opacity", Fraction(0., 1.), $base, "")
    };
}
const REACTS: Field = c("Music", "react", "Reacts to", REACT, 0., "Changes the opacity with that part of the music.");
const STRENGTH: Field = c("Music", "strength", "How much it changes", Fraction(-1., 1.), 0., "Added to the opacity. If negative, it fades out with the music.");
const LEVEL: Field = c("Advanced", "from_level", "From level", Integer(0, 9), 0., "Appears when a character reaches that level.");
const ADD: Field = c("Advanced", "add", "Add as light", Toggle, 0., "Brightens what is behind it instead of covering it.");
const EMITS: Field = c("Clicks and signals", "emits", "On click, sends", Signal, 0., "Another layer that responds to the same signal will react.");

const IMAGE: &[Field] = &[
    c("", "file", "Image", File, 0., ""),
    opacity!(1.),
    REACTS,
    STRENGTH,
    c("Music", "pulse", "Grow on every beat", Fraction(0., 0.5), 0., ""),
    c("Music", "jump", "Jump on every beat", Number(0., 100., " px"), 0., ""),
    c("Movement", "float", "Float", Pair(["pixels", "seconds"]), 0., "Moves up and down that far, over that many seconds."),
    c("Movement", "tilt", "Tilt", Number(-180., 180., "°"), 0., ""),
    c("Movement", "spin", "Spin", Number(-180., 180., "°/s"), 0., ""),
    c("Movement", "scroll", "Scroll to the left", Number(0., 800., " px/s"), 0., "Repeats endlessly and speeds up with the music. Use it with wide images."),
    ADD,
    LEVEL,
];
const EFFECT: &[Field] = &[
    c("", "picture", "Image", File, 0., "Only for effects that bring an image to life."),
    c("", "mask", "Parts of the image", File, 0., "Red is how close it is, green what the wind moves and blue the water."),
    opacity!(1.),
    REACTS,
    STRENGTH,
    c("Clicks and signals", "event", "Responds to the signal", Signal, 0., "Only works in effects that use “since”, like the ripple."),
    ADD,
    LEVEL,
];
const TEXT: &[Field] = &[
    c("", "text", "Text", Line, 0., ""),
    c("", "clock", "It is the date or time", Toggle, 0., "%H:%M is the time, %I:%M %p adds AM or PM, %A is the day, %-d its number and %B the month."),
    c("", "color", "Color", Color, 1., ""),
    c("", "height", "Size", Number(12., 400., " px"), 60., ""),
    c("", "align", "Alignment", Choice(&[("left", "Left"), ("center", "Center"), ("right", "Right")]), 0., ""),
    opacity!(1.),
    c("Font", "font", "Font", Line, 0., "The name of a font installed on your computer."),
    c("Font", "weight", "Weight", Integer(100, 900), 700., ""),
    c("Font", "outline", "Dark outline", Toggle, 1., "So it can be read over anything."),
    REACTS,
    STRENGTH,
    c("Music", "pulse", "Grow on every beat", Fraction(0., 0.5), 0., ""),
    LEVEL,
];
const LIGHT: &[Field] = &[c("", "color", "Color", Color, 1., ""), opacity!(0.), REACTS, STRENGTH, LEVEL];
const CHARACTER: &[Field] = &[
    c("Music", "bounce", "Bounce on every beat", Fraction(0., 0.2), 0., ""),
    c("Movement", "sway", "Move back and forth", Pair(["pixels", "seconds"]), 0., "Moves forward and back that far, over that many seconds."),
    EMITS,
    c("Advanced", "level_down_every", "Seconds to drop a level", Number(0., 120., " s"), 0., "With 0 it stays at its level."),
    c("Advanced", "wobble", "Wobble per level", Number(0., 5., "°"), 0., ""),
];
/// Each animation of a character.
pub const STATE: &[Field] = &[
    c("", "when", "Shown", WHEN, 0., ""),
    c("", "file", "Animation", File, 0., ""),
    c("", "beats", "Beats per loop", Number(0., 8., ""), 0., "One loop lasts that many beats of the music. With 0 it runs at its own speed."),
    c("Advanced", "flip_every", "Flip every so many beats", Number(0., 32., ""), 0., ""),
    c("Advanced", "repeat", "Loops", Integer(1, 20), 1., ""),
    c("Advanced", "hold", "Hold at the end", Number(0., 10., " s"), 0., ""),
    c("Advanced", "event", "Responds to the signal", Signal, 0., "Only if shown “On click”."),
    c("Advanced", "emits", "On start, sends", Signal, 0., ""),
    c("Advanced", "level", "Only at level", Integers, -1., "Empty means any."),
    c("Advanced", "next", "When done, goes to level", Integers, -1., "With several, separated by commas, it picks one at random."),
];
const OBJECT: &[Field] = &[
    c("", "files", "Images", Files, 0., "Every click moves to the next one."),
    c("Movement", "jump", "Jump when clicked", Number(0., 200., " px"), 0., ""),
    c("Movement", "tilt", "Tilt", Number(-180., 180., "°"), 0., ""),
    EMITS,
];
const PARTICLES: &[Field] = &[
    c("", "files", "Images", Files, 0., "Each one uses one of these, at random."),
    c("", "colors", "Colors", Colors, 1., "They tint the image; white leaves it as it is."),
    c("", "per_second", "Amount per second", Number(0., 100., ""), 0., ""),
    c("", "always", "Also in silence", Toggle, 0., "Without this they only come out when there is music."),
    c("", "size", "Size", Pair(["minimum", "maximum"]), 0., ""),
    c("", "life", "They last", Number(0.2, 20., " s"), 1., ""),
    c("Music", "per_beat", "On every beat", Integer(0, 50), 0., "How many come out at once."),
    c("Movement", "speed", "Speed", Number(0., 1000., " px/s"), 0., ""),
    c("Movement", "angle", "Direction", Number(0., 360., "°"), 0., "0 is right, 90 up, 270 down."),
    c("Movement", "fan", "Spread", Number(0., 360., "°"), 0., "With 360 they go in every direction."),
    c("Movement", "gravity", "Gravity", Number(-500., 1500., ""), 0., "How much they fall; if negative, they rise."),
    c("Movement", "sway", "Sway", Number(0., 200., " px"), 0., ""),
    c("Movement", "follow", "Point where they are going", Toggle, 0., ""),
    c("Clicks and signals", "event", "Come out with the signal", Signal, 0., "With a signal they only come out when another layer sends it."),
    c("Clicks and signals", "per_event", "How many per signal", Integer(0, 200), 0., ""),
    c("Clicks and signals", "delay", "Wait", Number(0., 5., " s"), 0., ""),
    c("Clicks and signals", "duration", "Keep coming out", Number(0., 10., " s"), 0., ""),
];
const BUTTON: &[Field] = &[
    c("", "action", "On click", Choice(&[("", "Only send the signal"), ("pause-music", "Pause the music"), ("next-track", "Next song")]), 0., ""),
    c("", "emits", "Sends the signal", Signal, 0., "Another layer that responds to the same signal will react."),
];
const RACE: &[Field] = &[
    c("", "runners", "How many run", Integer(2, 12), 8., ""),
    c("", "length", "Race length", Number(5000., 80000., " px"), 28000., ""),
    c("", "scale", "Size", Number(1., 8., "×"), 4., ""),
    c("Clicks and signals", "emits", "On winning, sends", Signal, 0., ""),
];

/// Icon, name for the person and fields of each kind.
pub fn describe(kind: &str) -> (&'static str, &'static str, &'static [Field]) {
    match kind {
        "image" => (glyph::IMAGE, "Image", IMAGE),
        "effect" => (glyph::MAGIC_WAND, "Effect", EFFECT),
        "text" => (glyph::TEXT_T, "Text", TEXT),
        "light" => (glyph::SUN, "Light", LIGHT),
        "character" => (glyph::PERSON_SIMPLE_RUN, "Character", CHARACTER),
        "object" => (glyph::HAND_TAP, "Object", OBJECT),
        "particles" => (glyph::SPARKLE, "Particles", PARTICLES),
        "button" => (glyph::CURSOR_CLICK, "Click area", BUTTON),
        "race" => (glyph::FLAG_CHECKERED, "Race", RACE),
        _ => (glyph::QUESTION, "Layer", &[]),
    }
}

/// What a control cannot do on its own.
#[derive(Clone, PartialEq, Debug)]
pub enum Request {
    /// Choose a file for this key; with an index, for that place in the list.
    File(&'static str, Option<usize>),
}

fn title(ui: &mut Ui, t: Theme, field: &Field) -> egui::Id {
    ui.add_space(2.);
    let r = ui.label(RichText::new(i18n::tr(field.title)).size(14.));
    if !field.help.is_empty() {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            ui.label(RichText::new(i18n::tr(field.help)).size(12.5).color(t.muted));
        });
    }
    r.id
}

/// A slider across the full width, with the number next to it for typing.
fn slider_row(ui: &mut Ui, id: egui::Id, v: &mut f64, (min, max): (f64, f64), unit: &str, percent: bool) -> bool {
    let shown = if percent { 100. } else { 1. };
    let mut n = *v * shown;
    ui.spacing_mut().slider_width = (ui.available_width() - 118.).max(60.);
    let step = if percent || max - min > 30. { 1. } else { 0.05 };
    let slider = egui::Slider::new(&mut n, min * shown..=max * shown).step_by(step).clamping(egui::SliderClamping::Never).suffix(if percent { "\u{a0}%" } else { unit }).max_decimals(if percent { 0 } else { 2 });
    let changed = ui.add(slider).labelled_by(id).changed();
    if changed {
        *v = n / shown;
    }
    changed
}

fn color(ui: &mut Ui, v: &mut [f32; 3]) -> bool {
    ui.spacing_mut().interact_size = vec2(52., 30.);
    ui.color_edit_button_rgb(v).changed()
}

fn rgb(v: Option<&Value>, base: f64) -> [f32; 3] {
    let a: Vec<f64> = v.and_then(Value::as_array).map(|a| a.iter().filter_map(|v| number(Some(v))).collect()).unwrap_or_default();
    std::array::from_fn(|i| a.get(i).copied().unwrap_or(base) as f32)
}

fn array(v: &[f32]) -> Value {
    Value::Array(v.iter().map(|v| real(*v as f64)).collect())
}

/// Removes the value when it equals what the engine uses without it: the file stays short.
fn store(layer: &mut Table, key: &str, v: Value, empty: bool) {
    if empty { drop(layer.remove(key)) } else { drop(layer.insert(key.into(), v)) }
}

pub fn field(ui: &mut Ui, t: Theme, f: &'static Field, layer: &mut Table, signals: &[String]) -> Option<Request> {
    let mut request = None;
    let text = |layer: &Table| layer.get(f.key).and_then(Value::as_str).unwrap_or_default().to_string();
    ui.push_id(f.key, |ui| {
        if let Toggle = f.kind {
            let mut on = layer.get(f.key).and_then(Value::as_bool).unwrap_or(f.base != 0.);
            if t.toggle_row(ui, i18n::tr(f.title), i18n::tr(f.help), &mut on) {
                store(layer, f.key, on.into(), on == (f.base != 0.));
            }
            return;
        }
        let id = title(ui, t, f);
        let mut n = number(layer.get(f.key)).unwrap_or(f.base);
        match &f.kind {
            Toggle => {}
            Number(min, max, unit) => {
                if slider_row(ui, id, &mut n, (*min, *max), unit, false) {
                    store(layer, f.key, real(n), n == f.base && n == 0.);
                }
            }
            Fraction(min, max) => {
                if slider_row(ui, id, &mut n, (*min, *max), "", true) {
                    store(layer, f.key, real(n), n == f.base);
                }
            }
            Integer(min, max) => {
                let mut n = n as i64;
                ui.spacing_mut().slider_width = (ui.available_width() - 118.).max(60.);
                if ui.add(egui::Slider::new(&mut n, *min..=*max)).labelled_by(id).changed() {
                    store(layer, f.key, n.into(), n as f64 == f.base);
                }
            }
            Pair(names) => {
                let mut v: Vec<f64> = layer.get(f.key).and_then(Value::as_array).map(|a| a.iter().filter_map(|v| number(Some(v))).collect()).unwrap_or_default();
                v.resize(2, f.base);
                if number_pair(ui, &names.map(i18n::tr), &mut v[..], 0.0..=f64::MAX) {
                    let empty = v == [0., 0.];
                    store(layer, f.key, Value::Array(v.into_iter().map(real).collect()), empty);
                }
            }
            Color => {
                let mut v = rgb(layer.get(f.key), f.base);
                if color(ui, &mut v) {
                    layer.insert(f.key.into(), array(&v));
                }
            }
            Colors => {
                let mut all: Vec<[f32; 3]> = layer.get(f.key).and_then(Value::as_array).map(|a| a.iter().map(|v| rgb(Some(v), 1.)).collect()).unwrap_or(vec![[1.; 3]]);
                let mut changed = false;
                let (mut out, many) = (None, all.len() > 1);
                for (row, pair) in all.chunks_mut(2).enumerate() {
                    ui.horizontal(|ui| {
                        for (i, v) in pair.iter_mut().enumerate() {
                            let n = row * 2 + i;
                            ui.push_id(n, |ui| changed |= color(ui, v));
                            if many && t.icon_button(ui, glyph::X, &tr!("Remove color {0}", n + 1), true) {
                                out = Some(n);
                            }
                        }
                    });
                }
                if let Some(n) = out {
                    all.remove(n);
                    changed = true;
                }
                if ui.button(format!("{}  {}", glyph::PLUS, tr!("Add color"))).clicked() {
                    all.push([1., 0.8, 0.5]);
                    changed = true;
                }
                if changed {
                    layer.insert(f.key.into(), Value::Array(all.iter().map(|v| array(v)).collect()));
                }
            }
            Line => {
                let mut v = text(layer);
                let hint = if f.key == "font" { "Noto Sans" } else { "" };
                if ui.add(egui::TextEdit::singleline(&mut v).hint_text(hint).desired_width(f32::INFINITY).margin(vec2(10., 8.))).labelled_by(id).changed() {
                    let empty = v.is_empty() && f.key == "font";
                    store(layer, f.key, v.into(), empty);
                }
            }
            Choice(all) => {
                let v = text(layer);
                let now = all.iter().position(|(k, _)| *k == v).unwrap_or(0);
                let width = ui.available_width();
                let r = egui::ComboBox::from_id_salt("choice").width(width).selected_text(i18n::tr(all[now].1)).show_ui(ui, |ui| {
                    for (i, (k, name)) in all.iter().enumerate() {
                        if t.list_row(ui, i == now, i18n::tr(name)) {
                            store(layer, f.key, (*k).into(), i == 0 && f.key != "when");
                        }
                    }
                });
                r.response.labelled_by(id);
            }
            File => {
                if file_button(ui, t, &text(layer)) {
                    request = Some(Request::File(f.key, None));
                }
            }
            Files => {
                let mut all: Vec<String> = layer.get(f.key).and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(Into::into)).collect()).unwrap_or_default();
                let (mut out, many) = (None, all.len() > 1);
                for (i, name) in all.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if many && t.icon_button(ui, glyph::X, &tr!("Remove {0}", name), true) {
                            out = Some(i);
                        }
                        if file_button(ui, t, name) {
                            request = Some(Request::File(f.key, Some(i)));
                        }
                    });
                }
                if ui.button(format!("{}  {}", glyph::PLUS, tr!("Add another"))).clicked() {
                    request = Some(Request::File(f.key, Some(all.len())));
                }
                if let Some(i) = out {
                    all.remove(i);
                    layer.insert(f.key.into(), Value::Array(all.into_iter().map(Value::String).collect()));
                }
            }
            Signal => {
                let now = text(layer);
                let width = ui.available_width();
                let shown = if now.is_empty() { tr!("None") } else { &now };
                let r = egui::ComboBox::from_id_salt("signal").width(width).truncate().selected_text(shown).show_ui(ui, |ui| {
                    if t.list_row(ui, now.is_empty(), tr!("None")) {
                        layer.remove(f.key);
                    }
                    for s in signals {
                        if t.list_row(ui, *s == now, s) {
                            layer.insert(f.key.into(), s.clone().into());
                        }
                    }
                    if t.list_row(ui, false, &format!("{}  {}", glyph::PLUS, tr!("New signal"))) {
                        let new = (1..).map(|n| tr!("signal {0}", n)).find(|n| !signals.contains(n)).unwrap();
                        layer.insert(f.key.into(), new.into());
                    }
                });
                r.response.labelled_by(id);
            }
            Integers => {
                // `level` is a single number; `next`, a list.
                let one = f.key == "level";
                let now = match layer.get(f.key) {
                    Some(Value::Array(a)) => a.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", "),
                    Some(v) => v.to_string(),
                    None => String::new(),
                };
                let mem = ui.scope_id().with("text");
                let mut v = ui.data(|d| d.get_temp::<String>(mem)).unwrap_or(now.clone());
                let r = ui.add(egui::TextEdit::singleline(&mut v).desired_width(f32::INFINITY).margin(vec2(10., 8.))).labelled_by(id);
                if r.changed() {
                    let all: Vec<Value> = v.split(',').filter_map(|n| n.trim().parse::<u32>().ok()).map(|n| Value::Integer(n.into())).collect();
                    let empty = all.is_empty();
                    store(layer, f.key, if one { all.first().cloned().unwrap_or(0.into()) } else { Value::Array(all) }, empty);
                }
                // While typing, what was typed is respected; on leaving, the result is shown.
                ui.data_mut(|d| if r.has_focus() { d.insert_temp(mem, v); } else { d.remove::<String>(mem); });
            }
        }
    });
    request
}

fn file_button(ui: &mut Ui, t: Theme, name: &str) -> bool {
    ui.horizontal(|ui| {
        let r = ui.button(tr!("Change"));
        let shown = if name.is_empty() { tr!("Not chosen") } else { name };
        ui.add(egui::Label::new(RichText::new(shown).size(13.5).color(t.muted)).truncate());
        r.clicked()
    })
    .inner
}

/// Two numbers side by side, each with its name.
pub fn number_pair(ui: &mut Ui, names: &[&str; 2], v: &mut [f64], range: std::ops::RangeInclusive<f64>) -> bool {
    let mut changed = false;
    ui.columns(2, |cols| {
        for (i, ui) in cols.iter_mut().enumerate() {
            let width = ui.available_width();
            let id = ui.label(RichText::new(names[i]).size(12.5)).id;
            changed |= ui.add_sized([width, 32.], egui::DragValue::new(&mut v[i]).range(range.clone()).max_decimals(1)).labelled_by(id).changed();
        }
    });
    changed
}

/// The controls declared by an effect's code.
pub fn effect_settings(ui: &mut Ui, code: &str, layer: &mut Table) -> Result<(), String> {
    for p in effect::params(code)? {
        let mut values = match layer.get("settings").and_then(|a| a.get(&p.name)) {
            Some(Value::Array(a)) => a.iter().filter_map(|v| number(Some(v))).map(|v| v as f32).collect(),
            v => number(v).map(|v| vec![v as f32]).unwrap_or_default(),
        };
        if values.len() != p.default.len() {
            values = p.default.clone();
        }
        ui.push_id(&p.name, |ui| {
            ui.add_space(2.);
            let id = ui.label(RichText::new(i18n::tr(&p.label)).size(14.)).id;
            let changed = match p.control {
                Control::Number { min, max } => {
                    let mut v = values[0] as f64;
                    let changed = slider_row(ui, id, &mut v, (min as f64, max as f64), "", false);
                    values[0] = v as f32;
                    changed
                }
                Control::Color => {
                    let mut v = [values[0], values[1], values[2]];
                    let changed = color(ui, &mut v);
                    values = v.into();
                    changed
                }
            };
            if changed {
                let new = if let [v] = values[..] { real(v as f64) } else { array(&values) };
                let all = layer.entry("settings").or_insert(Value::Table(Table::new()));
                if let Some(t) = all.as_table_mut() {
                    t.insert(p.name.clone(), new);
                }
            }
        });
    }
    Ok(())
}

/// The fields of one group in this list.
pub fn in_group(all: &'static [Field], group: &str) -> impl Iterator<Item = &'static Field> {
    all.iter().filter(move |f| f.group == group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_field_is_translated() {
        let mut texts = GROUPS.to_vec();
        let kinds = ["image", "effect", "text", "light", "character", "object", "particles", "button", "race", "?"].map(describe);
        texts.extend(kinds.map(|k| k.1));
        for f in kinds.iter().flat_map(|k| k.2).chain(STATE) {
            texts.extend([f.title, f.help]);
            match &f.kind {
                Pair(names) => texts.extend(names),
                Choice(all) => texts.extend(all.iter().map(|c| c.1)),
                _ => {}
            }
        }
        let bad: Vec<_> = texts.iter().filter(|t| !i18n::missing(t).is_empty()).collect();
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
