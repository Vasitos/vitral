//! Lo que el panel le pide al sistema. Nada de esto corre en el hilo de la ventana.
#[cfg_attr(unix, path = "so_linux.rs")]
#[cfg_attr(windows, path = "so_windows.rs")]
mod so;

pub use so::*;
use std::{env, fs, path::{Path, PathBuf}, process::Command};
use vitral::{
    agregar::libre,
    compartir,
    config::{cache, es_ruta, fondos},
};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Estado {
    pub encendido: bool,
    pub al_iniciar: bool,
    pub cpu_ns: Option<u64>,
    pub memoria: Option<u64>,
}

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let out = vitral::callado(Command::new(program).args(args)).output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim_end().into());
    }
    let text = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if text.is_empty() { format!("{program} falló") } else { text })
}

fn vitral() -> PathBuf {
    let beside = env::current_exe().ok().map(|p| p.with_file_name(format!("vitral{}", env::consts::EXE_SUFFIX))).filter(|p| p.exists());
    beside.unwrap_or_else(|| "vitral".into())
}

pub fn agregar(file: &str) -> Result<String, String> {
    let much = |e: String| if e.contains("memory allocation") { "ese fondo necesita demasiada memoria".into() } else { e };
    run(&vitral().to_string_lossy(), &["agregar", file]).map_err(much)
}

pub const IMAGENES: &str = "*.png *.jpg *.jpeg *.webp *.gif *.svg *.tpz *.tira";

/// Pregunta dónde y guarda el fondo en un solo archivo. Devuelve el nombre con que quedó.
pub fn compartir(id: &str) -> Result<Option<String>, String> {
    let to = elegir_destino("Guardar el fondo para compartirlo", &format!("{id}.{}", compartir::EXTENSION))?;
    let Some(mut to) = to.map(PathBuf::from) else { return Ok(None) };
    if to.extension().is_none_or(|e| e != compartir::EXTENSION) {
        // Con otro nombre que el que se confirmó, no se reemplaza nada que ya exista.
        let dir = to.parent().unwrap_or(Path::new("/")).to_path_buf();
        to = dir.join(libre(&dir, &to.file_name().unwrap_or_default().to_string_lossy(), &format!(".{}", compartir::EXTENSION)));
    }
    compartir::guardar(&fondos().join(id), &to)?;
    Ok(Some(to.file_name().unwrap_or_default().to_string_lossy().into_owned()))
}

pub fn a_la_papelera(id: &str) -> Result<(), String> {
    // Solo carpetas de fondos instalados, nunca una ruta.
    if id.is_empty() || id.starts_with('.') || es_ruta(id) {
        return Err(format!("«{id}» no es un fondo instalado"));
    }
    tirar(&fondos().join(id))
}

/// Imagen chica de un fondo o una pieza, guardada como `key` para no dibujarla cada vez.
pub fn miniatura(from: &Path, key: &str, how: &[&str]) -> Result<image::RgbaImage, String> {
    let dir = cache().join("miniaturas");
    let file = dir.join(format!("{key}.png"));
    let time = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
    if time(&file) > time(&from.join("fondo.toml"))
        && let Ok(img) = image::open(&file)
    {
        return Ok(img.into_rgba8());
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let big = dir.join(format!(".{key}.png"));
    let done = run(&vitral().to_string_lossy(), &[&["foto", &from.to_string_lossy(), &big.to_string_lossy()], how].concat()).and_then(|_| image::open(&big).map_err(|e| e.to_string()));
    let _ = fs::remove_file(&big);
    let small = done?.resize_to_fill(640, 360, image::imageops::FilterType::Triangle).into_rgba8();
    small.save(&file).map_err(|e| e.to_string())?;
    Ok(small)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_papelera_no_acepta_rutas() {
        for id in ["", ".", "..", "../x", "/etc", ".oculto"] {
            assert!(a_la_papelera(id).unwrap_err().contains("no es un fondo"), "{id}");
        }
    }
}
