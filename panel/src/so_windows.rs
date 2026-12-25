//! Lo que el panel le pide a Windows. Mismas funciones que en `so_linux.rs`.
use super::Estado;
use std::{env, fs, mem::size_of, os::windows::ffi::OsStrExt, path::{Path, PathBuf}, process::Command, ptr::{null, null_mut}};
use vitral::{
    config::{Aviso, config_file, fondos, piezas},
    incluidos,
    windows::{Turno, ancho, numero},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, FILETIME},
    System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW},
        Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
    UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW, SHFileOperationW},
};

pub use vitral::windows::vivo;

/// Los programas que Windows abre al iniciar la sesión de la persona.
const ARRANQUE: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// `accion` es start, stop, enable o disable.
pub fn servicio(action: &str) -> Result<(), String> {
    let (key, name) = (ancho(ARRANQUE), ancho("Vitral"));
    // SAFETY: textos terminados en cero que viven durante la llamada.
    let code = match action {
        "start" if Turno::otro(false) => return Ok(()),
        "start" => {
            let motor = super::vitral();
            return vitral::callado(&mut Command::new(&motor)).spawn().map(drop).map_err(|e| format!("{}: {e}", motor.display()));
        }
        "stop" => {
            Turno::otro(true);
            return Ok(());
        }
        // Lo abre el panel, porque el motor solo mostraría una ventana negra.
        "enable" => {
            let me = env::current_exe().map_err(|e| e.to_string())?;
            let line = ancho(&format!("\"{}\" --fondo", me.display()));
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, line.as_ptr().cast(), line.len() as u32 * 2) }
        }
        _ => match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) } {
            ERROR_FILE_NOT_FOUND => 0,
            code => code,
        },
    };
    if code == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(code as i32).to_string()) }
}

pub fn estado() -> Result<Estado, String> {
    let (key, name) = (ancho(ARRANQUE), ancho("Vitral"));
    let al_iniciar = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) } == 0;
    let encendido = Turno::otro(false);
    let (cpu_ns, memoria) = encendido.then(|| gasto(Aviso::load().pid)).flatten().unzip();
    Ok(Estado { encendido, al_iniciar, cpu_ns, memoria })
}

/// Tiempo de procesador en nanosegundos y memoria en bytes.
fn gasto(pid: u32) -> Option<(u64, u64)> {
    // SAFETY: todo apunta a memoria nuestra, y se cierra lo que se abre.
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let [mut a, mut b, mut kernel, mut user] = [FILETIME::default(); 4];
        let mut memory = PROCESS_MEMORY_COUNTERS::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let ok = GetProcessTimes(p, &mut a, &mut b, &mut kernel, &mut user) != 0 && GetProcessMemoryInfo(p, &mut memory, size) != 0;
        CloseHandle(p);
        // Windows cuenta el tiempo de a 100 nanosegundos.
        ok.then_some(((numero(kernel) + numero(user)) * 100, memory.WorkingSetSize as u64))
    }
}

pub fn monitores() -> Vec<(String, String)> {
    vitral::ventana::monitores().into_iter().map(|(n, r)| (n, format!("{} × {}", r.right - r.left, r.bottom - r.top))).collect()
}

pub fn elegir_archivo(title: &str, types: &str) -> Result<Option<String>, String> {
    let kinds: Vec<_> = types.split(' ').map(|t| t.trim_start_matches("*.")).collect();
    let file = rfd::FileDialog::new().set_title(title).add_filter("Fondos e imágenes", &kinds).pick_file();
    Ok(file.map(|f| f.to_string_lossy().into_owned()))
}

/// Pregunta dónde guardar un archivo.
pub fn elegir_destino(title: &str, name: &str) -> Result<Option<String>, String> {
    let file = rfd::FileDialog::new().set_title(title).set_file_name(name).add_filter("Fondo de Vitral", &["vitral"]).save_file();
    Ok(file.map(|f| f.to_string_lossy().into_owned()))
}

pub fn tirar(dir: &Path) -> Result<(), String> {
    // La lista termina con un cero de más.
    let from: Vec<u16> = dir.as_os_str().encode_wide().chain([0, 0]).collect();
    let flags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as u16;
    // SAFETY: `from` vive durante la llamada; lo demás en cero es «nada».
    let code = unsafe {
        let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: from.as_ptr(), pTo: null(), fFlags: flags, ..std::mem::zeroed() };
        SHFileOperationW(&mut op)
    };
    if code == 0 { Ok(()) } else { Err(format!("Windows no pudo mover el fondo a la papelera ({code})")) }
}

pub fn abrir_carpeta(dir: &Path) {
    vitral::spawn(Command::new("explorer").arg(dir));
}

/// Deja listos los fondos que vienen junto al programa. La primera vez también enciende el fondo.
pub fn preparar() -> Result<(), String> {
    let first = !config_file().exists() && !fondos().exists();
    let base = env::current_exe().map_err(|e| e.to_string())?;
    for (name, to) in [("fondos", fondos()), ("piezas", piezas())] {
        let from = base.with_file_name(name);
        if from.is_dir() {
            incluidos::copiar(&from, &to)?;
        }
    }
    if first { servicio("start") } else { Ok(()) }
}

/// La letra de Windows, normal o en negrita.
pub fn letra(_: &str, bold: bool) -> Option<Vec<u8>> {
    let dir = PathBuf::from(env::var_os("WINDIR")?).join("Fonts");
    fs::read(dir.join(if bold { "segoeuib.ttf" } else { "segoeui.ttf" })).ok()
}

/// En Windows no se puede reemplazar un programa abierto.
pub fn version_nueva() -> Option<PathBuf> {
    None
}
