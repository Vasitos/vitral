//! `vitral agregar`: convierte una imagen o un GIF en un fondo instalado.
use crate::{
    asset::Asset,
    compartir,
    config::fondos,
    importar::{self, Cut},
};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits};
use std::{fs, path::Path};

/// Lo mismo que puede usar el motor: si no le alcanza a este proceso, el fondo no llega a instalarse.
const MEMORIA: u64 = 512 << 20;

#[cfg(unix)]
fn limitar() -> Result<(), String> {
    use rustix::process::{DumpableBehavior, Resource, Rlimit, set_dumpable_behavior, setrlimit};
    setrlimit(Resource::Data, Rlimit { current: Some(MEMORIA), maximum: Some(MEMORIA) }).map_err(|e| e.to_string())?;
    // Al pasarse, Rust corta el programa: que Plasma no lo muestre como un fallo de Vitral.
    set_dumpable_behavior(DumpableBehavior::NotDumpable).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn limitar() -> Result<(), String> {
    crate::windows::limitar(MEMORIA, None)
}

pub fn run(file: &Path) -> Result<String, String> {
    if file.extension().is_some_and(|e| e.eq_ignore_ascii_case(compartir::EXTENSION)) {
        limitar()?;
        return compartir::abrir(file);
    }
    let title = file.file_stem().ok_or("ese archivo no tiene nombre")?.to_string_lossy().into_owned();
    let id = libre(&fondos(), &slug(&title), "");
    // Se arma en una carpeta oculta: si algo falla no queda un fondo a medias.
    let temp = fondos().join(format!(".{id}"));
    fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let done = build(file, &temp, &title).and_then(|_| fs::rename(&temp, fondos().join(&id)).map_err(|e| e.to_string()));
    if done.is_err() {
        let _ = fs::remove_dir_all(&temp);
    }
    done.map(|_| id)
}

/// Prepara una imagen o animación para usarla en un fondo y la deja en `dir`. Devuelve el nombre con que quedó.
pub fn traer(file: &Path, dir: &Path, cut: Cut) -> Result<String, String> {
    let kind = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let to = match kind.as_str() {
        "gif" => "tpz",
        "svg" | "tpz" | "tira" => &kind,
        _ => "png",
    };
    let name = libre(dir, &slug(&file.file_stem().unwrap_or_default().to_string_lossy()), &format!(".{to}"));
    let out = dir.join(&name);
    let done = match kind.as_str() {
        "gif" => importar::run(file, &out, cut).map(drop),
        "svg" | "tpz" | "tira" => fs::copy(file, &out).map(drop).map_err(|e| e.to_string()),
        _ => convert(file, &out),
    };
    // Que se pueda dibujar de verdad, no solo copiar.
    done.and_then(|_| Asset::load(&out)).map(|_| name).inspect_err(|_| drop(fs::remove_file(&out)))
}

/// La deja en PNG y de un tamaño razonable. Solo pasan los puntos: los datos de la cámara dicen dónde se tomó la foto.
fn convert(file: &Path, out: &Path) -> Result<(), String> {
    let open = || -> image::ImageResult<DynamicImage> {
        let mut reader = ImageReader::open(file)?.with_guessed_format()?;
        let mut limits = Limits::default();
        limits.max_alloc = Some(MEMORIA);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        let turn = decoder.orientation()?;
        let mut img = DynamicImage::from_decoder(decoder)?;
        img.apply_orientation(turn);
        Ok(img)
    };
    let img = open().map_err(|_| "no pude leer esa imagen; prueba con PNG, JPG, WebP, SVG o GIF")?;
    let img = if img.width() > 3840 || img.height() > 2160 { img.resize(3840, 2160, image::imageops::FilterType::CatmullRom) } else { img };
    DynamicImage::from(img.into_rgba8()).save_with_format(out, image::ImageFormat::Png).map_err(|e| e.to_string())
}

fn build(file: &Path, dir: &Path, title: &str) -> Result<(), String> {
    let name = traer(file, dir, Cut::Nothing)?;
    let [w, h] = Asset::load(&dir.join(&name))?.canvas;
    let text = format!(
        "nombre = {}\ntamano = [{w}, {h}]\n\n[[capa]]\ntipo = \"imagen\"\narchivo = \"{name}\"\n\n# Un brillo suave que late con los graves.\n[[capa]]\nnombre = \"Brillo con los graves\"\ntipo = \"luz\"\ncentro = [{}, {}]\nradio = [{w}, {h}]\ncolor = [1.0, 1.0, 1.0]\nfuerza = 0.14\ncon = \"graves\"\n",
        toml::Value::from(title), w / 2, h / 2
    );
    fs::write(dir.join("fondo.toml"), text).map_err(|e| e.to_string())
}

/// El primer nombre que no exista en `dir`: `base`, `base-2`, `base-3`...
pub fn libre(dir: &Path, base: &str, end: &str) -> String {
    (1..).map(|n| if n == 1 { format!("{base}{end}") } else { format!("{base}-{n}{end}") }).find(|n| !dir.join(n).exists()).unwrap()
}

pub fn slug(name: &str) -> String {
    let plain = |c: char| "áaéeíióoúuüuñn".chars().collect::<Vec<_>>().chunks(2).find(|p| p[0] == c).map_or(c, |p| p[1]);
    let dashed: String = name.to_lowercase().chars().map(plain).map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let clean: Vec<_> = dashed.split('-').filter(|s| !s.is_empty()).collect();
    if clean.is_empty() { "fondo".into() } else { clean.join("-") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_foto_llega_derecha_y_sin_los_datos_de_la_camara() {
        let dir = std::env::temp_dir().join(format!("vitral-foto-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut jpg = Vec::new();
        DynamicImage::new_rgb8(60, 30).write_to(&mut std::io::Cursor::new(&mut jpg), image::ImageFormat::Jpeg).unwrap();
        // Exif: el modelo de la cámara, y que la foto está acostada.
        let mut exif = b"\xff\xe1\0\x36Exif\0\0II*\0\x08\0\0\0\x02\0".to_vec();
        exif.extend(b"\x0f\x01\x02\0\x08\0\0\0\x26\0\0\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0SECRETO\0");
        jpg.splice(2..2, exif);
        fs::write(dir.join("a.jpg"), jpg).unwrap();
        let name = traer(&dir.join("a.jpg"), &dir, Cut::Nothing).unwrap();
        assert_eq!(Asset::load(&dir.join(&name)).unwrap().canvas, [30., 60.].map(|v| v as _));
        assert!(!fs::read(dir.join(&name)).unwrap().windows(7).any(|w| w == b"SECRETO"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn nombres_de_carpeta_seguros() {
        assert_eq!(slug("Mi Fondo (1)"), "mi-fondo-1");
        assert_eq!(slug("Traído, mi versión Ñ"), "traido-mi-version-n");
        assert_eq!(slug("../../etc"), "etc");
        assert_eq!(slug("夜"), "fondo");
    }
}
