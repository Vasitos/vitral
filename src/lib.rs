//! El motor. El panel lo usa para que la vista previa del editor sea idéntica al fondo.
pub mod agregar;
pub mod asset;
pub mod audio;
pub mod carga;
pub mod compartir;
mod carrera;
pub mod config;
pub mod efecto;
pub mod gfx;
#[cfg(unix)]
mod iconos;
pub mod importar;
pub mod incluidos;
pub mod scene;
#[cfg(unix)]
mod tapado;
#[cfg_attr(windows, path = "ventana_windows.rs")]
pub mod ventana;
#[cfg(windows)]
pub mod windows;

use std::{process::Command, thread};

/// En Windows, que un programa de consola no abra su ventana negra.
pub fn callado(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(cmd, windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    cmd
}

/// Lanza un programa sin esperarlo ni dejar procesos zombis.
pub fn spawn(cmd: &mut Command) {
    match callado(cmd).spawn() {
        Ok(mut child) => drop(thread::spawn(move || child.wait())),
        Err(e) => eprintln!("vitral: {:?}: {e}", cmd.get_program()),
    }
}
