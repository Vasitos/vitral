//! A wallpaper: reads `wallpaper.toml` and decides what is drawn on each frame. Knows nothing about windows or OpenGL.
use crate::{
    asset::{Asset, text_image},
    audio::Snapshot,
    race::{Def as RaceDef, Race},
    bundled,
    effect::{self, Control, Effect},
    i18n,
    legacy::{manifest_file, read_manifest},
};
use serde::Deserialize;
use std::{collections::HashMap, fs, path::Path, time::SystemTime};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    name: String,
    /// For the editor's catalog of pieces; the engine does not use them.
    #[serde(default, rename = "group")]
    _group: String,
    #[serde(default, rename = "description")]
    _about: String,
    #[serde(default = "hd")]
    size: [f32; 2],
    /// Pixel art: when images are enlarged the pixels stay visible.
    #[serde(default)]
    pixelated: bool,
    /// Besides its own keys, every layer can have `name` (to recognize it) and `hidden`.
    #[serde(default)]
    layer: Vec<toml::Table>,
}

fn hd() -> [f32; 2] {
    [1920., 1080.]
}
fn one() -> f32 {
    1.
}
fn font() -> String {
    "Noto Sans".into()
}
fn bold() -> u32 {
    700
}
fn yes() -> bool {
    true
}
fn whites() -> [f32; 3] {
    [1.; 3]
}
fn white() -> Vec<[f32; 3]> {
    vec![[1.; 3]]
}

/// One number for both sides, or one for each.
#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
enum Both {
    Same(f32),
    Each([f32; 2]),
}

impl Default for Both {
    fn default() -> Self {
        Both::Same(0.)
    }
}

#[derive(Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "lowercase")]
enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// Which part of the music moves a layer.
#[derive(Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "lowercase")]
enum React {
    #[default]
    None,
    Bass,
    Mids,
    Treble,
    Volume,
    Beat,
    /// Candle flicker, with or without music.
    Candle,
}

