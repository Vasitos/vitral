//! Until 0.1.0 everything a person could see or write was in Spanish: the file of a wallpaper, its fields, the folders
//! and the settings. All of it is still read. Nothing is written that way any more.
use crate::{
    bundled,
    config::{cache, pieces, wallpapers},
    scene::read,
};
use std::{fs, path::{Path, PathBuf}};
use toml::{Table, Value};

pub const MANIFEST: &str = "wallpaper.toml";
pub const OLD_MANIFEST: &str = "fondo.toml";

const KEYS: &[(&str, &str)] = &[
    ("nombre", "name"), ("grupo", "group"), ("descripcion", "description"), ("tamano", "size"), ("pixelado", "pixelated"), ("capa", "layer"),
    ("tipo", "type"), ("oculta", "hidden"), ("archivo", "file"), ("archivos", "files"), ("sumar", "add"), ("fuerza", "strength"),
    ("con", "react"), ("correr", "scroll"), ("salto", "jump"), ("latir", "pulse"), ("flotar", "float"), ("giro", "tilt"),
    ("girar", "spin"), ("desde_nivel", "from_level"), ("ajustes", "settings"), ("evento", "event"), ("texto", "text"), ("reloj", "clock"),
    ("alto", "height"), ("ancho", "width"), ("letra", "font"), ("grosor", "weight"), ("borde", "outline"), ("alinear", "align"),
    ("centro", "center"), ("radio", "radius"), ("zona", "zone"), ("rebote", "bounce"), ("vaiven", "sway"), ("emite", "emits"),
    ("baja_cada", "level_down_every"), ("mareo", "wobble"), ("estado", "state"), ("origen", "origin"), ("dispersion", "spread"), ("por_segundo", "per_second"),
    ("siempre", "always"), ("por_golpe", "per_beat"), ("vida", "life"), ("velocidad", "speed"), ("angulo", "angle"), ("abanico", "fan"),
    ("gravedad", "gravity"), ("colores", "colors"), ("por_evento", "per_event"), ("seguir", "follow"), ("retraso", "delay"), ("dura", "duration"),
    ("accion", "action"), ("cuando", "when"), ("golpes", "beats"), ("voltear_cada", "flip_every"), ("sostener", "hold"), ("nivel", "level"),
    ("repetir", "repeat"), ("pasa_a", "next"), ("carpeta", "folder"), ("corredores", "runners"), ("carriles", "lanes"), ("escala", "scale"),
    ("largo", "length"), ("salida", "start"), ("meta", "finish"), ("sombra", "shadow"), ("polvo", "dust"), ("animo", "cheer"),
    ("tablero", "board"), ("tablero_en", "board_at"),
];
const TYPES: &[(&str, &str)] = &[("imagen", "image"), ("efecto", "effect"), ("texto", "text"), ("luz", "light"), ("personaje", "character"), ("objeto", "object"), ("particulas", "particles"), ("boton", "button"), ("carrera", "race")];
const REACTS: &[(&str, &str)] = &[("nada", "none"), ("graves", "bass"), ("medios", "mids"), ("agudos", "treble"), ("volumen", "volume"), ("golpe", "beat"), ("vela", "candle")];
const WHENS: &[(&str, &str)] = &[("reposo", "rest"), ("encima", "hover"), ("musica", "music"), ("energia", "energy"), ("clic", "click"), ("entrar", "enter")];
const ALIGNS: &[(&str, &str)] = &[("izquierda", "left"), ("centro", "center"), ("derecha", "right")];
const ACTIONS: &[(&str, &str)] = &[("pausar-musica", "pause-music"), ("siguiente-cancion", "next-track")];
const GROUPS: &[(&str, &str)] = &[("fondos", "backgrounds"), ("clima", "weather"), ("musica", "music"), ("interactivo", "interactive"), ("texto", "text"), ("mias", "mine")];

/// Folders of what comes with Vitral.
const IDS: &[(&str, &str)] = &[
    ("agujero-negro", "black-hole"), ("ciudad", "city"), ("cometa", "comet"), ("lago", "lake"), ("medusas", "jellyfish"), ("santuario", "shrine"),
    ("anillo", "ring"), ("barras", "bars"), ("confeti", "confetti"), ("degradado", "gradient"), ("estrellas", "stars"), ("lluvia", "rain"),
    ("luciernagas", "fireflies"), ("niebla", "fog"), ("nieve", "snow"), ("onda", "ripple"), ("petalos", "petals"), ("reloj", "clock"),
];

fn new_name<'a>(names: &[(&str, &'a str)], old: &str) -> Option<&'a str> {
    names.iter().find(|n| n.0 == old).map(|n| n.1)
}

