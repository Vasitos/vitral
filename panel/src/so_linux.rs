//! Lo que el panel le pide a Linux.
use super::{Estado, run};
use std::{env, fs, path::{Path, PathBuf}, process::Command};

/// `accion` es start, stop, enable o disable.
pub fn servicio(action: &str) -> Result<(), String> {
    run("systemctl", &["--user", action, "vitral.service"]).map(drop)
}

pub fn estado() -> Result<Estado, String> {
    let fields = "ActiveState,UnitFileState,CPUUsageNSec,MemoryCurrent";
    Ok(leer(&run("systemctl", &["--user", "show", "vitral.service", "-p", fields])?))
}

fn leer(text: &str) -> Estado {
    let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
    // Apagado, systemd responde «[not set]» o el número más grande posible.
    let num = |key| get(key).and_then(|v| v.parse().ok()).filter(|n| *n != u64::MAX);
    Estado {
        encendido: matches!(get("ActiveState"), Some("active" | "activating" | "reloading")),
        al_iniciar: get("UnitFileState") == Some("enabled"),
        cpu_ns: num("CPUUsageNSec"),
        memoria: num("MemoryCurrent"),
    }
}

/// El modelo que el monitor declara en su EDID.
fn modelo(edid: &[u8]) -> Option<String> {
    let block = edid.get(54..126)?.chunks(18).find(|b| b.starts_with(&[0, 0, 0, 0xfc]))?;
    let name = String::from_utf8_lossy(&block[5..]).split('\n').next()?.trim().to_string();
    (!name.is_empty()).then_some(name)
}

/// Monitores conectados: salida (DP-2) y descripción.
pub fn monitores() -> Vec<(String, String)> {
    let one = |e: fs::DirEntry| {
        let read = |f| fs::read_to_string(e.path().join(f)).unwrap_or_default();
        let name = e.file_name().into_string().ok()?;
        let (card, output) = name.split_once('-')?;
        let on = card.starts_with("card") && read("status").trim() == "connected";
        let size = read("modes").lines().next().unwrap_or_default().replace('x', " × ");
        let model = fs::read(e.path().join("edid")).ok().and_then(|b| modelo(&b));
        on.then(|| (output.to_string(), model.into_iter().chain([size]).collect::<Vec<_>>().join(", ")))
    };
    let mut all: Vec<_> = fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().filter_map(one).collect();
    all.sort();
    all
}

/// Lo que pregunta kdialog o zenity. `None` si se cierra sin elegir.
fn preguntar(kde: &[&str], otro: &[&str]) -> Result<Option<String>, String> {
    let out = Command::new("kdialog").args(kde).output().or_else(|_| Command::new("zenity").args(otro).output());
    let out = out.map_err(|_| "Para elegir archivos hace falta kdialog o zenity.".to_string())?;
    let path = String::from_utf8_lossy(&out.stdout).trim_end_matches('\n').to_string();
    Ok(Some(path).filter(|p| out.status.success() && !p.is_empty()))
}

pub fn elegir_archivo(title: &str, types: &str) -> Result<Option<String>, String> {
    let home = env::var("HOME").unwrap_or_default();
    preguntar(&["--title", title, "--getopenfilename", &home, types], &["--file-selection", "--title", title, "--file-filter", types])
}

/// Pregunta dónde guardar un archivo.
pub fn elegir_destino(title: &str, name: &str) -> Result<Option<String>, String> {
    let start = PathBuf::from(env::var("HOME").unwrap_or_default()).join(name).to_string_lossy().into_owned();
    preguntar(
        &["--title", title, "--getsavefilename", &start, "*.vitral"],
        &["--file-selection", "--save", "--confirm-overwrite", "--title", title, "--filename", &start],
    )
}

pub fn tirar(dir: &Path) -> Result<(), String> {
    run("gio", &["trash", &dir.to_string_lossy()]).map(drop)
}

pub fn abrir_carpeta(dir: &Path) {
    vitral::spawn(Command::new("xdg-open").arg(dir));
}

pub fn vivo(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Aquí de esto se encarga `instalar.sh`.
pub fn preparar() -> Result<(), String> {
    Ok(())
}

/// La letra `family`, normal o en negrita.
pub fn letra(family: &str, bold: bool) -> Option<Vec<u8>> {
    let pattern = if bold { format!("{family}:bold") } else { family.into() };
    let out = Command::new("fc-match").args(["-f", "%{file}", &pattern]).output().ok()?;
    let file = String::from_utf8(out.stdout).ok()?;
    let known = [".ttf", ".otf"].iter().any(|e| file.ends_with(e));
    fs::read(&file).ok().filter(|_| known)
}

/// Si el instalador ya reemplazó este programa, la ruta del nuevo.
pub fn version_nueva() -> Option<PathBuf> {
    let now = fs::read_link("/proc/self/exe").ok()?;
    let new = PathBuf::from(now.to_str()?.strip_suffix(" (deleted)")?);
    new.exists().then_some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entiende_a_systemd() {
        let on = leer("ActiveState=active\nUnitFileState=enabled\nCPUUsageNSec=1200\nMemoryCurrent=39755776");
        assert_eq!(on, Estado { encendido: true, al_iniciar: true, cpu_ns: Some(1200), memoria: Some(39755776) });
        let off = leer("ActiveState=inactive\nUnitFileState=\nCPUUsageNSec=[not set]\nMemoryCurrent=18446744073709551615");
        assert_eq!(off, Estado::default());
    }

    #[test]
    fn lee_el_modelo_del_monitor() {
        let mut edid = vec![0; 128];
        assert_eq!(modelo(&edid), None);
        edid[72..90].copy_from_slice(b"\0\0\0\xfc\0LG ULTRA\n    ");
        assert_eq!(modelo(&edid).as_deref(), Some("LG ULTRA"));
        assert_eq!(modelo(&edid[..60]), None);
    }
}