impl React {
    fn value(self, a: &Snapshot, t: f32, seed: f32) -> f32 {
        match self {
            React::None => 0.,
            React::Bass => a.bass,
            React::Mids => a.mid,
            React::Treble => a.treble,
            React::Volume => a.level,
            React::Beat => a.hit(),
            React::Candle => {
                let s = seed * 7.3;
                0.5 + 0.22 * (t * 7.1 + s).sin() + 0.17 * (t * 12.7 + s * 2.).sin() + 0.11 * (t * 23.3 + s * 3.).sin()
            }
        }
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum When {
    Rest,
    Hover,
    Music,
    Energy,
    Click,
    /// On reaching its `level`, without anyone touching anything.
    Enter,
}

/// How many beats until another dance is chosen.
const PHRASE: i64 = 16;

/// Closed list: a downloaded wallpaper cannot run commands.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    PauseMusic,
    NextTrack,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum LayerDef {
    Image {
        file: String,
        /// x, y, width, height. Without it, the whole wallpaper.
        area: Option<[f32; 4]>,
        #[serde(default)]
        add: bool,
        #[serde(default = "one")]
        base: f32,
        #[serde(default)]
        strength: f32,
        #[serde(default)]
        react: React,
        /// Pixels per second to the left; the image repeats endlessly.
        #[serde(default)]
        scroll: f32,
        /// Pixels it jumps on each beat.
        #[serde(default)]
        jump: f32,
        /// How much it grows on each beat: 0.1 is 10%.
        #[serde(default)]
        pulse: f32,
        /// Goes up and down: pixels, and seconds per cycle.
        #[serde(default)]
        float: [f32; 2],
        /// Tilt in degrees, and degrees per second it spins.
        #[serde(default)]
        tilt: f32,
        #[serde(default)]
        spin: f32,
        /// Only visible from this level on.
        #[serde(default)]
        from_level: u32,
    },
    /// A drawing made with code: a `.glsl` file with its own controls.
    Effect {
        file: String,
        area: Option<[f32; 4]>,
        /// What the code gets from `picture(uv)` and `mask(uv)`.
        picture: Option<String>,
        mask: Option<String>,
        /// Values for the controls the file declares.
        #[serde(default)]
        settings: toml::Table,
        #[serde(default)]
        add: bool,
        #[serde(default = "one")]
        base: f32,
        #[serde(default)]
        strength: f32,
        #[serde(default)]
        react: React,
        /// The code receives in `since` the seconds since this event.
        event: Option<String>,
        #[serde(default)]
        from_level: u32,
    },
    Text {
        text: String,
        /// The text is a date format: `%H:%M`, `%A %d`...
        #[serde(default)]
        clock: bool,
        x: f32,
        y: f32,
        /// Font size in pixels.
        height: f32,
        #[serde(default = "whites")]
        color: [f32; 3],
        #[serde(default = "font")]
        font: String,
        #[serde(default = "bold")]
        weight: u32,
        #[serde(default = "yes")]
        outline: bool,
        /// Which way it grows from `x`.
        #[serde(default)]
        align: Align,
        #[serde(default)]
        pulse: f32,
        #[serde(default = "one")]
        base: f32,
        #[serde(default)]
        strength: f32,
        #[serde(default)]
        react: React,
        #[serde(default)]
        from_level: u32,
    },
    Light {
        center: [f32; 2],
        radius: [f32; 2],
        color: [f32; 3],
        #[serde(default)]
        base: f32,
        #[serde(default)]
        strength: f32,
        #[serde(default)]
        react: React,
        #[serde(default)]
        from_level: u32,
    },
    Character {
        x: f32,
        y: f32,
        width: f32,
        /// Area where it can be clicked.
        zone: Option<[f32; 4]>,
        #[serde(default)]
        bounce: f32,
        /// Moves forward and back: pixels, and seconds per cycle.
        #[serde(default)]
        sway: [f32; 2],
        /// What it signals to other layers when clicked.
        emits: Option<String>,
        /// Calm seconds needed to go down one level; 0 is never.
        #[serde(default)]
        level_down_every: f32,
        /// How many degrees it wobbles per level.
        #[serde(default)]
        wobble: f32,
        state: Vec<StateDef>,
    },
    /// Something to click on: it jumps, switches to the next image and sends a signal.
    Object {
        files: Vec<String>,
        area: [f32; 4],
        #[serde(default)]
        tilt: f32,
        #[serde(default)]
        jump: f32,
        emits: Option<String>,
    },
    Particles {
        files: Vec<String>,
        origin: [f32; 2],
        #[serde(default)]
        spread: Both,
        #[serde(default)]
        per_second: f32,
        /// They also appear in silence, always at the same rate.
        #[serde(default)]
        always: bool,
        #[serde(default)]
        per_beat: u32,
        life: f32,
        speed: f32,
        /// Degrees: 0 right, 90 up.
        angle: f32,
        #[serde(default)]
        fan: f32,
        #[serde(default)]
        gravity: f32,
        #[serde(default)]
        sway: f32,
        size: [f32; 2],
        #[serde(default = "white")]
        colors: Vec<[f32; 3]>,
        /// With an event they only appear when another layer emits it, `per_event` at a time.
        event: Option<String>,
        #[serde(default)]
        per_event: u32,
        /// Points where it is heading, like a shooting star.
        #[serde(default)]
        follow: bool,
        /// Seconds between the event and the particles.
        #[serde(default)]
        delay: f32,
        /// Seconds they keep appearing, at `per_second`, after the event.
        #[serde(default)]
        duration: f32,
    },
    Button {
        zone: [f32; 4],
        action: Option<Action>,
        emits: Option<String>,
    },
    Race(RaceDef),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StateDef {
    when: When,
    file: String,
    /// How many beats one loop lasts. Without it, the GIF's own speed.
    beats: Option<f64>,
    /// Flips every so many beats.
    flip_every: Option<f64>,
    /// For `click`: also triggered when another layer emits this.
    event: Option<String>,
    /// Seconds it stays on the last frame.
    #[serde(default)]
    hold: f32,
    /// Only at this level; without it, it serves the levels that have none of their own.
    level: Option<u32>,
    /// Loops before moving on.
    #[serde(default = "once")]
    repeat: u32,
    /// What it signals to other layers when it starts.
    emits: Option<String>,
    /// Level it moves to when done; with several, a random one.
    #[serde(default)]
    next: Vec<u32>,
}

fn once() -> u32 {
    1
}

/// What a rectangle is painted with; the number is its index in `Scene::assets` or `Scene::effects`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paint {
    Light,
    Image(usize),
    Effect(usize),
}

#[derive(PartialEq)]
pub struct Quad {
    pub tex: Paint,
    pub layer: u32,
    pub center: [f32; 2],
    pub half: [f32; 2],
    pub rot: f32,
    pub mirror: bool,
    pub color: [f32; 4],
    pub add: bool,
}

struct State {
    when: When,
    tex: usize,
    beats: Option<f64>,
    flip_every: Option<f64>,
    event: Option<String>,
    hold: f32,
    level: Option<u32>,
    turns: u32,
    emits: Option<String>,
    next: Vec<u32>,
}

/// The states that satisfy `ok` at this level; if it has none of its own, the ones that serve any level.
fn pick(states: &[State], level: u32, ok: impl Fn(&State) -> bool) -> Vec<usize> {
    let find = |l: Option<u32>| (0..states.len()).filter(|&i| states[i].level == l && ok(&states[i])).collect::<Vec<_>>();
    let own = find(Some(level));
    if own.is_empty() { find(None) } else { own }
}

struct Character {
    pos: [f32; 2],
    width: f32,
    hit: Option<[f32; 4]>,
    bounce: f32,
    drift: [f32; 2],
    emits: Option<String>,
    states: Vec<State>,
    current: usize,
    time: f32,
    clicks: usize,
    /// What is left of the current action, last to first.
    queue: Vec<usize>,
    /// What it was asked while doing something else.
    wait: Option<String>,
    sober: f32,
    calm: f32,
    dizzy: f32,
    /// How much it wobbles now, in levels: changes gradually.
    sway: f32,
}

impl Character {
    fn start(&mut self, chain: Vec<usize>, events: &mut Vec<String>) {
        self.queue = chain.into_iter().rev().collect();
        self.step(events);
    }

    /// Starts the next thing in the queue.
    fn step(&mut self, events: &mut Vec<String>) -> bool {
        let Some(i) = self.queue.pop() else { return false };
        (self.current, self.time) = (i, 0.);
        events.extend(self.states[i].emits.clone());
        true
    }
}

struct Particle {
    tex: usize,
    pos: [f32; 2],
    vel: [f32; 2],
    age: f32,
    size: f32,
    color: [f32; 3],
    seed: f32,
}

enum Kind {
    /// Keeps its place so the indexes still match the file.
    Hidden,
    Image { tex: usize, area: [f32; 4], add: bool, base: f32, gain: f32, react: React, run: f32, jump: f32, pulse: f32, float: [f32; 2], tilt: f32, spin: f32, from: u32 },
    Effect { index: usize, area: [f32; 4], add: bool, base: f32, gain: f32, react: React, event: Option<String>, from: u32 },
    Text(Text),
    Light { center: [f32; 2], radius: [f32; 2], color: [f32; 3], base: f32, gain: f32, react: React, from: u32 },
    Character(Character),
    /// `since` is seconds since the last click; `lift`, how much the mouse raises it (0 to 1).
    Object { tex: Vec<usize>, area: [f32; 4], tilt: f32, jump: f32, emits: Option<String>, shown: usize, since: f32, lift: f32 },
    /// `since` is seconds since the last signal; `burst`, whether the burst is still to be released.
    Particles { def: Emitter, live: Vec<Particle>, debt: f32, since: f32, burst: bool },
    Button { hit: [f32; 4], action: Option<Action>, emits: Option<String> },
    Race(Box<Race>),
}

struct Text {
    tex: usize,
    /// What to write, or the time format.
    text: String,
    clock: bool,
    shown: String,
    pos: [f32; 2],
    size: f32,
    color: [f32; 3],
    font: String,
    weight: u32,
    edge: bool,
    align: Align,
    pulse: f32,
    base: f32,
    gain: f32,
    react: React,
    from: u32,
}

impl Text {
    fn now(&self) -> String {
        if self.clock { crate::i18n::date(&self.text) } else { self.text.clone() }
    }

    fn image(&self) -> Result<Asset, String> {
        text_image(&self.shown, &self.font, self.size.clamp(4., 1000.), self.weight, if self.edge { 0.12 } else { 0. })
    }
}

struct Emitter {
    tex: Vec<usize>,
    origin: [f32; 2],
    scatter: [f32; 2],
    rate: f32,
    always: bool,
    per_beat: u32,
    life: f32,
    speed: f32,
    angle: f32,
    arc: f32,
    gravity: f32,
    sway: f32,
    size: [f32; 2],
    colors: Vec<[f32; 3]>,
    event: Option<String>,
    per_event: u32,
    aim: bool,
    delay: f32,
    lasts: f32,
}

pub struct Scene {
    pub name: String,
    pub size: [f32; 2],
    pub sharp: bool,
    /// Files first, in the order of `files`; then the texts.
    pub assets: Vec<Asset>,
    pub files: Vec<String>,
    pub effects: Vec<Effect>,
    /// Images that must be uploaded to the card again.
    pub changed: Vec<usize>,
    layers: Vec<Kind>,
    pointer: Option<[f32; 2]>,
    /// For the effects: where the mouse is, following it gently, and in the center when it is somewhere else.
    pub mouse: [f32; 2],
    clicked: [f32; 2],
    /// The local time, from 0 to 24.
    pub hour: f32,
    pub time: f32,
    /// For snapshots: waits for the videos instead of skipping what has not arrived.
    pub patient: bool,
    last_beat: i64,
    rng: u32,
    events: Vec<String>,
    /// Progress of what scrolls, and its speed: slow in silence, fast with loud music.
    road: f32,
    pace: f32,
    /// Characters change it with `next`, and every layer sees it.
    level: u32,
}

/// Where a wallpaper's files come from. The editor caches them to avoid reading them on every change.
pub trait Source {
    fn asset(&mut self, name: &str) -> Result<Asset, String>;
    fn code(&mut self, name: &str) -> Result<String, String>;
}

pub struct Folder<'a>(pub &'a Path);

impl Source for Folder<'_> {
    fn asset(&mut self, name: &str) -> Result<Asset, String> {
        Asset::load(&self.0.join(name))
    }

