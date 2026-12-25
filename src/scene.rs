//! Un fondo: lee `fondo.toml` y decide qué se dibuja en cada cuadro. No sabe de ventanas ni de OpenGL.
use crate::{
    asset::{Asset, text_image},
    audio::Snapshot,
    carrera::{Def as RaceDef, Race},
    efecto::{self, Control, Effect},
};
use serde::Deserialize;
use std::{collections::HashMap, fs, path::Path, time::SystemTime};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    nombre: String,
    /// Para el catálogo de piezas del editor; el motor no los usa.
    #[serde(default, rename = "grupo")]
    _group: String,
    #[serde(default, rename = "descripcion")]
    _about: String,
    #[serde(default = "hd")]
    tamano: [f32; 2],
    /// Pixel art: al agrandar las imágenes se ven los píxeles.
    #[serde(default)]
    pixelado: bool,
    /// Aparte de lo suyo, cada capa puede tener `nombre` (para reconocerla) y `oculta`.
    #[serde(default)]
    capa: Vec<toml::Table>,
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

/// Un número para los dos lados, o uno para cada uno.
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
    Izquierda,
    Centro,
    Derecha,
}

/// Qué parte de la música mueve una capa.
#[derive(Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "lowercase")]
enum React {
    #[default]
    Nada,
    Graves,
    Medios,
    Agudos,
    Volumen,
    Golpe,
    /// Parpadeo de vela, con o sin música.
    Vela,
}

