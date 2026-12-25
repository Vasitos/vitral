//! Ajustes compartidos entre el motor y el panel.
use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::{Path, PathBuf}};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub fondo: String,
    pub iconos: bool,
    /// Cuadros por segundo como máximo.
    pub fps: u32,
    /// 1 es normal; menos oscurece el fondo.
    pub brillo: f32,
    /// Apagado no se escucha nada: ni siquiera se abre `pw-record`.
    pub musica: bool,
    pub clics: bool,
    /// Con un juego a pantalla completa se detiene en todos los monitores.
    pub pausar_en_juegos: bool,
    /// Se detiene cuando el procesador o la gráfica pasan de su límite, en porcentaje.
    pub pausar_con_carga: bool,
    pub limite_cpu: u32,
    pub limite_gpu: u32,
    pub monitores_apagados: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            // Uno que no necesita nada aparte: es lo primero que ve quien instala Vitral.
            fondo: "lago".into(),
            iconos: true,
            fps: 30,
            brillo: 1.,
            musica: true,
            clics: true,
            pausar_en_juegos: true,
            pausar_con_carga: true,
            limite_cpu: 85,
            limite_gpu: 85,
            monitores_apagados: Vec::new(),
        }
    }
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let file = config_file();
        match fs::read_to_string(&file) {
            Ok(text) => Self::parse(&text).map_err(|e| format!("{}:\n{e}", file.display())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", file.display())),
        }
    }

    fn parse(text: &str) -> Result<Self, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        c.fps = c.fps.clamp(5, 60);
        c.limite_cpu = c.limite_cpu.clamp(20, 100);
        c.limite_gpu = c.limite_gpu.clamp(20, 100);
        c.brillo = if c.brillo.is_finite() { c.brillo.clamp(0.2, 1.) } else { 1. };
        Ok(c)
    }

    /// Escribe aparte y renombra: el motor nunca lee un archivo a medias.
    pub fn save(&self) -> Result<(), String> {
        escribir(&config_file(), &toml::to_string(self).map_err(|e| e.to_string())?)
    }
}

/// Escribe al lado y luego cambia el nombre: si algo falla, lo que había queda entero.
pub fn escribir(file: &Path, text: &str) -> Result<(), String> {
    let temp = file.with_file_name(format!(".{}.nuevo", file.file_name().unwrap_or_default().to_string_lossy()));
    fs::create_dir_all(file.parent().unwrap_or(Path::new("/")))
        .and_then(|_| fs::write(&temp, text))
        .and_then(|_| fs::rename(&temp, file))
        .map_err(|e| format!("{}: {e}", file.display()))
}

fn xdg(var: &str, default: &str) -> PathBuf {
    #[cfg(unix)]
    let home = || PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(default);
    // Lo que se puede volver a hacer va en la parte que Windows no lleva a otros equipos.
    #[cfg(windows)]
    let home = || PathBuf::from(env::var_os(if default == ".cache" { "LOCALAPPDATA" } else { "APPDATA" }).unwrap_or_default());
    env::var_os(var).filter(|v| !v.is_empty()).map_or_else(home, PathBuf::from).join("vitral")
}

pub fn config_file() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("config.toml")
}

/// Lo que el motor cuenta al panel. Vive en memoria y se borra al cerrar la sesión.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Aviso {
    pub cpu: Option<u32>,
    pub gpu: Option<u32>,
    /// Por qué está detenido: `juego`, `cpu`, `gpu`, o nada.
    pub pausa: Option<String>,
    /// Quién lo escribió: en Windows, el panel mide con esto cuánto gasta el motor.
    pub pid: u32,
}

impl Aviso {
    fn file() -> Option<PathBuf> {
        let dir = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).or_else(|| cfg!(windows).then(env::temp_dir))?;
        Some(dir.join("vitral.estado"))
    }

    pub fn load() -> Self {
        Self::file().and_then(|f| fs::read_to_string(f).ok()).and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    /// Si falla, el panel solo se queda sin el detalle.
    pub fn save(&self) {
        if let (Some(f), Ok(text)) = (Self::file(), toml::to_string(self)) {
            let _ = fs::write(f, text);
        }
    }
}

pub fn cache() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache")
}

pub fn fondos() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("fondos")
}

/// Trozos listos para agregar desde el editor. Cada uno es un fondo como cualquier otro.
pub fn piezas() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("piezas")
}

pub fn es_ruta(name: &str) -> bool {
    name.contains(std::path::is_separator)
}

/// Un nombre instalado, o la ruta de una carpeta.
pub fn fondo_dir(name: &str) -> Result<PathBuf, String> {
    let dir = if es_ruta(name) { PathBuf::from(name) } else { fondos().join(name) };
    if dir.join("fondo.toml").exists() { Ok(dir) } else { Err(format!("no encuentro el fondo «{name}» ({})", dir.display())) }
}

/// Fondos instalados: carpeta y nombre visible, en orden.
pub fn lista() -> Vec<(String, String)> {
    #[derive(Deserialize)]
    struct Head {
        nombre: String,
    }
    let entry = |e: fs::DirEntry| {
        let id = e.file_name().into_string().ok().filter(|n| !n.starts_with('.'))?;
        let text = fs::read_to_string(e.path().join("fondo.toml")).ok()?;
        let name = toml::from_str::<Head>(&text).map_or(id.clone(), |h| h.nombre);
        Some((id, name))
    };
    let mut all: Vec<_> = fs::read_dir(fondos()).into_iter().flatten().flatten().filter_map(entry).collect();
    all.sort_by_key(|(_, name)| name.to_lowercase());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acepta_archivos_viejos_y_corrige_valores_absurdos() {
        let c = Config::parse("fondo = \"x\"\niconos = false").unwrap();
        assert_eq!((c.fondo.as_str(), c.iconos, c.fps, c.musica), ("x", false, 30, true));
        let c = Config::parse("fps = 9000\nbrillo = nan").unwrap();
        assert_eq!((c.fps, c.brillo), (60, 1.));
        assert!(Config::parse("fps = \"mucho\"").is_err());
        let c = Config { brillo: 0.5, monitores_apagados: vec!["DP-3".into()], ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).unwrap(), c);
    }
}