    fn code(&mut self, name: &str) -> Result<String, String> {
        read(&self.0.join(name))
    }
}

/// Limits for a wallpaper made by anyone. Without them, one of a few bytes fills the computer's memory.
const MAX_LAYERS: usize = 200;
const MAX_PARTICLES: usize = 3000;
const MAX_COPIES: usize = 1000;
/// All images together; the whole engine gets 512 MB.
const MAX_IMAGE_BYTES: usize = 320 << 20;
const MAX_VIDEOS: usize = 4;
const MAX_TEXT: u64 = 1 << 20;

fn check_memory(assets: &[Asset]) -> Result<(), String> {
    let total: usize = assets.iter().map(Asset::bytes).sum();
    if total <= MAX_IMAGE_BYTES { Ok(()) } else { Err(tr!("the images of the wallpaper take more than {0} MB", MAX_IMAGE_BYTES >> 20)) }
}

pub fn read(file: &Path) -> Result<String, String> {
    if fs::metadata(file).is_ok_and(|m| m.len() > MAX_TEXT) {
        return Err(tr!("{0}: it is too big", file.display()));
    }
    fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))
}

/// Values for an effect's controls: the ones the person chose, or the defaults.
fn values(name: &str, code: &str, chosen: &toml::Table) -> Result<Vec<(String, Vec<f32>)>, String> {
    let number = |v: &toml::Value| v.as_float().or(v.as_integer().map(|i| i as f64)).map(|v| v as f32).filter(|v| v.is_finite());
    let one = |p: effect::Param| {
        let value = match chosen.get(&p.name) {
            None => p.default,
            Some(v) => {
                let v: Option<Vec<f32>> = v.as_array().map_or_else(|| number(v).map(|v| vec![v]), |a| a.iter().map(number).collect());
                v.filter(|v| v.len() == p.default.len()).ok_or(tr!("{0}: the setting “{1}” is not {2}", name, p.name, if p.control == Control::Color { tr!("a color") } else { tr!("a number") }))?
            }
        };
        Ok((p.name, value))
    };
    effect::params(code).map_err(|e| format!("{name}: {e}"))?.into_iter().map(one).collect()
}

fn inside(r: &[f32; 4], p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
}