impl React {
    fn value(self, a: &Snapshot, t: f32, seed: f32) -> f32 {
        match self {
            React::Nada => 0.,
            React::Graves => a.bass,
            React::Medios => a.mid,
            React::Agudos => a.treble,
            React::Volumen => a.level,
            React::Golpe => a.hit(),
            React::Vela => {
                let s = seed * 7.3;
                0.5 + 0.22 * (t * 7.1 + s).sin() + 0.17 * (t * 12.7 + s * 2.).sin() + 0.11 * (t * 23.3 + s * 3.).sin()
            }
        }
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum When {
    Reposo,
    Encima,
    Musica,
    Energia,
    Clic,
    /// Al llegar a su `nivel`, sin que nadie toque nada.
    Entrar,
}

/// Cada cuántos golpes se elige otro baile.
const PHRASE: i64 = 16;

/// Lista cerrada: un fondo descargado no puede ejecutar comandos.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    PausarMusica,
    SiguienteCancion,
}

#[derive(Deserialize)]
#[serde(tag = "tipo", rename_all = "lowercase", deny_unknown_fields)]
enum LayerDef {
    Imagen {
        archivo: String,
        /// x, y, ancho, alto. Sin esto ocupa todo el fondo.
        area: Option<[f32; 4]>,
        #[serde(default)]
        sumar: bool,
        #[serde(default = "one")]
        base: f32,
        #[serde(default)]
        fuerza: f32,
        #[serde(default)]
        con: React,
        /// Píxeles por segundo hacia la izquierda; la imagen se repite sin fin.
        #[serde(default)]
        correr: f32,
        /// Píxeles que salta con cada golpe.
        #[serde(default)]
        salto: f32,
        /// Cuánto crece con cada golpe: 0.1 es un 10 %.
        #[serde(default)]
        latir: f32,
        /// Sube y baja: píxeles y segundos por vuelta.
        #[serde(default)]
        flotar: [f32; 2],
        /// Inclinación en grados, y grados por segundo que da vueltas.
        #[serde(default)]
        giro: f32,
        #[serde(default)]
        girar: f32,
        /// Solo se ve desde este nivel.
        #[serde(default)]
        desde_nivel: u32,
    },
    /// Un dibujo hecho con código: un archivo `.glsl` con sus propios controles.
    Efecto {
        archivo: String,
        area: Option<[f32; 4]>,
        /// Los valores de los controles que declara el archivo.
        #[serde(default)]
        ajustes: toml::Table,
        #[serde(default)]
        sumar: bool,
        #[serde(default = "one")]
        base: f32,
        #[serde(default)]
        fuerza: f32,
        #[serde(default)]
        con: React,
        /// El código recibe en `pulso` los segundos desde este evento.
        evento: Option<String>,
        #[serde(default)]
        desde_nivel: u32,
    },
    Texto {
        texto: String,
        /// El texto es un formato de fecha: `%H:%M`, `%A %d`...
        #[serde(default)]
        reloj: bool,
        x: f32,
        y: f32,
        /// Tamaño de la letra en píxeles.
        alto: f32,
        #[serde(default = "whites")]
        color: [f32; 3],
        #[serde(default = "font")]
        letra: String,
        #[serde(default = "bold")]
        grosor: u32,
        #[serde(default = "yes")]
        borde: bool,
        /// Hacia dónde crece desde `x`.
        #[serde(default)]
        alinear: Align,
        #[serde(default)]
        latir: f32,
        #[serde(default = "one")]
        base: f32,
        #[serde(default)]
        fuerza: f32,
        #[serde(default)]
        con: React,
        #[serde(default)]
        desde_nivel: u32,
    },
    Luz {
        centro: [f32; 2],
        radio: [f32; 2],
        color: [f32; 3],
        #[serde(default)]
        base: f32,
        #[serde(default)]
        fuerza: f32,
        #[serde(default)]
        con: React,
        #[serde(default)]
        desde_nivel: u32,
    },
    Personaje {
        x: f32,
        y: f32,
        ancho: f32,
        /// Zona donde se le puede hacer clic.
        zona: Option<[f32; 4]>,
        #[serde(default)]
        rebote: f32,
        /// Se adelanta y se atrasa: píxeles y segundos por vuelta.
        #[serde(default)]
        vaiven: [f32; 2],
        /// Lo que avisa a otras capas cuando le hacen clic.
        emite: Option<String>,
        /// Segundos en calma para bajar un nivel; 0 es nunca.
        #[serde(default)]
        baja_cada: f32,
        /// Cuántos grados se tambalea por cada nivel.
        #[serde(default)]
        mareo: f32,
        estado: Vec<StateDef>,
    },
    /// Algo a lo que se le hace clic: salta, pasa a la imagen siguiente y avisa.
    Objeto {
        archivos: Vec<String>,
        area: [f32; 4],
        #[serde(default)]
        giro: f32,
        #[serde(default)]
        salto: f32,
        emite: Option<String>,
    },
    Particulas {
        archivos: Vec<String>,
        origen: [f32; 2],
        #[serde(default)]
        dispersion: Both,
        #[serde(default)]
        por_segundo: f32,
        /// Salen también en silencio, siempre al mismo ritmo.
        #[serde(default)]
        siempre: bool,
        #[serde(default)]
        por_golpe: u32,
        vida: f32,
        velocidad: f32,
        /// Grados: 0 derecha, 90 arriba.
        angulo: f32,
        #[serde(default)]
        abanico: f32,
        #[serde(default)]
        gravedad: f32,
        #[serde(default)]
        vaiven: f32,
        tamano: [f32; 2],
        #[serde(default = "white")]
        colores: Vec<[f32; 3]>,
        /// Con un evento solo salen cuando otra capa lo emite, de a `por_evento`.
        evento: Option<String>,
        #[serde(default)]
        por_evento: u32,
        /// Apunta hacia donde va, como una estrella fugaz.
        #[serde(default)]
        seguir: bool,
        /// Segundos entre el evento y las partículas.
        #[serde(default)]
        retraso: f32,
        /// Segundos que siguen saliendo, a `por_segundo`, después del evento.
        #[serde(default)]
        dura: f32,
    },
    Boton {
        zona: [f32; 4],
        accion: Option<Action>,
        emite: Option<String>,
    },
    Carrera(RaceDef),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StateDef {
    cuando: When,
    archivo: String,
    /// Cuántos golpes dura una vuelta. Sin esto va a la velocidad del GIF.
    golpes: Option<f64>,
    /// Se voltea cada tantos golpes.
    voltear_cada: Option<f64>,
    /// Para `clic`: también se activa cuando otra capa emite esto.
    evento: Option<String>,
    /// Segundos que se queda en el último cuadro.
    #[serde(default)]
    sostener: f32,
    /// Solo en este nivel; sin esto sirve para los niveles que no tengan uno propio.
    nivel: Option<u32>,
    /// Vueltas que da antes de seguir.
    #[serde(default = "once")]
    repetir: u32,
    /// Lo que avisa a otras capas al empezar.
    emite: Option<String>,
    /// Nivel al que pasa al terminar; con varios, uno al azar.
    #[serde(default)]
    pasa_a: Vec<u32>,
}

fn once() -> u32 {
    1
}

/// Con qué se pinta un rectángulo; el número es su índice en `Scene::assets` o en `Scene::effects`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paint {
    Light,
    Image(usize),
    Effect(usize),
}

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

/// Los estados que cumplen `ok` en este nivel; si no hay propios, los que sirven para cualquiera.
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
    /// Lo que falta de la acción en curso, del último al primero.
    queue: Vec<usize>,
    /// Lo que le pidieron mientras hacía otra cosa.
    wait: Option<String>,
    sober: f32,
    calm: f32,
    dizzy: f32,
    /// Cuánto se tambalea ahora, en niveles: cambia de a poco.
    sway: f32,
}

impl Character {
    fn start(&mut self, chain: Vec<usize>, events: &mut Vec<String>) {
        self.queue = chain.into_iter().rev().collect();
        self.step(events);
    }

    /// Empieza lo siguiente de la fila.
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
    /// Conserva su lugar para que los índices sigan siendo los del archivo.
    Hidden,
    Image { tex: usize, area: [f32; 4], add: bool, base: f32, gain: f32, react: React, run: f32, jump: f32, pulse: f32, float: [f32; 2], tilt: f32, spin: f32, from: u32 },
    Effect { index: usize, area: [f32; 4], add: bool, base: f32, gain: f32, react: React, event: Option<String>, from: u32 },
    Text(Text),
    Light { center: [f32; 2], radius: [f32; 2], color: [f32; 3], base: f32, gain: f32, react: React, from: u32 },
    Character(Character),
    /// `since` son los segundos desde el último clic; `lift`, cuánto se levanta por el ratón (0 a 1).
    Object { tex: Vec<usize>, area: [f32; 4], tilt: f32, jump: f32, emits: Option<String>, shown: usize, since: f32, lift: f32 },
    /// `since` son los segundos desde el último aviso; `burst`, si falta soltar las de golpe.
    Particles { def: Emitter, live: Vec<Particle>, debt: f32, since: f32, burst: bool },
    Button { hit: [f32; 4], action: Option<Action>, emits: Option<String> },
    Race(Box<Race>),
}

