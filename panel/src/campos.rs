//! Qué se puede cambiar de cada tipo de capa, y los controles para hacerlo.
//! Para que el editor muestre un campo nuevo del motor basta con agregarlo a su lista.
use crate::{
    documento::{numero, real},
    tema::Tema,
};
use eframe::egui::{self, RichText, Ui, vec2};
use egui_phosphor::regular as icono;
use vitral::efecto::{self, Control};
use toml::{Table, Value};

pub enum Clase {
    /// Mínimo y máximo de la barra; escribiendo el número se puede pasar de ellos.
    Numero(f64, f64, &'static str),
    Entero(i64, i64),
    /// De 0 a 1, mostrado de 0 a 100 %.
    Parte(f64, f64),
    /// Dos números con su nombre.
    Par([&'static str; 2]),
    Color,
    Colores,
    Si,
    Linea,
    Opcion(&'static [(&'static str, &'static str)]),
    Archivo,
    Archivos,
    Senal,
    /// Varios enteros separados por comas.
    Enteros,
}
use Clase::*;

pub struct Campo {
    clave: &'static str,
    titulo: &'static str,
    ayuda: &'static str,
    clase: Clase,
    /// Lo que usa el motor cuando el campo no está.
    base: f64,
    grupo: &'static str,
}

const fn c(grupo: &'static str, clave: &'static str, titulo: &'static str, clase: Clase, base: f64, ayuda: &'static str) -> Campo {
    Campo { clave, titulo, ayuda, clase, base, grupo }
}

const CON: Clase = Opcion(&[("nada", "Nada"), ("graves", "Los graves"), ("medios", "Los medios"), ("agudos", "Los agudos"), ("volumen", "El volumen"), ("golpe", "Cada golpe"), ("vela", "Parpadeo de vela")]);
const CUANDO: Clase = Opcion(&[("reposo", "En calma"), ("encima", "Con el ratón encima"), ("musica", "Con música"), ("energia", "Con música fuerte"), ("clic", "Al hacer clic"), ("entrar", "Al llegar a su nivel")]);

pub const GRUPOS: [&str; 6] = ["", "Letra", "Música", "Movimiento", "Clics y señales", "Avanzado"];

macro_rules! opacidad {
    ($base:expr) => {
        c("", "base", "Opacidad", Parte(0., 1.), $base, "")
    };
}
const REACCIONA: Campo = c("Música", "con", "Reacciona a", CON, 0., "Cambia la opacidad con esa parte de la música.");
const FUERZA: Campo = c("Música", "fuerza", "Cuánto cambia", Parte(-1., 1.), 0., "Se suma a la opacidad. En negativo, se apaga con la música.");
const NIVEL: Campo = c("Avanzado", "desde_nivel", "Desde el nivel", Entero(0, 9), 0., "Aparece cuando un personaje llega a ese nivel.");
const SUMAR: Campo = c("Avanzado", "sumar", "Sumar como luz", Si, 0., "Aclara lo que tiene detrás en vez de taparlo.");
const EMITE: Campo = c("Clics y señales", "emite", "Al hacer clic, avisa", Senal, 0., "Otra capa que responda a la misma señal reaccionará.");

const IMAGEN: &[Campo] = &[
    c("", "archivo", "Imagen", Archivo, 0., ""),
    opacidad!(1.),
    REACCIONA,
    FUERZA,
    c("Música", "latir", "Crecer con cada golpe", Parte(0., 0.5), 0., ""),
    c("Música", "salto", "Saltar con cada golpe", Numero(0., 100., " px"), 0., ""),
    c("Movimiento", "flotar", "Flotar", Par(["píxeles", "segundos"]), 0., "Sube y baja esa distancia, en esos segundos."),
    c("Movimiento", "giro", "Inclinación", Numero(-180., 180., "°"), 0., ""),
    c("Movimiento", "girar", "Dar vueltas", Numero(-180., 180., "°/s"), 0., ""),
    c("Movimiento", "correr", "Correr hacia la izquierda", Numero(0., 800., " px/s"), 0., "Se repite sin fin y acelera con la música. Úsalo con imágenes anchas."),
    SUMAR,
    NIVEL,
];
const EFECTO: &[Campo] = &[
    opacidad!(1.),
    REACCIONA,
    FUERZA,
    c("Clics y señales", "evento", "Responde a la señal", Senal, 0., "Solo sirve en los efectos que usan «pulso», como la onda."),
    SUMAR,
    NIVEL,
];
const TEXTO: &[Campo] = &[
    c("", "texto", "Texto", Linea, 0., ""),
    c("", "reloj", "Es la fecha o la hora", Si, 0., "%H:%M es la hora, %I:%M %p con a. m. o p. m., %A el día, %-d el número y %B el mes."),
    c("", "color", "Color", Color, 1., ""),
    c("", "alto", "Tamaño", Numero(12., 400., " px"), 60., ""),
    c("", "alinear", "Alineado", Opcion(&[("izquierda", "A la izquierda"), ("centro", "Al centro"), ("derecha", "A la derecha")]), 0., ""),
    opacidad!(1.),
    c("Letra", "letra", "Letra", Linea, 0., "El nombre de una letra instalada en tu equipo."),
    c("Letra", "grosor", "Grosor", Entero(100, 900), 700., ""),
    c("Letra", "borde", "Borde oscuro", Si, 1., "Para que se lea sobre cualquier fondo."),
    REACCIONA,
    FUERZA,
    c("Música", "latir", "Crecer con cada golpe", Parte(0., 0.5), 0., ""),
    NIVEL,
];
const LUZ: &[Campo] = &[c("", "color", "Color", Color, 1., ""), opacidad!(0.), REACCIONA, FUERZA, NIVEL];
const PERSONAJE: &[Campo] = &[
    c("Música", "rebote", "Rebotar con cada golpe", Parte(0., 0.2), 0., ""),
    c("Movimiento", "vaiven", "Ir y venir", Par(["píxeles", "segundos"]), 0., "Se adelanta y se atrasa esa distancia, en esos segundos."),
    EMITE,
    c("Avanzado", "baja_cada", "Segundos para bajar un nivel", Numero(0., 120., " s"), 0., "Con 0 se queda en su nivel."),
    c("Avanzado", "mareo", "Tambaleo por nivel", Numero(0., 5., "°"), 0., ""),
];
/// Cada animación de un personaje.
pub const ESTADO: &[Campo] = &[
    c("", "cuando", "Se ve", CUANDO, 0., ""),
    c("", "archivo", "Animación", Archivo, 0., ""),
    c("", "golpes", "Golpes por vuelta", Numero(0., 8., ""), 0., "La vuelta dura esos golpes de la música. Con 0 va a su velocidad."),
    c("Avanzado", "voltear_cada", "Voltearse cada tantos golpes", Numero(0., 32., ""), 0., ""),
    c("Avanzado", "repetir", "Vueltas", Entero(1, 20), 1., ""),
    c("Avanzado", "sostener", "Quedarse al final", Numero(0., 10., " s"), 0., ""),
    c("Avanzado", "evento", "Responde a la señal", Senal, 0., "Solo si se ve «Al hacer clic»."),
    c("Avanzado", "emite", "Al empezar, avisa", Senal, 0., ""),
    c("Avanzado", "nivel", "Solo en el nivel", Enteros, -1., "Vacío sirve para cualquiera."),
    c("Avanzado", "pasa_a", "Al terminar pasa al nivel", Enteros, -1., "Con varios, separados por comas, elige uno al azar."),
];
const OBJETO: &[Campo] = &[
    c("", "archivos", "Imágenes", Archivos, 0., "Cada clic pasa a la siguiente."),
    c("Movimiento", "salto", "Saltar al hacerle clic", Numero(0., 200., " px"), 0., ""),
    c("Movimiento", "giro", "Inclinación", Numero(-180., 180., "°"), 0., ""),
    EMITE,
];
const PARTICULAS: &[Campo] = &[
    c("", "archivos", "Imágenes", Archivos, 0., "Cada una sale con una de estas, al azar."),
    c("", "colores", "Colores", Colores, 1., "Tiñen la imagen; el blanco la deja igual."),
    c("", "por_segundo", "Cantidad por segundo", Numero(0., 100., ""), 0., ""),
    c("", "siempre", "También en silencio", Si, 0., "Sin esto solo salen cuando hay música."),
    c("", "tamano", "Tamaño", Par(["mínimo", "máximo"]), 0., ""),
    c("", "vida", "Duran", Numero(0.2, 20., " s"), 1., ""),
    c("Música", "por_golpe", "Con cada golpe", Entero(0, 50), 0., "Cuántas salen de una vez."),
    c("Movimiento", "velocidad", "Velocidad", Numero(0., 1000., " px/s"), 0., ""),
    c("Movimiento", "angulo", "Dirección", Numero(0., 360., "°"), 0., "0 es a la derecha, 90 arriba, 270 abajo."),
    c("Movimiento", "abanico", "Apertura", Numero(0., 360., "°"), 0., "Con 360 salen hacia todos lados."),
    c("Movimiento", "gravedad", "Peso", Numero(-500., 1500., ""), 0., "Cuánto caen; en negativo, suben."),
    c("Movimiento", "vaiven", "Mecerse", Numero(0., 200., " px"), 0., ""),
    c("Movimiento", "seguir", "Apuntar hacia donde van", Si, 0., ""),
    c("Clics y señales", "evento", "Salen con la señal", Senal, 0., "Con una señal solo salen cuando otra capa la manda."),
    c("Clics y señales", "por_evento", "Cuántas por señal", Entero(0, 200), 0., ""),
    c("Clics y señales", "retraso", "Esperar", Numero(0., 5., " s"), 0., ""),
    c("Clics y señales", "dura", "Seguir saliendo", Numero(0., 10., " s"), 0., ""),
];
const BOTON: &[Campo] = &[
    c("", "accion", "Al hacer clic", Opcion(&[("", "Solo avisar"), ("pausar-musica", "Pausar la música"), ("siguiente-cancion", "Siguiente canción")]), 0., ""),
    c("", "emite", "Avisa con la señal", Senal, 0., "Otra capa que responda a la misma señal reaccionará."),
];
const CARRERA: &[Campo] = &[
    c("", "corredores", "Cuántas corren", Entero(2, 12), 8., ""),
    c("", "largo", "Largo de la carrera", Numero(5000., 80000., " px"), 28000., ""),
    c("", "escala", "Tamaño", Numero(1., 8., "×"), 4., ""),
    c("Clics y señales", "emite", "Al ganar, avisa", Senal, 0., ""),
];

/// Icono, nombre para la persona y campos de cada tipo.
pub fn de(tipo: &str) -> (&'static str, &'static str, &'static [Campo]) {
    match tipo {
        "imagen" => (icono::IMAGE, "Imagen", IMAGEN),
        "efecto" => (icono::MAGIC_WAND, "Efecto", EFECTO),
        "texto" => (icono::TEXT_T, "Texto", TEXTO),
        "luz" => (icono::SUN, "Luz", LUZ),
        "personaje" => (icono::PERSON_SIMPLE_RUN, "Personaje", PERSONAJE),
        "objeto" => (icono::HAND_TAP, "Objeto", OBJETO),
        "particulas" => (icono::SPARKLE, "Partículas", PARTICULAS),
        "boton" => (icono::CURSOR_CLICK, "Zona de clic", BOTON),
        "carrera" => (icono::FLAG_CHECKERED, "Carrera", CARRERA),
        _ => (icono::QUESTION, "Capa", &[]),
    }
}

/// Lo que un control no puede hacer solo.
#[derive(Clone, PartialEq, Debug)]
pub enum Pide {
    /// Elegir un archivo para esta clave; con índice, para ese lugar de la lista.
    Archivo(&'static str, Option<usize>),
}

fn titulo(ui: &mut Ui, t: Tema, campo: &Campo) -> egui::Id {
    ui.add_space(2.);
    let r = ui.label(RichText::new(campo.titulo).size(14.));
    if !campo.ayuda.is_empty() {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            ui.label(RichText::new(campo.ayuda).size(12.5).color(t.tenue));
        });
    }
    r.id
}

/// Una barra que ocupa el ancho, con el número al lado para escribirlo.
fn barra(ui: &mut Ui, id: egui::Id, v: &mut f64, (min, max): (f64, f64), unit: &str, percent: bool) -> bool {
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
    let a: Vec<f64> = v.and_then(Value::as_array).map(|a| a.iter().filter_map(|v| numero(Some(v))).collect()).unwrap_or_default();
    std::array::from_fn(|i| a.get(i).copied().unwrap_or(base) as f32)
}

fn lista(v: &[f32]) -> Value {
    Value::Array(v.iter().map(|v| real(*v as f64)).collect())
}

/// Quita el valor cuando es el mismo que usa el motor si falta: el archivo queda corto.
fn deja(capa: &mut Table, key: &str, v: Value, vacio: bool) {
    if vacio { drop(capa.remove(key)) } else { drop(capa.insert(key.into(), v)) }
}

pub fn campo(ui: &mut Ui, t: Tema, f: &'static Campo, capa: &mut Table, senales: &[String]) -> Option<Pide> {
    let mut pide = None;
    let text = |capa: &Table| capa.get(f.clave).and_then(Value::as_str).unwrap_or_default().to_string();
    ui.push_id(f.clave, |ui| {
        if let Si = f.clase {
            let mut on = capa.get(f.clave).and_then(Value::as_bool).unwrap_or(f.base != 0.);
            if t.fila(ui, f.titulo, f.ayuda, &mut on) {
                deja(capa, f.clave, on.into(), on == (f.base != 0.));
            }
            return;
        }
        let id = titulo(ui, t, f);
        let mut n = numero(capa.get(f.clave)).unwrap_or(f.base);
        match &f.clase {
            Si => {}
            Numero(min, max, unit) => {
                if barra(ui, id, &mut n, (*min, *max), unit, false) {
                    deja(capa, f.clave, real(n), n == f.base && n == 0.);
                }
            }
            Parte(min, max) => {
                if barra(ui, id, &mut n, (*min, *max), "", true) {
                    deja(capa, f.clave, real(n), n == f.base);
                }
            }
            Entero(min, max) => {
                let mut n = n as i64;
                ui.spacing_mut().slider_width = (ui.available_width() - 118.).max(60.);
                if ui.add(egui::Slider::new(&mut n, *min..=*max)).labelled_by(id).changed() {
                    deja(capa, f.clave, n.into(), n as f64 == f.base);
                }
            }
            Par(names) => {
                let mut v: Vec<f64> = capa.get(f.clave).and_then(Value::as_array).map(|a| a.iter().filter_map(|v| numero(Some(v))).collect()).unwrap_or_default();
                v.resize(2, f.base);
                if pareja(ui, names, &mut v[..], 0.0..=f64::MAX) {
                    let empty = v == [0., 0.];
                    deja(capa, f.clave, Value::Array(v.into_iter().map(real).collect()), empty);
                }
            }
            Color => {
                let mut v = rgb(capa.get(f.clave), f.base);
                if color(ui, &mut v) {
                    capa.insert(f.clave.into(), lista(&v));
                }
            }
            Colores => {
                let mut all: Vec<[f32; 3]> = capa.get(f.clave).and_then(Value::as_array).map(|a| a.iter().map(|v| rgb(Some(v), 1.)).collect()).unwrap_or(vec![[1.; 3]]);
                let mut changed = false;
                let (mut out, many) = (None, all.len() > 1);
                for (row, pair) in all.chunks_mut(2).enumerate() {
                    ui.horizontal(|ui| {
                        for (i, v) in pair.iter_mut().enumerate() {
                            let n = row * 2 + i;
                            ui.push_id(n, |ui| changed |= color(ui, v));
                            if many && t.icono(ui, icono::X, &format!("Quitar el color {}", n + 1), true) {
                                out = Some(n);
                            }
                        }
                    });
                }
                if let Some(n) = out {
                    all.remove(n);
                    changed = true;
                }
                if ui.button(format!("{}  Agregar color", icono::PLUS)).clicked() {
                    all.push([1., 0.8, 0.5]);
                    changed = true;
                }
                if changed {
                    capa.insert(f.clave.into(), Value::Array(all.iter().map(|v| lista(v)).collect()));
                }
            }
            Linea => {
                let mut v = text(capa);
                let hint = if f.clave == "letra" { "Noto Sans" } else { "" };
                if ui.add(egui::TextEdit::singleline(&mut v).hint_text(hint).desired_width(f32::INFINITY).margin(vec2(10., 8.))).labelled_by(id).changed() {
                    let empty = v.is_empty() && f.clave == "letra";
                    deja(capa, f.clave, v.into(), empty);
                }
            }
            Opcion(all) => {
                let v = text(capa);
                let now = all.iter().position(|(k, _)| *k == v).unwrap_or(0);
                let width = ui.available_width();
                let r = egui::ComboBox::from_id_salt("opcion").width(width).selected_text(all[now].1).show_ui(ui, |ui| {
                    for (i, (k, name)) in all.iter().enumerate() {
                        if t.renglon(ui, i == now, name) {
                            deja(capa, f.clave, (*k).into(), i == 0 && f.clave != "cuando");
                        }
                    }
                });
                r.response.labelled_by(id);
            }
            Archivo => {
                if archivo(ui, t, &text(capa)) {
                    pide = Some(Pide::Archivo(f.clave, None));
                }
            }
            Archivos => {
                let mut all: Vec<String> = capa.get(f.clave).and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(Into::into)).collect()).unwrap_or_default();
                let (mut out, many) = (None, all.len() > 1);
                for (i, name) in all.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if many && t.icono(ui, icono::X, &format!("Quitar {name}"), true) {
                            out = Some(i);
                        }
                        if archivo(ui, t, name) {
                            pide = Some(Pide::Archivo(f.clave, Some(i)));
                        }
                    });
                }
                if ui.button(format!("{}  Agregar otra", icono::PLUS)).clicked() {
                    pide = Some(Pide::Archivo(f.clave, Some(all.len())));
                }
                if let Some(i) = out {
                    all.remove(i);
                    capa.insert(f.clave.into(), Value::Array(all.into_iter().map(Value::String).collect()));
                }
            }
            Senal => {
                let now = text(capa);
                let width = ui.available_width();
                let shown = if now.is_empty() { "Ninguna" } else { &now };
                let r = egui::ComboBox::from_id_salt("senal").width(width).truncate().selected_text(shown).show_ui(ui, |ui| {
                    if t.renglon(ui, now.is_empty(), "Ninguna") {
                        capa.remove(f.clave);
                    }
                    for s in senales {
                        if t.renglon(ui, *s == now, s) {
                            capa.insert(f.clave.into(), s.clone().into());
                        }
                    }
                    if t.renglon(ui, false, &format!("{}  Señal nueva", icono::PLUS)) {
                        let new = (1..).map(|n| format!("señal {n}")).find(|n| !senales.contains(n)).unwrap();
                        capa.insert(f.clave.into(), new.into());
                    }
                });
                r.response.labelled_by(id);
            }
            Enteros => {
                // `nivel` es un solo número; `pasa_a`, una lista.
                let one = f.clave == "nivel";
                let now = match capa.get(f.clave) {
                    Some(Value::Array(a)) => a.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", "),
                    Some(v) => v.to_string(),
                    None => String::new(),
                };
                let mem = ui.scope_id().with("texto");
                let mut v = ui.data(|d| d.get_temp::<String>(mem)).unwrap_or(now.clone());
                let r = ui.add(egui::TextEdit::singleline(&mut v).desired_width(f32::INFINITY).margin(vec2(10., 8.))).labelled_by(id);
                if r.changed() {
                    let all: Vec<Value> = v.split(',').filter_map(|n| n.trim().parse::<u32>().ok()).map(|n| Value::Integer(n.into())).collect();
                    let empty = all.is_empty();
                    deja(capa, f.clave, if one { all.first().cloned().unwrap_or(0.into()) } else { Value::Array(all) }, empty);
                }
                // Mientras se escribe se respeta lo tecleado; al salir se ve lo que quedó.
                ui.data_mut(|d| if r.has_focus() { d.insert_temp(mem, v); } else { d.remove::<String>(mem); });
            }
        }
    });
    pide
}