pub(crate) fn stamp(p: &Path) -> Option<SystemTime> {
    fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl Scene {
    /// When the wallpaper or the code of any of its effects was last touched.
    pub(crate) fn edited(&self, dir: &Path) -> Option<SystemTime> {
        self.effects.iter().map(|e| dir.join(&e.name)).chain([manifest_file(dir)]).filter_map(|p| stamp(&p)).max()
    }

    pub fn load(dir: &Path) -> Result<Self, String> {
        Self::load_from(dir, &mut Folder(dir))
    }

    pub fn load_from(dir: &Path, source: &mut dyn Source) -> Result<Self, String> {
        let file = manifest_file(dir);
        let mut table = read_manifest(dir)?;
        if bundled::marked(dir) {
            i18n::localize(&mut table);
        }
        Self::build(table, dir, source).map_err(|e| format!("{}: {e}", file.display()))
    }

    pub fn build(table: toml::Table, dir: &Path, source: &mut dyn Source) -> Result<Self, String> {
        let m = Manifest::deserialize(table).map_err(|e| e.to_string())?;
        if !m.size.iter().all(|v| (16. ..=16384.).contains(v)) {
            return Err(tr!("size: the canvas must measure between 16 and 16384 pixels per side").into());
        }
        if m.layer.len() > MAX_LAYERS {
            return Err(tr!("a wallpaper can have up to {0} layers", MAX_LAYERS));
        }
        let (mut assets, mut files, mut effects) = (Vec::new(), Vec::new(), Vec::new());
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut layer = |n: usize, mut t: toml::Table| -> Result<Kind, String> {
            t.remove("name");
            if t.remove("hidden").and_then(|v| v.as_bool()) == Some(true) {
                return Ok(Kind::Hidden);
            }
            let kind = t.get("type").and_then(|v| v.as_str()).unwrap_or(tr!("no type")).to_string();
            Self::layer(t, m.size, dir, source, &mut assets, &mut files, &mut effects, &mut seen).map_err(|e| tr!("layer {0} ({1}): {2}", n + 1, kind, e))
        };
        let mut layers = Vec::new();
        for (n, t) in m.layer.into_iter().enumerate() {
            layers.push(layer(n, t)?);
        }
        for l in &mut layers {
            match l {
                Kind::Race(r) => r.write(&mut assets)?,
                Kind::Text(t) => {
                    (t.shown, t.tex) = (t.now(), assets.len());
                    assets.push(t.image()?);
                }
                _ => {}
            }
            check_memory(&assets)?;
        }
        if assets.iter().filter(|a| a.video.is_some()).count() > MAX_VIDEOS {
            return Err(tr!("a wallpaper can have up to {0} videos", MAX_VIDEOS));
        }
        // So they do not always come out the same in the same order; never zero, or the generator stays at zero.
        let rng = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() | 1);
        Ok(Scene { name: m.name, size: m.size, sharp: m.pixelated, assets, files, effects, changed: Vec::new(), layers, pointer: None, mouse: m.size.map(|v| v / 2.), clicked: m.size.map(|v| v / 2.), hour: i18n::hour(), time: 0., patient: false, last_beat: 0, rng, events: Vec::new(), road: 0., pace: 0.3, level: 0 })
    }

    #[allow(clippy::too_many_arguments)]
    fn layer(t: toml::Table, size: [f32; 2], dir: &Path, source: &mut dyn Source, assets: &mut Vec<Asset>, files: &mut Vec<String>, effects: &mut Vec<Effect>, seen: &mut HashMap<String, usize>) -> Result<Kind, String> {
        let def = LayerDef::deserialize(t).map_err(|e| e.to_string())?;
        let full = [0., 0., size[0], size[1]];
        let flat = |area: &[f32; 4]| area[2] <= 0. || area[3] <= 0.;
        if let LayerDef::Image { area: Some(a), .. } | LayerDef::Effect { area: Some(a), .. } | LayerDef::Object { area: a, .. } = &def
            && flat(a)
        {
            return Err(tr!("the width and height of `area` must be greater than zero").into());
        }
        if let LayerDef::Effect { file, settings, .. } = &def {
            let code = source.code(file)?;
            effects.push(Effect { values: values(file, &code, settings)?, name: file.clone(), source: code, since: 3600., touch: [0.; 2], pictures: [None; 2] });
        }
        let mut tex = |name: String| -> Result<usize, String> {
            if let Some(&i) = seen.get(&name) {
                return Ok(i);
            }
            assets.push(source.asset(&name)?);
            check_memory(assets)?;
            files.push(name.clone());
            seen.insert(name, assets.len() - 1);
            Ok(assets.len() - 1)
        };
            Ok(match def {
                LayerDef::Image { file, area, add, base, strength, react, scroll, jump, pulse, float, tilt, spin, from_level } => {
                    Kind::Image { tex: tex(file)?, area: area.unwrap_or(full), add, base, gain: strength, react, run: scroll, jump, pulse, float, tilt, spin, from: from_level }
                }
                LayerDef::Effect { area, add, base, strength, react, event, from_level, picture, mask, .. } => {
                    let index = effects.len() - 1;
                    for (to, name) in effects[index].pictures.iter_mut().zip([picture, mask]) {
                        *to = name.map(&mut tex).transpose()?;
                    }
                    Kind::Effect { index, area: area.unwrap_or(full), add, base, gain: strength, react, event, from: from_level }
                }
                LayerDef::Text { text, clock, x, y, height, color, font, weight, outline, align, pulse, base, strength, react, from_level } => {
                    Kind::Text(Text { tex: 0, text, clock, shown: String::new(), pos: [x, y], size: height, color, font, weight, edge: outline, align, pulse, base, gain: strength, react, from: from_level })
                }
                LayerDef::Light { center, radius, color, base, strength, react, from_level } => {
                    Kind::Light { center, radius, color, base, gain: strength, react, from: from_level }
                }
                LayerDef::Character { x, y, width, zone, bounce, sway, emits, level_down_every, wobble, state } => {
                    let mut states = Vec::new();
                    for s in state {
                        states.push(State { when: s.when, tex: tex(s.file)?, beats: s.beats, flip_every: s.flip_every, event: s.event, hold: s.hold, level: s.level, turns: s.repeat.max(1), emits: s.emits, next: s.next });
                    }
                    let current = states.iter().position(|s| s.when == When::Rest && s.level.is_none_or(|l| l == 0)).ok_or(tr!("every character needs a \"rest\" state"))?;
                    Kind::Character(Character {
                        pos: [x, y],
                        width,
                        hit: zone,
                        bounce,
                        drift: sway,
                        emits,
                        states,
                        current,
                        time: 0.,
                        clicks: 0,
                        queue: Vec::new(),
                        wait: None,
                        sober: level_down_every,
                        calm: 0.,
                        dizzy: wobble,
                        sway: 0.,
                    })
                }
                LayerDef::Object { files, area, tilt, jump, emits } => {
                    if files.is_empty() {
                        return Err(tr!("every object needs at least one file").into());
                    }
                    let tex = files.into_iter().map(&mut tex).collect::<Result<_, _>>()?;
                    Kind::Object { tex, area, tilt, jump, emits, shown: 0, since: 60., lift: 0. }
                }
                LayerDef::Particles { files, origin, spread, per_second, always, per_beat, life, speed, angle, fan, gravity, sway, size, colors, event, per_event, follow, delay, duration } => {
                    if files.is_empty() || colors.is_empty() {
                        return Err(tr!("particles need at least one file and one color").into());
                    }
                    let def = Emitter {
                        tex: files.into_iter().map(&mut tex).collect::<Result<_, _>>()?,
                        origin,
                        scatter: match spread {
                            Both::Same(v) => [v; 2],
                            Both::Each(v) => v,
                        },
                        rate: per_second.clamp(0., 2000.),
                        always,
                        per_beat,
                        life: life.max(0.1),
                        speed,
                        angle,
                        arc: fan,
                        gravity,
                        sway,
                        size,
                        colors,
                        event,
                        per_event,
                        aim: follow,
                        delay,
                        lasts: duration,
                    };
                    Kind::Particles { def, live: Vec::new(), debt: 0., since: 3600., burst: false }
                }
                LayerDef::Button { zone, action, emits } => Kind::Button { hit: zone, action, emits },
                LayerDef::Race(def) => Kind::Race(Box::new(Race::load(def, dir, &mut tex)?)),
            })
    }

    /// Continues where the previous version of the same wallpaper was: editing does not restart everything.
    pub fn adopt(&mut self, old: Scene) {
        (self.time, self.road, self.pace, self.level, self.last_beat, self.rng, self.pointer) = (old.time, old.road, old.pace, old.level, old.last_beat, old.rng, old.pointer);
        if self.files != old.files || self.layers.len() != old.layers.len() {
            return;
        }
        for (new, old) in self.layers.iter_mut().zip(old.layers) {
            match (new, old) {
                (Kind::Particles { live, debt, since, .. }, Kind::Particles { live: l, debt: d, since: s, .. }) => (*live, *debt, *since) = (l, d, s),
                (Kind::Character(new), Kind::Character(old)) if new.states.len() == old.states.len() => {
                    (new.current, new.time, new.queue, new.calm, new.sway) = (old.current, old.time, old.queue, old.calm, old.sway);
                }
                _ => {}
            }
        }
    }

    /// Areas that respond to the mouse, in wallpaper coordinates.
    pub fn hits(&self) -> impl Iterator<Item = [f32; 4]> + '_ {
        self.layers.iter().filter_map(|l| match l {
            Kind::Character(c) => c.hit,
            Kind::Button { hit, .. } => Some(*hit),
            Kind::Object { area, .. } => Some(*area),
            Kind::Race(r) => Some(r.hit()),
            _ => None,
        })
    }

    /// Where a layer of the file is, so the editor can grab it with the mouse.
    pub fn bounds(&self, layer: usize) -> Option<[f32; 4]> {
        match self.layers.get(layer)? {
            Kind::Hidden => None,
            Kind::Image { area, .. } | Kind::Effect { area, .. } | Kind::Object { area, .. } | Kind::Button { hit: area, .. } => Some(*area),
            Kind::Light { center: [x, y], radius: [w, h], .. } => Some([x - w, y - h, w * 2., h * 2.]),
            Kind::Text(t) => Some(self.text_box(t)),
            Kind::Particles { def, .. } => {
                let [w, h] = def.scatter.map(|v| v.max(80.));
                Some([def.origin[0] - w / 2., def.origin[1] - h / 2., w, h])
            }
            Kind::Character(c) => {
                let [w, h] = self.assets[c.states[c.current].tex].canvas.map(|v| v as f32);
                Some([c.pos[0], c.pos[1], c.width, c.width * h / w])
            }
            Kind::Race(r) => Some(r.hit()),
        }
    }

    pub fn pointer(&mut self, p: Option<[f32; 2]>) {
        self.pointer = p;
    }

    pub fn click(&mut self, p: [f32; 2]) -> Option<Action> {
        self.clicked = p;
        // Front to back, as they are seen.
        for l in self.layers.iter_mut().rev() {
            match l {
                Kind::Button { hit, action, emits } if inside(hit, p) => {
                    self.events.extend(emits.clone());
                    return *action;
                }
                Kind::Character(c) if c.hit.is_some_and(|h| inside(&h, p)) => {
                    self.events.extend(c.emits.clone());
                    let options = pick(&c.states, self.level, |s| s.when == When::Click && s.event.is_none());
                    // The consequences of a level are not interrupted.
                    if !options.is_empty() && c.states[c.current].when != When::Enter {
                        c.start(vec![options[c.clicks % options.len()]], &mut self.events);
                        c.clicks += 1;
                    }
                    return None;
                }
                Kind::Object { tex, area, emits, shown, since, .. } if inside(area, p) => {
                    self.events.extend(emits.clone());
                    (*shown, *since) = ((*shown + 1) % tex.len(), 0.);
                    return None;
                }
                Kind::Race(r) => {
                    if r.click(p) {
                        return None;
                    }
                }
                _ => {}
            }
        }
        None
    }

    pub fn update(&mut self, dt: f32, audio: &Snapshot) {
        // It restarts long before an f32 loses its decimals.
        self.time = (self.time + dt) % 36_000.;
        self.hour = i18n::hour();
        for (i, a) in self.assets.iter_mut().enumerate() {
            if a.play(self.time, self.patient) && !self.changed.contains(&i) {
                self.changed.push(i);
            }
        }
        let to = self.pointer.unwrap_or(self.size.map(|v| v / 2.));
        for (at, to) in self.mouse.iter_mut().zip(to) {
            *at += (to - *at) * (dt * 5.).min(1.);
        }
        let beat = audio.beats() as i64;
        let new_beat = audio.music && beat > self.last_beat;
        let new_phrase = audio.music && beat / PHRASE != self.last_beat / PHRASE;
        let pace = if audio.energetic { 1.6 } else if audio.music { 1. } else { 0.3 };
        self.pace += (pace - self.pace) * (dt * 1.5).min(1.);
        // In a race, the scenery moves with the runners.
        if let Some(p) = self.layers.iter().find_map(|l| if let Kind::Race(r) = l { Some(r.pace) } else { None }) {
            self.pace = p;
        }
        self.road = (self.road + self.pace * dt) % 36_000.;
        let events = std::mem::take(&mut self.events);
        self.last_beat = beat;
        let mut rng = self.rng;
        let mut rand = || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            (rng >> 8) as f32 / (1 << 24) as f32
        };
        let mut emitted = Vec::new();
        for l in &mut self.layers {
            match l {
                Kind::Effect { index, event: Some(event), .. } => {
                    let e = &mut self.effects[*index];
                    if events.contains(event) {
                        (e.since, e.touch) = (0., self.clicked);
                    } else {
                        e.since = (e.since + dt).min(3600.);
                    }
                }
                Kind::Text(t) if t.clock => {
                    let now = t.now();
                    if now != t.shown {
                        t.shown = now;
                        // If it cannot be written, the previous time stays.
                        if let Ok(image) = t.image() {
                            self.assets[t.tex] = image;
                            // It may have changed again before being drawn.
                            if !self.changed.contains(&t.tex) {
                                self.changed.push(t.tex);
                            }
                        }
                    }
                }
                Kind::Object { area, since, lift, .. } => {
                    *since += dt;
                    let over = self.pointer.is_some_and(|p| inside(area, p));
                    *lift += (if over { 1. } else { 0. } - *lift) * (dt * 12.).min(1.);
                }
                Kind::Character(c) => {
                    c.time += dt;
                    let answers = |c: &Character, level: u32, e: &str| pick(&c.states, level, |s| s.when == When::Click && s.event.as_deref() == Some(e));
                    if let Some(e) = events.iter().find(|e| !answers(c, self.level, e).is_empty()) {
                        c.wait = Some(e.clone());
                    }
                    let s = &c.states[c.current];
                    let length = self.assets[s.tex].length();
                    let ended = c.time >= length * s.turns as f32 + s.hold;
                    let acting = matches!(s.when, When::Click | When::Enter);
                    let steady = if acting { 0. } else { self.level as f32 };
                    c.sway += (steady - c.sway) * (dt * 2.).min(1.);
                    if acting && ended {
                        if c.step(&mut emitted) {
                            continue;
                        }
                        let next = &c.states[c.current].next;
                        if !next.is_empty() {
                            self.level = next[(rand() * next.len() as f32) as usize % next.len()];
                            let chain = pick(&c.states, self.level, |s| s.when == When::Enter);
                            if !chain.is_empty() {
                                c.wait = None;
                                c.start(chain, &mut emitted);
                                continue;
                            }
                        }
                    }
                    // What belongs to a level finishes before attending to anything else.
                    if acting && !ended && c.states[c.current].level.is_some() {
                        continue;
                    }
                    if let Some(e) = c.wait.take() {
                        let chain = answers(c, self.level, &e);
                        if !chain.is_empty() {
                            c.calm = 0.;
                            c.start(chain, &mut emitted);
                            continue;
                        }
                    }
                    if acting && !ended {
                        continue;
                    }
                    c.calm = if acting { 0. } else { c.calm + dt };
                    if c.sober > 0. && self.level > 0 && c.calm >= c.sober {
                        c.calm = 0.;
                        self.level -= 1;
                    }
                    let hover = self.pointer.is_some_and(|p| c.hit.is_some_and(|h| inside(&h, p)));
                    let has = |w: When| !pick(&c.states, self.level, |s| s.when == w).is_empty();
                    let want = match () {
                        _ if audio.energetic && has(When::Energy) => When::Energy,
                        _ if audio.music && has(When::Music) => When::Music,
                        _ if hover && has(When::Hover) => When::Hover,
                        _ => When::Rest,
                    };
                    let s = &c.states[c.current];
                    let synced = s.beats.is_some();
                    let old = s.level.is_some_and(|l| l != self.level);
                    if s.when != want || old || (ended && !synced) || (new_phrase && synced) {
                        let options = pick(&c.states, self.level, |s| s.when == want);
                        if !options.is_empty() {
                            (c.current, c.time) = (options[(rand() * options.len() as f32) as usize % options.len()], 0.);
                        }
                    }
                }
                Kind::Particles { def, live, debt, since, burst } => {
                    live.retain_mut(|p| {
                        p.age += dt;
                        p.vel[1] += def.gravity * dt;
                        p.pos[0] += (p.vel[0] + (p.age * 3. + p.seed * 6.).sin() * def.sway) * dt;
                        p.pos[1] += p.vel[1] * dt;
                        p.age < def.life
                    });
                    if let Some(event) = &def.event {
                        if events.contains(event) {
                            (*since, *burst) = (0., true);
                        }
                        if *burst && *since >= def.delay {
                            *burst = false;
                            *debt += def.per_event as f32;
                        }
                        if (def.delay..def.delay + def.lasts).contains(since) {
                            *debt += def.rate * dt;
                        }
                        *since += dt;
                    } else if def.always {
                        *debt += def.rate * dt;
                    } else if audio.music {
                        *debt += def.rate * audio.level * dt + if new_beat { def.per_beat as f32 } else { 0. };
                    }
                    let born = (*debt as usize).min(MAX_PARTICLES.saturating_sub(live.len()));
                    *debt = debt.fract();
                    for _ in 0..born {
                        let angle = (def.angle + (rand() - 0.5) * def.arc).to_radians();
                        let speed = def.speed * (0.7 + 0.6 * rand());
                        live.push(Particle {
                            tex: def.tex[(rand() * def.tex.len() as f32) as usize % def.tex.len()],
                            pos: [def.origin[0] + (rand() - 0.5) * def.scatter[0], def.origin[1] + (rand() - 0.5) * def.scatter[1]],
                            vel: [angle.cos() * speed, -angle.sin() * speed],
                            age: 0.,
                            size: def.size[0] + (def.size[1] - def.size[0]) * rand(),
                            color: def.colors[(rand() * def.colors.len() as f32) as usize % def.colors.len()],
                            seed: rand(),
                        });
                    }
                }
                Kind::Race(r) => r.update(dt, self.pace * dt, audio, &mut rand, &mut emitted),
                _ => {}
            }
        }
        self.events.extend(emitted);
        self.rng = rng;
    }

    fn text_box(&self, t: &Text) -> [f32; 4] {
        let [w, h] = self.assets[t.tex].canvas.map(|v| v as f32);
        let left = match t.align {
            Align::Left => 0.,
            Align::Center => w / 2.,
            Align::Right => w,
        };
        [t.pos[0] - left, t.pos[1], w, h]
    }

    pub fn draw(&self, audio: &Snapshot, out: &mut Vec<Quad>) {
        for (i, l) in self.layers.iter().enumerate() {
            match l {
                Kind::Image { from, .. } | Kind::Light { from, .. } | Kind::Effect { from, .. } | Kind::Text(Text { from, .. }) if self.level < *from => {}
                Kind::Image { tex, area: [x, y, w, h], add, base, gain, react, run, jump, pulse, float, tilt, spin, .. } => {
                    let a = (base + gain * react.value(audio, self.time, i as f32)).clamp(0., 1.);
                    let bob = if float[1] > 0. { float[0] * (self.time * std::f32::consts::TAU / float[1]).sin() } else { 0. };
                    let y = y - jump * audio.hit() + bob;
                    let grow = 1. + pulse * audio.hit();
                    let asset = &self.assets[*tex];
                    let frame = if asset.frames.len() > 1 { asset.at(self.time % asset.length()) as u32 } else { 0 };
                    // An animation only stores the part with a drawing.
                    let [cw, ch] = asset.canvas.map(|v| v as f32);
                    let [cx, cy, pw, ph] = asset.crop.map(|v| v as f32);
                    let mid = [(cx + pw / 2.) / cw - 0.5, (cy + ph / 2.) / ch - 0.5];
                    let rot = (tilt + spin * self.time).to_radians();
                    let (sin, cos) = rot.sin_cos();
                    let off = [mid[0] * w * grow, mid[1] * h * grow];
                    // Copies side by side until the canvas is covered, shifted by the progress so far.
                    let shift = if *run == 0. { 0. } else { (self.road * run).rem_euclid(*w) };
                    let copies = if *run == 0. { 1 } else { ((self.size[0] - x) / w).ceil().max(0.).min(MAX_COPIES as f32) as usize + 1 };
                    out.extend((0..copies).map(|n| Quad {
                        tex: Paint::Image(*tex),
                        layer: frame,
                        center: [x - shift + w * (n as f32 + 0.5) + off[0] * cos - off[1] * sin, y + h / 2. + off[0] * sin + off[1] * cos],
                        half: [w / 2. * grow * pw / cw, h / 2. * grow * ph / ch],
                        rot,
                        mirror: false,
                        color: [1., 1., 1., a],
                        add: *add,
                    }));
                }
                Kind::Effect { index, area: [x, y, w, h], add, base, gain, react, .. } => {
                    let a = (base + gain * react.value(audio, self.time, i as f32)).clamp(0., 1.);
                    out.push(Quad { tex: Paint::Effect(*index), layer: 0, center: [x + w / 2., y + h / 2.], half: [w / 2., h / 2.], rot: 0., mirror: false, color: [1., 1., 1., a], add: *add });
                }
                Kind::Text(t) => {
                    let a = (t.base + t.gain * t.react.value(audio, self.time, i as f32)).clamp(0., 1.);
                    let grow = 1. + t.pulse * audio.hit();
                    let [x, y, w, h] = self.text_box(t);
                    let [r, g, b] = t.color;
                    out.push(Quad { tex: Paint::Image(t.tex), layer: 0, center: [x + w / 2., y + h / 2.], half: [w / 2. * grow, h / 2. * grow], rot: 0., mirror: false, color: [r, g, b, a], add: false });
                }
                Kind::Object { tex, area: [x, y, w, h], tilt, jump, shown, since, lift, .. } => {
                    // A jump that fades on its own, and slightly bigger with the mouse over it.
                    let hop = (since * 9.).sin().abs() * (-since * 3.).exp();
                    let grow = 1. + 0.06 * lift;
                    let sway = tilt + (self.time * 1.3 + i as f32).sin() * 0.8 * lift + (since * 22.).sin() * 7. * (-since * 4.).exp();
                    out.push(Quad {
                        tex: Paint::Image(tex[*shown]),
                        layer: 0,
                        center: [x + w / 2., y + h / 2. - jump * hop - 6. * lift],
                        half: [w / 2. * grow, h / 2. * grow],
                        rot: sway.to_radians(),
                        mirror: false,
                        color: [1.; 4],
                        add: false,
                    });
                }
                Kind::Light { center, radius, color: [r, g, b], base, gain, react, .. } => {
                    let a = (base + gain * react.value(audio, self.time, i as f32)).clamp(0., 1.);
                    out.push(Quad { tex: Paint::Light, layer: 0, center: *center, half: *radius, rot: 0., mirror: false, color: [*r, *g, *b, a], add: true });
                }
                Kind::Character(Character { pos, width, bounce, drift: [far, every], states, current, time, dizzy, sway, .. }) => {
                    let ahead = if *every > 0. { far * (self.time * std::f32::consts::TAU / every + i as f32).sin() } else { 0. };
                    let s = &states[*current];
                    let asset = &self.assets[s.tex];
                    let beats = audio.beats();
                    let frame = match s.beats {
                        Some(n) => asset.frames[((beats / n).fract() * asset.frames.len() as f64) as usize % asset.frames.len()].tex,
                        None => asset.at(*time),
                    };
                    let mirror = s.flip_every.is_some_and(|n| (beats / n) as i64 % 2 == 1);
                    let k = width / asset.canvas[0] as f32;
                    let height = asset.canvas[1] as f32 * k;
                    let [cx, cy, cw, ch] = asset.crop.map(|v| v as f32 * k);
                    let x = if mirror { width - cx - cw } else { cx };
                    // It stretches from the feet.
                    let stretch = 1. + bounce * React::Beat.value(audio, self.time, 0.);
                    let bottom = pos[1] + height - (height - cy - ch) * stretch;
                    // It wobbles turning on its feet.
                    let rot = (dizzy * sway * (self.time * 1.7).sin()).to_radians();
                    out.push(Quad {
                        tex: Paint::Image(s.tex),
                        layer: frame as u32,
                        center: [pos[0] + ahead + x + cw / 2. + rot.sin() * ch * stretch / 2., bottom - rot.cos() * ch * stretch / 2.],
                        half: [cw / 2., ch * stretch / 2.],
                        rot,
                        mirror,
                        color: [1.; 4],
                        add: false,
                    });
                }
                Kind::Particles { def, live, .. } => out.extend(live.iter().map(|p| {
                    let t = p.age / def.life;
                    let [w, h] = self.assets[p.tex].canvas.map(|v| v as f32);
                    let half = p.size / 2. * (t * 8.).min(1.);
                    Quad {
                        tex: Paint::Image(p.tex),
                        layer: 0,
                        center: p.pos,
                        half: [half * w / h, half],
                        rot: if def.aim { p.vel[1].atan2(p.vel[0]) } else { (p.age * 2. + p.seed * 6.).sin() * 0.3 },
                        mirror: false,
                        color: [p.color[0], p.color[1], p.color[2], (1. - t).min(0.5) * 2.],
                        add: false,
                    }
                })),
                Kind::Race(r) => r.draw(&self.assets, audio, self.pointer, out),
                Kind::Button { .. } | Kind::Hidden => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Scene {
        let dir = std::env::temp_dir().join(format!("vitral-test-{}-{:?}", std::process::id(), std::thread::current().id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.svg"), r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"/>"#).unwrap();
        fs::write(
            dir.join("wallpaper.toml"),
            r#"
            name = "Prueba"
            [[layer]]
            type = "character"
            x = 0
            y = 0
            width = 100
            zone = [0, 0, 100, 100]
            state = [
              { when = "rest", file = "a.svg" },
              { when = "hover", file = "a.svg" },
              { when = "music", file = "a.svg", beats = 2 },
              { when = "energy", file = "a.svg", beats = 1 },
              { when = "click", file = "a.svg" },
              { when = "click", file = "a.svg", event = "card" },
            ]
            [[layer]]
            type = "particles"
            files = ["a.svg"]
            origin = [0, 0]
            per_beat = 2
            life = 1
            speed = 10
            angle = 90
            size = [5, 10]
            [[layer]]
            type = "button"
            zone = [200, 0, 50, 50]
            action = "pause-music"
            [[layer]]
            type = "object"
            files = ["a.svg", "a.svg"]
            area = [300, 0, 50, 50]
            jump = 20
            emits = "card"
            [[layer]]
            type = "particles"
            files = ["a.svg"]
            origin = [0, 0]
            life = 1
            speed = 10
            angle = 90
            size = [5, 10]
            event = "card"
            per_event = 7
            [[layer]]
            type = "image"
            file = "a.svg"
            area = [0, 0, 500, 100]
            scroll = 400
            "#,
        )
        .unwrap();
        let s = Scene::load(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        s
    }

    fn state(s: &Scene) -> When {
        let Kind::Character(Character { states, current, .. }) = &s.layers[0] else { panic!() };
        states[*current].when
    }

    #[test]
    fn character_reacts_to_music_mouse_and_clicks() {
        let mut s = scene();
        let (quiet, soft, loud) = (Snapshot::fake(false, false, 0.), Snapshot::fake(true, false, 5.), Snapshot::fake(true, true, 9.));
        s.update(0.03, &quiet);
        assert_eq!(state(&s), When::Rest);
        s.pointer(Some([50., 50.]));
        s.update(0.03, &quiet);
        assert_eq!(state(&s), When::Hover);
        s.update(0.03, &soft);
        assert_eq!(state(&s), When::Music);
        s.update(0.03, &loud);
        assert_eq!(state(&s), When::Energy);
        assert_eq!(s.click([50., 50.]), None);
        s.update(0.5, &loud);
        assert_eq!(state(&s), When::Click);
        s.update(0.6, &loud);
        assert_eq!(state(&s), When::Energy);
        assert_eq!(s.click([210., 10.]), Some(Action::PauseMusic));
        assert_eq!(s.click([500., 10.]), None);
    }

    #[test]
    fn an_object_signals_other_layers() {
        let mut s = scene();
        let count = |s: &Scene| if let Kind::Particles { live, .. } = &s.layers[4] { live.len() } else { 0 };
        let music = Snapshot::fake(true, false, 3.);
        s.update(0.03, &music);
        assert_eq!(count(&s), 0);
        let mut out = Vec::new();
        s.draw(&music, &mut out);
        assert!(out.iter().all(|q| q.center.iter().chain(&q.half).chain([&q.rot]).all(|v| v.is_finite())), "visible before the first click");
        assert_eq!(s.click([310., 10.]), None);
        s.update(0.03, &music);
        let Kind::Character(Character { states, current, .. }) = &s.layers[0] else { panic!() };
        assert_eq!(states[*current].event.as_deref(), Some("card"));
        assert_eq!(count(&s), 7);
        let Kind::Object { shown, .. } = &s.layers[3] else { panic!() };
        assert_eq!(*shown, 1);
        s.update(0.03, &music);
        assert_eq!(count(&s), 7);
    }

    #[test]
    fn gets_drunk_passes_out_and_recovers() {
        let dir = std::env::temp_dir().join(format!("vitral-levels-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.svg"), r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>"#).unwrap();
        let toml = r#"
            name = "x"
            [[layer]]
            type = "character"
            x = 0
            y = 0
            width = 100
            zone = [0, 0, 100, 100]
            emits = "trago"
            level_down_every = 5
            state = [
              { when = "rest", file = "a.svg" },
              { when = "music", file = "a.svg", beats = 1 },
              { when = "click", event = "trago", level = 0, file = "a.svg" },
              { when = "click", event = "trago", level = 0, file = "a.svg", next = [1] },
              { when = "click", event = "trago", level = 1, file = "a.svg", next = [2] },
              { when = "enter", level = 2, file = "a.svg", hold = 2, emits = "desmayo" },
              { when = "enter", level = 2, file = "a.svg", next = [0] },
            ]
            [[layer]]
            type = "particles"
            files = ["a.svg"]
            origin = [0, 0]
            life = 60
            speed = 1
            angle = 90
            size = [5, 10]
            event = "desmayo"
            delay = 1
            duration = 1
            per_second = 20
        "#;
        fs::write(dir.join("wallpaper.toml"), toml).unwrap();
        let mut s = Scene::load(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        let run = |s: &mut Scene, secs: f32, music: bool| (0..(secs / 0.05) as usize).for_each(|_| s.update(0.05, &Snapshot::fake(music, false, 1.)));
        let now = |s: &Scene| if let Kind::Character(c) = &s.layers[0] { (s.level, c.current) } else { panic!() };
        let drops = |s: &Scene| if let Kind::Particles { live, .. } = &s.layers[1] { live.len() } else { panic!() };

        s.click([10., 10.]);
        run(&mut s, 0.5, false);
        assert_eq!(now(&s), (0, 2));
        // A click in the middle of a drink waits its turn, and the music does not cut it.
        s.click([10., 10.]);
        run(&mut s, 1., true);
        assert_eq!(now(&s), (0, 3));
        run(&mut s, 1., true);
        assert_eq!(now(&s), (1, 4));
        run(&mut s, 1.2, false);
        assert_eq!(now(&s), (2, 5));
        assert_eq!(drops(&s), 0, "the delay");
        // Passed out, it does not respond.
        s.click([10., 10.]);
        run(&mut s, 1.6, false);
        assert_eq!(now(&s), (2, 5));
        assert!((18..=21).contains(&drops(&s)), "{}", drops(&s));
        run(&mut s, 2.5, false);
        assert_eq!(now(&s), (0, 0));
        // After a single drink, it recovers on its own.
        s.click([10., 10.]);
        run(&mut s, 3., false);
        assert_eq!(now(&s), (1, 0));
        run(&mut s, 5., false);
        assert_eq!(now(&s), (0, 0));
    }

    #[test]
    fn scrolling_always_covers_the_canvas() {
        let mut s = scene();
        for step in 0..400 {
            s.update(0.09, &Snapshot::fake(true, step % 2 == 0, step as f64));
            let mut out = Vec::new();
            s.draw(&Snapshot::fake(false, false, 0.), &mut out);
            let road: Vec<_> = out.iter().filter(|q| q.half == [250., 50.]).map(|q| (q.center[0] - 250., q.center[0] + 250.)).collect();
            assert!(road[0].0 <= 0.01 && road.last().unwrap().1 >= 1919.9, "{road:?}");
            assert!(road.windows(2).all(|w| (w[0].1 - w[1].0).abs() < 0.1), "{road:?}");
        }
    }

    #[test]
    fn particles_appear_with_the_beat_and_die() {
        let mut s = scene();
        let count = |s: &Scene| if let Kind::Particles { live, .. } = &s.layers[1] { live.len() } else { 0 };
        s.update(0.03, &Snapshot::fake(true, false, 3.));
        assert_eq!(count(&s), 2);
        s.update(1.1, &Snapshot::fake(false, false, 3.));
        assert_eq!(count(&s), 0);
    }

    /// A source without a disk: every image measures 40x20 and the code is always the same.
    struct Fake;

    impl Source for Fake {
        fn asset(&mut self, name: &str) -> Result<Asset, String> {
            if name == "missing" { Err("not there".into()) } else { Ok(Asset::rgba(40, 20, vec![255; 40 * 20 * 4])) }
        }
        fn code(&mut self, _: &str) -> Result<String, String> {
            Ok("uniform float v; // 0..3 = 1 V\nuniform vec3 c; // color = 1 0 0 C\nvec4 effect(vec2 uv) { return vec4(c, v); }".into())
        }
    }

    fn build(layers: &str) -> Result<Scene, String> {
        Scene::build(toml::from_str(&format!("name = \"x\"\n{layers}")).unwrap(), Path::new("/"), &mut Fake)
    }

    #[test]
    fn effects_texts_and_hidden_layers() {
        let mut s = build(
            r#"
            [[layer]]
            type = "image"
            file = "a"
            name = "Mi foto"
            hidden = true
            [[layer]]
            type = "effect"
            file = "x.glsl"
            settings = { v = 2 }
            event = "toque"
            [[layer]]
            type = "text"
            text = "%Y"
            clock = true
            x = 500
            y = 100
            height = 40
            align = "right"
            [[layer]]
            type = "button"
            zone = [0, 0, 10, 10]
            emits = "toque"
            "#,
        )
        .unwrap();
        assert_eq!(s.effects[0].values, [("v".to_string(), vec![2.]), ("c".to_string(), vec![1., 0., 0.])]);
        assert_eq!(s.bounds(0), None);
        assert_eq!(s.bounds(1), Some([0., 0., 1920., 1080.]));
        let [x, _, w, _] = s.bounds(2).unwrap();
        assert!(w > 40. && (x + w - 500.).abs() < 0.01, "grows to the left");
        let Kind::Text(t) = &mut s.layers[2] else { panic!() };
        assert!(t.shown.len() == 4 && t.shown.starts_with("20"), "{}", t.shown);
        // When the time changes it asks to upload the new image, only once.
        t.shown = "1999".into();
        let quiet = Snapshot::fake(false, false, 0.);
        s.click([5., 5.]);
        s.update(0.03, &quiet);
        assert_eq!((std::mem::take(&mut s.changed), s.effects[0].since), (vec![0], 0.));
        s.update(0.03, &quiet);
        assert!(s.changed.is_empty() && s.effects[0].since > 0.);
        // If it changes twice without being drawn, only one is uploaded.
        for _ in 0..2 {
            let Kind::Text(t) = &mut s.layers[2] else { panic!() };
            t.shown = "1999".into();
            s.update(0.03, &quiet);
        }
        assert_eq!(std::mem::take(&mut s.changed), [0]);
        let mut out = Vec::new();
        s.draw(&quiet, &mut out);
        assert_eq!(out.iter().map(|q| q.tex).collect::<Vec<_>>(), [Paint::Effect(0), Paint::Image(0)]);
    }

    #[test]
    fn errors_name_the_layer() {
        for (layers, want) in [
            ("[[layer]]\ntype = \"image\"\nfile = \"a\"\n[[layer]]\ntype = \"image\"\nfile = \"missing\"", "layer 2 (image): not there"),
            ("[[layer]]\ntype = \"image\"\nfile = \"a\"\narea = [0, 0, 0, 5]", "greater than zero"),
            ("[[layer]]\ntype = \"image\"\nfile = \"a\"\ncolor = 1", "color"),
            ("[[layer]]\ntype = \"effect\"\nfile = \"a\"\nsettings = { c = 1 }", "“c” is not a color"),
            ("size = [0, 5]", "size"),
        ] {
            let e = build(layers).err().unwrap();
            assert!(e.contains(want), "{e}");
        }
    }

    #[test]
    fn foreign_wallpapers_cannot_ask_for_too_much() {
        let mut s = build(
            r#"
            [[layer]]
            type = "button"
            zone = [0, 0, 9, 9]
            emits = "x"
            [[layer]]
            type = "particles"
            files = ["a"]
            origin = [0, 0]
            life = 1e30
            speed = 1
            angle = 0
            size = [1, 2]
            event = "x"
            per_event = 4000000000
            [[layer]]
            type = "image"
            file = "a"
            area = [-1e30, 0, 0.00001, 9]
            scroll = 1
            "#,
        )
        .unwrap();
        let quiet = Snapshot::fake(false, false, 0.);
        for _ in 0..3 {
            s.click([5., 5.]);
            s.update(0.03, &quiet);
        }
        let mut out = Vec::new();
        s.draw(&quiet, &mut out);
        assert_eq!(out.len(), MAX_PARTICLES + MAX_COPIES + 1);
        let many = |n: usize| build(&"[[layer]]\ntype = \"light\"\ncenter = [0, 0]\nradius = [1, 1]\ncolor = [1, 1, 1]\n".repeat(n));
        assert!(many(MAX_LAYERS).is_ok() && many(MAX_LAYERS + 1).err().unwrap().contains("layers"));
        let sent = |w, h| Asset::rgba(w, h, Vec::new());
        assert!(check_memory(&[sent(9000, 9000)]).is_ok());
        assert!(check_memory(&[sent(9000, 9000), sent(2000, 2000)]).is_err(), "the ones already on the card count too");
    }

    #[test]
    fn editing_continues_where_it_was() {
        let layers = |rate: u32| format!("[[layer]]\ntype = \"particles\"\nfiles = [\"a\"]\norigin = [0, 0]\nalways = true\nper_second = {rate}\nlife = 9\nspeed = 1\nangle = 0\nsize = [1, 2]");
        let count = |s: &Scene| if let Kind::Particles { live, .. } = &s.layers[0] { live.len() } else { panic!() };
        let mut old = build(&layers(10)).unwrap();
        (0..20).for_each(|_| old.update(0.1, &Snapshot::fake(false, false, 0.)));
        assert!((19..=20).contains(&count(&old)), "they come out in silence too");
        let (n, mut new) = (count(&old), build(&layers(50)).unwrap());
        new.adopt(old);
        assert_eq!((count(&new), new.time > 1.9), (n, true));
    }
}