struct Text {
    tex: usize,
    /// Lo que hay que escribir, o el formato de la hora.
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
        if self.clock { date(&self.text) } else { self.text.clone() }
    }

    fn image(&self) -> Result<Asset, String> {
        text_image(&self.shown, &self.font, self.size.clamp(4., 1000.), self.weight, if self.edge { 0.12 } else { 0. })
    }
}

#[cfg(windows)]
use crate::windows::date;

/// La hora local escrita según un formato de `strftime`, en el idioma del sistema.
#[cfg(unix)]
fn date(format: &str) -> String {
    static LOCALE: std::sync::Once = std::sync::Once::new();
    let Ok(format) = std::ffi::CString::new(format) else { return String::new() };
    let mut buf = [0u8; 512];
    let n = unsafe {
        LOCALE.call_once(|| {
            libc::setlocale(libc::LC_TIME, c"".as_ptr());
        });
        let now = libc::time(std::ptr::null_mut());
        let mut tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return String::new();
        }
        libc::strftime(buf.as_mut_ptr().cast(), buf.len(), format.as_ptr(), &tm)
    };
    String::from_utf8_lossy(&buf[..n]).into_owned()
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
    /// Primero los archivos, en el orden de `files`; después los textos.
    pub assets: Vec<Asset>,
    pub files: Vec<String>,
    pub effects: Vec<Effect>,
    /// Imágenes que hay que volver a subir a la tarjeta.
    pub changed: Vec<usize>,
    layers: Vec<Kind>,
    pointer: Option<[f32; 2]>,
    pub time: f32,
    last_beat: i64,
    rng: u32,
    events: Vec<String>,
    /// Avance de lo que corre, y su velocidad: lento en silencio, rápido con música fuerte.
    road: f32,
    pace: f32,
    /// Lo cambian los personajes con `pasa_a`, y todas las capas lo ven.
    level: u32,
}

/// De dónde salen los archivos de un fondo. El editor los guarda para no leerlos en cada cambio.
pub trait Source {
    fn asset(&mut self, name: &str) -> Result<Asset, String>;
    fn code(&mut self, name: &str) -> Result<String, String>;
}

struct Folder<'a>(&'a Path);

impl Source for Folder<'_> {
    fn asset(&mut self, name: &str) -> Result<Asset, String> {
        Asset::load(&self.0.join(name))
    }

    fn code(&mut self, name: &str) -> Result<String, String> {
        read(&self.0.join(name))
    }
}

/// Topes para un fondo hecho por cualquiera. Sin ellos, uno de pocos bytes llena la memoria del equipo.
const CAPAS: usize = 200;
const PARTICULAS: usize = 3000;
const COPIAS: usize = 1000;
/// Todas las imágenes juntas; el motor entero tiene 512 MB.
const IMAGENES: usize = 320 << 20;
const TEXTO: u64 = 1 << 20;

fn caben(assets: &[Asset]) -> Result<(), String> {
    let total: usize = assets.iter().map(|a| a.data.len()).sum();
    if total <= IMAGENES { Ok(()) } else { Err(format!("las imágenes del fondo pasan de {} MB", IMAGENES >> 20)) }
}

pub fn read(file: &Path) -> Result<String, String> {
    if fs::metadata(file).is_ok_and(|m| m.len() > TEXTO) {
        return Err(format!("{}: es demasiado grande", file.display()));
    }
    fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))
}

/// Los valores de los controles de un efecto: los que eligió la persona, o los de fábrica.
fn values(name: &str, code: &str, chosen: &toml::Table) -> Result<Vec<(String, Vec<f32>)>, String> {
    let number = |v: &toml::Value| v.as_float().or(v.as_integer().map(|i| i as f64)).map(|v| v as f32).filter(|v| v.is_finite());
    let one = |p: efecto::Param| {
        let value = match chosen.get(&p.name) {
            None => p.default,
            Some(v) => {
                let v: Option<Vec<f32>> = v.as_array().map_or_else(|| number(v).map(|v| vec![v]), |a| a.iter().map(number).collect());
                v.filter(|v| v.len() == p.default.len()).ok_or(format!("{name}: el ajuste «{}» no es {}", p.name, if p.control == Control::Color { "un color" } else { "un número" }))?
            }
        };
        Ok((p.name, value))
    };
    efecto::params(code).map_err(|e| format!("{name}: {e}"))?.into_iter().map(one).collect()
}

fn inside(r: &[f32; 4], p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
}