/// The file that describes the wallpaper in `dir`, whichever it has.
pub fn manifest_file(dir: &Path) -> PathBuf {
    let (new, old) = (dir.join(MANIFEST), dir.join(OLD_MANIFEST));
    if !new.exists() && old.exists() { old } else { new }
}

/// Reads the manifest in `dir` with today's names, whatever it was written with.
pub fn read_manifest(dir: &Path) -> Result<Table, String> {
    let file = manifest_file(dir);
    let table = toml::from_str(&read(&file)?).map_err(|e| format!("{}:\n{e}", file.display()))?;
    Ok(if file.ends_with(OLD_MANIFEST) { translate(table) } else { table })
}

fn translate(table: Table) -> Table {
    let one = |(key, value): (String, Value)| {
        let values = match key.as_str() {
            "tipo" => TYPES,
            "con" => REACTS,
            "cuando" => WHENS,
            "alinear" => ALIGNS,
            "accion" => ACTIONS,
            "grupo" => GROUPS,
            _ => &[],
        };
        let value = match value {
            Value::String(s) => Value::String(new_name(values, &s).map_or(s, Into::into)),
            // Layers, and the states of a character. The controls of an effect belong to its code and stay as they are.
            Value::Array(a) => Value::Array(a.into_iter().map(|v| if let Value::Table(t) = v { Value::Table(translate(t)) } else { v }).collect()),
            v => v,
        };
        (new_name(KEYS, &key).map_or(key, Into::into), value)
    };
    table.into_iter().map(one).collect()
}

/// The name today of a wallpaper that comes with Vitral, if it is installed and the old one is not.
pub fn wallpaper_id(old: &str) -> Option<&'static str> {
    new_name(IDS, old).filter(|new| !wallpapers().join(old).exists() && wallpapers().join(new).exists())
}

/// Moves the folders of 0.1.0 to their new names. Never replaces anything: if both exist, the old one stays where it was.
pub fn migrate() {
    for (old, new) in [("fondos", wallpapers()), ("piezas", pieces())] {
        let old = new.with_file_name(old);
        let Ok(all) = fs::read_dir(&old) else { continue };
        let _ = fs::create_dir_all(&new);
        for e in all.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            // Only Vitral's own change their name; a person's wallpaper keeps the one it was given.
            let id = new_name(IDS, &name).filter(|_| bundled::ours(&e.path())).unwrap_or(&name);
            if !new.join(id).exists() {
                let _ = fs::rename(e.path(), new.join(id));
            } else if bundled::marked(&e.path()) {
                let _ = fs::remove_dir_all(e.path());
            }
        }
        // Goes away only when empty.
        let _ = fs::remove_dir(&old);
        let _ = fs::remove_dir_all(cache().join("miniaturas"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Scene;

    #[test]
    fn reads_wallpapers_written_in_spanish() {
        let dir = std::env::temp_dir().join(format!("vitral-legacy-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.svg"), "<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/>").unwrap();
        fs::write(dir.join("e.glsl"), "uniform float giro; // 0..3 = 1 Giro\nvec4 efecto(vec2 uv) { return vec4(giro * tiempo); }").unwrap();
        let old = r#"
            nombre = "Viejo"
            grupo = "clima"
            tamano = [800, 600]
            pixelado = true
            [[capa]]
            nombre = "Dibujo"
            tipo = "efecto"
            archivo = "e.glsl"
            ajustes = { giro = 2.0 }
            con = "golpe"
            desde_nivel = 1
            [[capa]]
            tipo = "personaje"
            x = 0
            y = 0
            ancho = 10
            zona = [0, 0, 9, 9]
            baja_cada = 5
            estado = [{ cuando = "reposo", archivo = "a.svg" }, { cuando = "clic", archivo = "a.svg", golpes = 2, pasa_a = [1] }]
            [[capa]]
            tipo = "boton"
            zona = [0, 0, 9, 9]
            accion = "siguiente-cancion"
            [[capa]]
            tipo = "texto"
            texto = "musica"
            x = 1
            y = 1
            alto = 20
            alinear = "derecha"
            oculta = true
        "#;
        fs::write(dir.join(OLD_MANIFEST), old).unwrap();
        let s = Scene::load(&dir).unwrap();
        assert_eq!((s.name.as_str(), s.size, s.sharp, s.effects[0].values[0].1[0]), ("Viejo", [800., 600.], true, 2.));
        let t = read_manifest(&dir).unwrap();
        assert_eq!((t["group"].as_str(), t["layer"][3]["text"].as_str()), (Some("weather"), Some("musica")), "what the person wrote is not touched");
        // With both, the new one is the good one.
        fs::write(dir.join(MANIFEST), "name = 'New'").unwrap();
        assert_eq!(Scene::load(&dir).unwrap().name, "New");
        fs::remove_dir_all(&dir).unwrap();
    }
}