fn archivo(ui: &mut Ui, t: Tema, name: &str) -> bool {
    ui.horizontal(|ui| {
        let r = ui.button("Cambiar");
        let shown = if name.is_empty() { "Sin elegir" } else { name };
        ui.add(egui::Label::new(RichText::new(shown).size(13.5).color(t.tenue)).truncate());
        r.clicked()
    })
    .inner
}

/// Dos números lado a lado, cada uno con su nombre.
pub fn pareja(ui: &mut Ui, names: &[&str; 2], v: &mut [f64], range: std::ops::RangeInclusive<f64>) -> bool {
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

/// Los controles que declara el código de un efecto.
pub fn ajustes(ui: &mut Ui, code: &str, capa: &mut Table) -> Result<(), String> {
    for p in efecto::params(code)? {
        let mut values = match capa.get("ajustes").and_then(|a| a.get(&p.name)) {
            Some(Value::Array(a)) => a.iter().filter_map(|v| numero(Some(v))).map(|v| v as f32).collect(),
            v => numero(v).map(|v| vec![v as f32]).unwrap_or_default(),
        };
        if values.len() != p.default.len() {
            values = p.default.clone();
        }
        ui.push_id(&p.name, |ui| {
            ui.add_space(2.);
            let id = ui.label(RichText::new(&p.label).size(14.)).id;
            let changed = match p.control {
                Control::Number { min, max } => {
                    let mut v = values[0] as f64;
                    let changed = barra(ui, id, &mut v, (min as f64, max as f64), "", false);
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
                let new = if let [v] = values[..] { real(v as f64) } else { lista(&values) };
                let all = capa.entry("ajustes").or_insert(Value::Table(Table::new()));
                if let Some(t) = all.as_table_mut() {
                    t.insert(p.name.clone(), new);
                }
            }
        });
    }
    Ok(())
}

/// Los campos de un grupo de esta lista.
pub fn del_grupo(all: &'static [Campo], grupo: &str) -> impl Iterator<Item = &'static Campo> {
    all.iter().filter(move |f| f.grupo == grupo)
}