pub(crate) fn stamp(p: &Path) -> Option<SystemTime> {
    fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl Scene {
    /// Cuándo se tocó por última vez el fondo o el código de alguno de sus efectos.
    pub(crate) fn edited(&self, dir: &Path) -> Option<SystemTime> {
        self.effects.iter().map(|e| dir.join(&e.name)).chain([dir.join("fondo.toml")]).filter_map(|p| stamp(&p)).max()
    }

    pub fn load(dir: &Path) -> Result<Self, String> {
        let file = dir.join("fondo.toml");
        let table = toml::from_str(&read(&file)?).map_err(|e| format!("{}:\n{e}", file.display()))?;
        Self::build(table, dir, &mut Folder(dir)).map_err(|e| format!("{}: {e}", file.display()))
    }

    pub fn build(table: toml::Table, dir: &Path, source: &mut dyn Source) -> Result<Self, String> {
        let m = Manifest::deserialize(table).map_err(|e| e.to_string())?;
        if !m.tamano.iter().all(|v| (16. ..=16384.).contains(v)) {
            return Err("tamano: el lienzo debe medir entre 16 y 16384 píxeles por lado".into());
        }
        if m.capa.len() > CAPAS {
            return Err(format!("un fondo puede tener hasta {CAPAS} capas"));
        }
        let (mut assets, mut files, mut effects) = (Vec::new(), Vec::new(), Vec::new());
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut layer = |n: usize, mut t: toml::Table| -> Result<Kind, String> {
            t.remove("nombre");
            if t.remove("oculta").and_then(|v| v.as_bool()) == Some(true) {
                return Ok(Kind::Hidden);
            }
            let kind = t.get("tipo").and_then(|v| v.as_str()).unwrap_or("sin tipo").to_string();
            Self::layer(t, m.tamano, dir, source, &mut assets, &mut files, &mut effects, &mut seen).map_err(|e| format!("capa {} ({kind}): {e}", n + 1))
        };
        let mut layers = Vec::new();
        for (n, t) in m.capa.into_iter().enumerate() {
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
            caben(&assets)?;
        }
        // Que no salgan siempre las mismas en el mismo orden; nunca cero, o el azar se queda en cero.
        let rng = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() | 1);
        Ok(Scene { name: m.nombre, size: m.tamano, sharp: m.pixelado, assets, files, effects, changed: Vec::new(), layers, pointer: None, time: 0., last_beat: 0, rng, events: Vec::new(), road: 0., pace: 0.3, level: 0 })
    }

    #[allow(clippy::too_many_arguments)]
    fn layer(t: toml::Table, size: [f32; 2], dir: &Path, source: &mut dyn Source, assets: &mut Vec<Asset>, files: &mut Vec<String>, effects: &mut Vec<Effect>, seen: &mut HashMap<String, usize>) -> Result<Kind, String> {
        let def = LayerDef::deserialize(t).map_err(|e| e.to_string())?;
        let full = [0., 0., size[0], size[1]];
        let flat = |area: &[f32; 4]| area[2] <= 0. || area[3] <= 0.;
        if let LayerDef::Imagen { area: Some(a), .. } | LayerDef::Efecto { area: Some(a), .. } | LayerDef::Objeto { area: a, .. } = &def
            && flat(a)
        {
            return Err("el ancho y el alto de `area` deben ser mayores que cero".into());
        }
        if let LayerDef::Efecto { archivo, ajustes, .. } = &def {
            let code = source.code(archivo)?;
            effects.push(Effect { values: values(archivo, &code, ajustes)?, name: archivo.clone(), source: code, since: 3600. });
        }
        let mut tex = |name: String| -> Result<usize, String> {
            if let Some(&i) = seen.get(&name) {
                return Ok(i);
            }
            assets.push(source.asset(&name)?);
            caben(assets)?;
            files.push(name.clone());
            seen.insert(name, assets.len() - 1);
            Ok(assets.len() - 1)
        };
            Ok(match def {
                LayerDef::Imagen { archivo, area, sumar, base, fuerza, con, correr, salto, latir, flotar, giro, girar, desde_nivel } => {
                    Kind::Image { tex: tex(archivo)?, area: area.unwrap_or(full), add: sumar, base, gain: fuerza, react: con, run: correr, jump: salto, pulse: latir, float: flotar, tilt: giro, spin: girar, from: desde_nivel }
                }
                LayerDef::Efecto { area, sumar, base, fuerza, con, evento, desde_nivel, .. } => {
                    Kind::Effect { index: effects.len() - 1, area: area.unwrap_or(full), add: sumar, base, gain: fuerza, react: con, event: evento, from: desde_nivel }
                }
                LayerDef::Texto { texto, reloj, x, y, alto, color, letra, grosor, borde, alinear, latir, base, fuerza, con, desde_nivel } => {
                    Kind::Text(Text { tex: 0, text: texto, clock: reloj, shown: String::new(), pos: [x, y], size: alto, color, font: letra, weight: grosor, edge: borde, align: alinear, pulse: latir, base, gain: fuerza, react: con, from: desde_nivel })
                }
                LayerDef::Luz { centro, radio, color, base, fuerza, con, desde_nivel } => {
                    Kind::Light { center: centro, radius: radio, color, base, gain: fuerza, react: con, from: desde_nivel }
                }
                LayerDef::Personaje { x, y, ancho, zona, rebote, vaiven, emite, baja_cada, mareo, estado } => {
                    let mut states = Vec::new();
                    for s in estado {
                        states.push(State { when: s.cuando, tex: tex(s.archivo)?, beats: s.golpes, flip_every: s.voltear_cada, event: s.evento, hold: s.sostener, level: s.nivel, turns: s.repetir.max(1), emits: s.emite, next: s.pasa_a });
                    }
                    let current = states.iter().position(|s| s.when == When::Reposo && s.level.is_none_or(|l| l == 0)).ok_or("cada personaje necesita un estado \"reposo\"")?;
                    Kind::Character(Character {
                        pos: [x, y],
                        width: ancho,
                        hit: zona,
                        bounce: rebote,
                        drift: vaiven,
                        emits: emite,
                        states,
                        current,
                        time: 0.,
                        clicks: 0,
                        queue: Vec::new(),
                        wait: None,
                        sober: baja_cada,
                        calm: 0.,
                        dizzy: mareo,
                        sway: 0.,
                    })
                }
                LayerDef::Objeto { archivos, area, giro, salto, emite } => {
                    if archivos.is_empty() {
                        return Err("cada objeto necesita al menos un archivo".into());
                    }
                    let tex = archivos.into_iter().map(&mut tex).collect::<Result<_, _>>()?;
                    Kind::Object { tex, area, tilt: giro, jump: salto, emits: emite, shown: 0, since: 60., lift: 0. }
                }
                LayerDef::Particulas { archivos, origen, dispersion, por_segundo, siempre, por_golpe, vida, velocidad, angulo, abanico, gravedad, vaiven, tamano, colores, evento, por_evento, seguir, retraso, dura } => {
                    if archivos.is_empty() || colores.is_empty() {
                        return Err("las partículas necesitan al menos un archivo y un color".into());
                    }
                    let def = Emitter {
                        tex: archivos.into_iter().map(&mut tex).collect::<Result<_, _>>()?,
                        origin: origen,
                        scatter: match dispersion {
                            Both::Same(v) => [v; 2],
                            Both::Each(v) => v,
                        },
                        rate: por_segundo.clamp(0., 2000.),
                        always: siempre,
                        per_beat: por_golpe,
                        life: vida.max(0.1),
                        speed: velocidad,
                        angle: angulo,
                        arc: abanico,
                        gravity: gravedad,
                        sway: vaiven,
                        size: tamano,
                        colors: colores,
                        event: evento,
                        per_event: por_evento,
                        aim: seguir,
                        delay: retraso,
                        lasts: dura,
                    };
                    Kind::Particles { def, live: Vec::new(), debt: 0., since: 3600., burst: false }
                }
                LayerDef::Boton { zona, accion, emite } => Kind::Button { hit: zona, action: accion, emits: emite },
                LayerDef::Carrera(def) => Kind::Race(Box::new(Race::load(def, dir, &mut tex)?)),
            })
    }

    /// Sigue donde iba la versión anterior del mismo fondo: al editarlo no vuelve todo a empezar.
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

    /// Zonas que responden al ratón, en coordenadas del fondo.
    pub fn hits(&self) -> impl Iterator<Item = [f32; 4]> + '_ {
        self.layers.iter().filter_map(|l| match l {
            Kind::Character(c) => c.hit,
            Kind::Button { hit, .. } => Some(*hit),
            Kind::Object { area, .. } => Some(*area),
            Kind::Race(r) => Some(r.hit()),
            _ => None,
        })
    }

    /// Dónde está una capa del archivo, para poder tomarla con el ratón en el editor.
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
        // De adelante hacia atrás, como se ven.
        for l in self.layers.iter_mut().rev() {
            match l {
                Kind::Button { hit, action, emits } if inside(hit, p) => {
                    self.events.extend(emits.clone());
                    return *action;
                }
                Kind::Character(c) if c.hit.is_some_and(|h| inside(&h, p)) => {
                    self.events.extend(c.emits.clone());
                    let options = pick(&c.states, self.level, |s| s.when == When::Clic && s.event.is_none());
                    // Las consecuencias de un nivel no se interrumpen.
                    if !options.is_empty() && c.states[c.current].when != When::Entrar {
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
        // Se reinicia mucho antes de que un f32 pierda los decimales.
        self.time = (self.time + dt) % 36_000.;
        let beat = audio.beats() as i64;
        let new_beat = audio.music && beat > self.last_beat;
        let new_phrase = audio.music && beat / PHRASE != self.last_beat / PHRASE;
        let pace = if audio.energetic { 1.6 } else if audio.music { 1. } else { 0.3 };
        self.pace += (pace - self.pace) * (dt * 1.5).min(1.);
        // En una carrera, el paisaje va con las corredoras.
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
                    let since = &mut self.effects[*index].since;
                    *since = if events.contains(event) { 0. } else { (*since + dt).min(3600.) };
                }
                Kind::Text(t) if t.clock => {
                    let now = t.now();
                    if now != t.shown {
                        t.shown = now;
                        // Si no se puede escribir, se queda la hora de antes.
                        if let Ok(image) = t.image() {
                            self.assets[t.tex] = image;
                            // Pudo cambiar otra vez antes de dibujarse.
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
                    let answers = |c: &Character, level: u32, e: &str| pick(&c.states, level, |s| s.when == When::Clic && s.event.as_deref() == Some(e));
                    if let Some(e) = events.iter().find(|e| !answers(c, self.level, e).is_empty()) {
                        c.wait = Some(e.clone());
                    }
                    let s = &c.states[c.current];
                    let length = self.assets[s.tex].length();
                    let ended = c.time >= length * s.turns as f32 + s.hold;
                    let acting = matches!(s.when, When::Clic | When::Entrar);
                    let steady = if acting { 0. } else { self.level as f32 };
                    c.sway += (steady - c.sway) * (dt * 2.).min(1.);
                    if acting && ended {
                        if c.step(&mut emitted) {
                            continue;
                        }
                        let next = &c.states[c.current].next;
                        if !next.is_empty() {
                            self.level = next[(rand() * next.len() as f32) as usize % next.len()];
                            let chain = pick(&c.states, self.level, |s| s.when == When::Entrar);
                            if !chain.is_empty() {
                                c.wait = None;
                                c.start(chain, &mut emitted);
                                continue;
                            }
                        }
                    }
                    // Lo que es de un nivel se termina antes de atender otra cosa.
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
                        _ if audio.energetic && has(When::Energia) => When::Energia,
                        _ if audio.music && has(When::Musica) => When::Musica,
                        _ if hover && has(When::Encima) => When::Encima,
                        _ => When::Reposo,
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
                    let born = (*debt as usize).min(PARTICULAS.saturating_sub(live.len()));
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
            Align::Izquierda => 0.,
            Align::Centro => w / 2.,
            Align::Derecha => w,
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
                    // Una animación guarda solo la parte con dibujo.
                    let [cw, ch] = asset.canvas.map(|v| v as f32);
                    let [cx, cy, pw, ph] = asset.crop.map(|v| v as f32);
                    let mid = [(cx + pw / 2.) / cw - 0.5, (cy + ph / 2.) / ch - 0.5];
                    let rot = (tilt + spin * self.time).to_radians();
                    let (sin, cos) = rot.sin_cos();
                    let off = [mid[0] * w * grow, mid[1] * h * grow];
                    // Copias seguidas hasta cubrir el lienzo, corridas lo que ya avanzó.
                    let shift = if *run == 0. { 0. } else { (self.road * run).rem_euclid(*w) };
                    let copies = if *run == 0. { 1 } else { ((self.size[0] - x) / w).ceil().max(0.).min(COPIAS as f32) as usize + 1 };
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
                    // Un salto que se apaga solo, y un poco más grande con el ratón encima.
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
                    // Se estira desde los pies.
                    let stretch = 1. + bounce * React::Golpe.value(audio, self.time, 0.);
                    let bottom = pos[1] + height - (height - cy - ch) * stretch;
                    // Se tambalea girando sobre los pies.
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
        let dir = std::env::temp_dir().join(format!("vitral-prueba-{}-{:?}", std::process::id(), std::thread::current().id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.svg"), r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"/>"#).unwrap();
        fs::write(
            dir.join("fondo.toml"),
            r#"
            nombre = "Prueba"
            [[capa]]
            tipo = "personaje"
            x = 0
            y = 0
            ancho = 100
            zona = [0, 0, 100, 100]
            estado = [
              { cuando = "reposo", archivo = "a.svg" },
              { cuando = "encima", archivo = "a.svg" },
              { cuando = "musica", archivo = "a.svg", golpes = 2 },
              { cuando = "energia", archivo = "a.svg", golpes = 1 },
              { cuando = "clic", archivo = "a.svg" },
              { cuando = "clic", archivo = "a.svg", evento = "carta" },
            ]
            [[capa]]
            tipo = "particulas"
            archivos = ["a.svg"]
            origen = [0, 0]
            por_golpe = 2
            vida = 1
            velocidad = 10
            angulo = 90
            tamano = [5, 10]
            [[capa]]
            tipo = "boton"
            zona = [200, 0, 50, 50]
            accion = "pausar-musica"
            [[capa]]
            tipo = "objeto"
            archivos = ["a.svg", "a.svg"]
            area = [300, 0, 50, 50]
            salto = 20
            emite = "carta"
            [[capa]]
            tipo = "particulas"
            archivos = ["a.svg"]
            origen = [0, 0]
            vida = 1
            velocidad = 10
            angulo = 90
            tamano = [5, 10]
            evento = "carta"
            por_evento = 7
            [[capa]]
            tipo = "imagen"
            archivo = "a.svg"
            area = [0, 0, 500, 100]
            correr = 400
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
    fn el_personaje_responde_a_musica_raton_y_clics() {
        let mut s = scene();
        let (quiet, soft, loud) = (Snapshot::fake(false, false, 0.), Snapshot::fake(true, false, 5.), Snapshot::fake(true, true, 9.));
        s.update(0.03, &quiet);
        assert_eq!(state(&s), When::Reposo);
        s.pointer(Some([50., 50.]));
        s.update(0.03, &quiet);
        assert_eq!(state(&s), When::Encima);
        s.update(0.03, &soft);
        assert_eq!(state(&s), When::Musica);
        s.update(0.03, &loud);
        assert_eq!(state(&s), When::Energia);
        assert_eq!(s.click([50., 50.]), None);
        s.update(0.5, &loud);
        assert_eq!(state(&s), When::Clic);
        s.update(0.6, &loud);
        assert_eq!(state(&s), When::Energia);
        assert_eq!(s.click([210., 10.]), Some(Action::PausarMusica));
        assert_eq!(s.click([500., 10.]), None);
    }

    #[test]
    fn un_objeto_avisa_a_las_demas_capas() {
        let mut s = scene();
        let count = |s: &Scene| if let Kind::Particles { live, .. } = &s.layers[4] { live.len() } else { 0 };
        let music = Snapshot::fake(true, false, 3.);
        s.update(0.03, &music);
        assert_eq!(count(&s), 0);
        let mut out = Vec::new();
        s.draw(&music, &mut out);
        assert!(out.iter().all(|q| q.center.iter().chain(&q.half).chain([&q.rot]).all(|v| v.is_finite())), "se ve antes del primer clic");
        assert_eq!(s.click([310., 10.]), None);
        s.update(0.03, &music);
        let Kind::Character(Character { states, current, .. }) = &s.layers[0] else { panic!() };
        assert_eq!(states[*current].event.as_deref(), Some("carta"));
        assert_eq!(count(&s), 7);
        let Kind::Object { shown, .. } = &s.layers[3] else { panic!() };
        assert_eq!(*shown, 1);
        s.update(0.03, &music);
        assert_eq!(count(&s), 7);
    }

    #[test]
    fn se_emborracha_se_desmaya_y_se_le_pasa() {
        let dir = std::env::temp_dir().join(format!("vitral-niveles-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.svg"), r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>"#).unwrap();
        let toml = r#"
            nombre = "x"
            [[capa]]
            tipo = "personaje"
            x = 0
            y = 0
            ancho = 100
            zona = [0, 0, 100, 100]
            emite = "trago"
            baja_cada = 5
            estado = [
              { cuando = "reposo", archivo = "a.svg" },
              { cuando = "musica", archivo = "a.svg", golpes = 1 },
              { cuando = "clic", evento = "trago", nivel = 0, archivo = "a.svg" },
              { cuando = "clic", evento = "trago", nivel = 0, archivo = "a.svg", pasa_a = [1] },
              { cuando = "clic", evento = "trago", nivel = 1, archivo = "a.svg", pasa_a = [2] },
              { cuando = "entrar", nivel = 2, archivo = "a.svg", sostener = 2, emite = "desmayo" },
              { cuando = "entrar", nivel = 2, archivo = "a.svg", pasa_a = [0] },
            ]
            [[capa]]
            tipo = "particulas"
            archivos = ["a.svg"]
            origen = [0, 0]
            vida = 60
            velocidad = 1
            angulo = 90
            tamano = [5, 10]
            evento = "desmayo"
            retraso = 1
            dura = 1
            por_segundo = 20
        "#;
        fs::write(dir.join("fondo.toml"), toml).unwrap();
        let mut s = Scene::load(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        let run = |s: &mut Scene, secs: f32, music: bool| (0..(secs / 0.05) as usize).for_each(|_| s.update(0.05, &Snapshot::fake(music, false, 1.)));
        let now = |s: &Scene| if let Kind::Character(c) = &s.layers[0] { (s.level, c.current) } else { panic!() };
        let drops = |s: &Scene| if let Kind::Particles { live, .. } = &s.layers[1] { live.len() } else { panic!() };

        s.click([10., 10.]);
        run(&mut s, 0.5, false);
        assert_eq!(now(&s), (0, 2));
        // Un clic a mitad del trago espera su turno, y la música no lo corta.
        s.click([10., 10.]);
        run(&mut s, 1., true);
        assert_eq!(now(&s), (0, 3));
        run(&mut s, 1., true);
        assert_eq!(now(&s), (1, 4));
        run(&mut s, 1.2, false);
        assert_eq!(now(&s), (2, 5));
        assert_eq!(drops(&s), 0, "el retraso");
        // Desmayada no responde.
        s.click([10., 10.]);
        run(&mut s, 1.6, false);
        assert_eq!(now(&s), (2, 5));
        assert!((18..=21).contains(&drops(&s)), "{}", drops(&s));
        run(&mut s, 2.5, false);
        assert_eq!(now(&s), (0, 0));
        // Con un solo trago, se le pasa sola.
        s.click([10., 10.]);
        run(&mut s, 3., false);
        assert_eq!(now(&s), (1, 0));
        run(&mut s, 5., false);
        assert_eq!(now(&s), (0, 0));
    }

    #[test]
    fn lo_que_corre_siempre_cubre_el_lienzo() {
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
    fn las_particulas_salen_con_el_golpe_y_mueren() {
        let mut s = scene();
        let count = |s: &Scene| if let Kind::Particles { live, .. } = &s.layers[1] { live.len() } else { 0 };
        s.update(0.03, &Snapshot::fake(true, false, 3.));
        assert_eq!(count(&s), 2);
        s.update(1.1, &Snapshot::fake(false, false, 3.));
        assert_eq!(count(&s), 0);
    }

    /// Una fuente sin disco: cualquier imagen mide 40x20 y el código es siempre el mismo.
    struct Fake;

    impl Source for Fake {
        fn asset(&mut self, name: &str) -> Result<Asset, String> {
            if name == "falta" { Err("no está".into()) } else { Ok(Asset::rgba(40, 20, vec![255; 40 * 20 * 4])) }
        }
        fn code(&mut self, _: &str) -> Result<String, String> {
            Ok("uniform float v; // 0..3 = 1 V\nuniform vec3 c; // color = 1 0 0 C\nvec4 efecto(vec2 uv) { return vec4(c, v); }".into())
        }
    }

    fn build(layers: &str) -> Result<Scene, String> {
        Scene::build(toml::from_str(&format!("nombre = \"x\"\n{layers}")).unwrap(), Path::new("/"), &mut Fake)
    }

    #[test]
    fn efectos_textos_y_capas_ocultas() {
        let mut s = build(
            r#"
            [[capa]]
            tipo = "imagen"
            archivo = "a"
            nombre = "Mi foto"
            oculta = true
            [[capa]]
            tipo = "efecto"
            archivo = "x.glsl"
            ajustes = { v = 2 }
            evento = "toque"
            [[capa]]
            tipo = "texto"
            texto = "%Y"
            reloj = true
            x = 500
            y = 100
            alto = 40
            alinear = "derecha"
            [[capa]]
            tipo = "boton"
            zona = [0, 0, 10, 10]
            emite = "toque"
            "#,
        )
        .unwrap();
        assert_eq!(s.effects[0].values, [("v".to_string(), vec![2.]), ("c".to_string(), vec![1., 0., 0.])]);
        assert_eq!(s.bounds(0), None);
        assert_eq!(s.bounds(1), Some([0., 0., 1920., 1080.]));
        let [x, _, w, _] = s.bounds(2).unwrap();
        assert!(w > 40. && (x + w - 500.).abs() < 0.01, "crece hacia la izquierda");
        let Kind::Text(t) = &mut s.layers[2] else { panic!() };
        assert!(t.shown.len() == 4 && t.shown.starts_with("20"), "{}", t.shown);
        // Cuando cambia la hora se pide subir la imagen nueva, una sola vez.
        t.shown = "1999".into();
        let quiet = Snapshot::fake(false, false, 0.);
        s.click([5., 5.]);
        s.update(0.03, &quiet);
        assert_eq!((std::mem::take(&mut s.changed), s.effects[0].since), (vec![0], 0.));
        s.update(0.03, &quiet);
        assert!(s.changed.is_empty() && s.effects[0].since > 0.);
        // Si cambia dos veces sin dibujarse, se sube una sola.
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
    fn los_errores_dicen_en_que_capa() {
        for (layers, want) in [
            ("[[capa]]\ntipo = \"imagen\"\narchivo = \"a\"\n[[capa]]\ntipo = \"imagen\"\narchivo = \"falta\"", "capa 2 (imagen): no está"),
            ("[[capa]]\ntipo = \"imagen\"\narchivo = \"a\"\narea = [0, 0, 0, 5]", "mayores que cero"),
            ("[[capa]]\ntipo = \"imagen\"\narchivo = \"a\"\ncolor = 1", "color"),
            ("[[capa]]\ntipo = \"efecto\"\narchivo = \"a\"\najustes = { c = 1 }", "«c» no es un color"),
            ("tamano = [0, 5]", "tamano"),
        ] {
            let e = build(layers).err().unwrap();
            assert!(e.contains(want), "{e}");
        }
    }

    #[test]
    fn un_fondo_ajeno_no_puede_pedir_de_mas() {
        let mut s = build(
            r#"
            [[capa]]
            tipo = "boton"
            zona = [0, 0, 9, 9]
            emite = "x"
            [[capa]]
            tipo = "particulas"
            archivos = ["a"]
            origen = [0, 0]
            vida = 1e30
            velocidad = 1
            angulo = 0
            tamano = [1, 2]
            evento = "x"
            por_evento = 4000000000
            [[capa]]
            tipo = "imagen"
            archivo = "a"
            area = [-1e30, 0, 0.00001, 9]
            correr = 1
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
        assert_eq!(out.len(), PARTICULAS + COPIAS + 1);
        let many = |n: usize| build(&"[[capa]]\ntipo = \"luz\"\ncentro = [0, 0]\nradio = [1, 1]\ncolor = [1, 1, 1]\n".repeat(n));
        assert!(many(CAPAS).is_ok() && many(CAPAS + 1).err().unwrap().contains("capas"));
        let heavy = Asset { layers: 9, ..Asset::rgba(1, 1, vec![0; IMAGENES + 1]) };
        assert!(caben(&[heavy]).is_err());
    }

    #[test]
    fn al_editar_sigue_donde_iba() {
        let layers = |rate: u32| format!("[[capa]]\ntipo = \"particulas\"\narchivos = [\"a\"]\norigen = [0, 0]\nsiempre = true\npor_segundo = {rate}\nvida = 9\nvelocidad = 1\nangulo = 0\ntamano = [1, 2]");
        let count = |s: &Scene| if let Kind::Particles { live, .. } = &s.layers[0] { live.len() } else { panic!() };
        let mut old = build(&layers(10)).unwrap();
        (0..20).for_each(|_| old.update(0.1, &Snapshot::fake(false, false, 0.)));
        assert!((19..=20).contains(&count(&old)), "salen también en silencio");
        let (n, mut new) = (count(&old), build(&layers(50)).unwrap());
        new.adopt(old);
        assert_eq!((count(&new), new.time > 1.9), (n, true));
    }
}
