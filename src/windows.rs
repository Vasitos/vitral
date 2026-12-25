//! Lo que se le pide a Windows y no es dibujar. Cada función dice qué hace en Linux su par.
use std::{ffi::c_void, ptr::null};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, FILETIME, GetLastError, HANDLE, SYSTEMTIME, WAIT_OBJECT_0, WAIT_TIMEOUT},
    Globalization::{GetDateFormatEx, GetTimeFormatEx},
    System::{
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE, JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
            JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JobObjectCpuRateControlInformation, JobObjectExtendedLimitInformation, SetInformationJobObject,
        },
        SystemInformation::GetLocalTime,
        Threading::{
            CreateEventW, EVENT_MODIFY_STATE, GetCurrentProcess, GetSystemTimes, OpenEventW, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent,
            WaitForSingleObject,
        },
    },
};

pub fn ancho(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn numero(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

/// Tiempo total y desocupado de todos los núcleos.
pub fn cpu_times() -> Option<(u64, u64)> {
    let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
    // SAFETY: las tres apuntan a memoria nuestra.
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0;
    // El tiempo desocupado ya viene contado dentro de `kernel`.
    ok.then(|| (numero(kernel) + numero(user), numero(idle)))
}

/// Topes que Windows hace cumplir a este programa, como `vitral.service`: memoria, y procesador en centésimas de núcleo.
pub fn limitar(memory: u64, cpu: Option<u32>) -> Result<(), String> {
    let set = |job: HANDLE, class, info: *const c_void, size: usize| unsafe { SetInformationJobObject(job, class, info, size as u32) != 0 };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY;
    limits.ProcessMemoryLimit = memory as usize;
    // SAFETY: los datos viven durante las llamadas. El grupo queda abierto a propósito: dura lo que dure el programa.
    let ok = unsafe {
        let job = CreateJobObjectW(null(), null());
        let mut ok = set(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits));
        if let Some(percent) = cpu {
            // Windows lo pide sobre todos los núcleos juntos, en diezmilésimas.
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
            let mut rate = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION { ControlFlags: JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP, ..Default::default() };
            rate.Anonymous.CpuRate = (percent * 100 / cores).max(1);
            ok &= set(job, JobObjectCpuRateControlInformation, (&raw const rate).cast(), size_of_val(&rate));
        }
        ok && AssignProcessToJobObject(job, GetCurrentProcess()) != 0
    };
    if ok { Ok(()) } else { Err("Windows no aceptó los topes de consumo".into()) }
}

/// Existe mientras el fondo está encendido, y activarlo lo apaga. Así el panel lo encuentra sin buscar procesos.
pub struct Turno(HANDLE);

fn nombre() -> Vec<u16> {
    ancho("Local\\VitralEncendido")
}

impl Turno {
    pub fn tomar() -> Result<Self, String> {
        // SAFETY: el nombre termina en cero.
        unsafe {
            let event = CreateEventW(null(), 1, 0, nombre().as_ptr());
            if event.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
                return Err("el fondo ya está encendido".into());
            }
            Ok(Turno(event))
        }
    }

    /// Espera hasta que toque seguir. `true` si pidieron apagar.
    pub fn esperar(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0 }
    }

    /// Dice si hay un fondo encendido, y con `stop` le pide apagarse.
    pub fn otro(stop: bool) -> bool {
        // SAFETY: se cierra lo que se abre.
        unsafe {
            let event = OpenEventW(EVENT_MODIFY_STATE, 0, nombre().as_ptr());
            if event.is_null() {
                return false;
            }
            if stop {
                SetEvent(event);
            }
            CloseHandle(event);
            true
        }
    }
}

/// Si sigue abierto el programa con ese número.
pub fn vivo(pid: u32) -> bool {
    // SAFETY: se cierra lo que se abre.
    unsafe {
        let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        !p.is_null() && {
            let alive = WaitForSingleObject(p, 0) == WAIT_TIMEOUT;
            CloseHandle(p);
            alive
        }
    }
}

/// La hora local según un formato de `strftime`. Lo que no conoce lo deja como está: el formato puede ser de otra persona.
pub fn date(format: &str) -> String {
    let mut now = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut now) };
    fecha(format, &now)
}

fn fecha(format: &str, at: &SYSTEMTIME) -> String {
    let ask = |picture: &str, time: bool| {
        let (picture, mut out) = (ancho(picture), [0u16; 128]);
        // SAFETY: textos terminados en cero, y el tamaño es el del búfer. Sin región, usa la de la persona.
        let n = unsafe {
            if time {
                GetTimeFormatEx(null(), 0, at, picture.as_ptr(), out.as_mut_ptr(), 128)
            } else {
                GetDateFormatEx(null(), 0, at, picture.as_ptr(), out.as_mut_ptr(), 128, null())
            }
        };
        String::from_utf16_lossy(&out[..(n as usize).saturating_sub(1)])
    };
    let mut out = String::new();
    let mut rest = format.chars();
    while let Some(c) = rest.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        // Con `-` va sin el cero de la izquierda.
        let (short, code) = match rest.next() {
            Some('-') => (true, rest.next()),
            c => (false, c),
        };
        let (long, brief, time) = match code {
            Some('A') => ("dddd", "dddd", false),
            Some('a') => ("ddd", "ddd", false),
            Some('B') => ("MMMM", "MMMM", false),
            Some('b') => ("MMM", "MMM", false),
            Some('d') => ("dd", "d", false),
            Some('m') => ("MM", "M", false),
            Some('Y') => ("yyyy", "yyyy", false),
            Some('y') => ("yy", "yy", false),
            Some('H') => ("HH", "H", true),
            Some('I') => ("hh", "h", true),
            Some('M') => ("mm", "m", true),
            Some('S') => ("ss", "s", true),
            Some('p') => ("tt", "tt", true),
            Some('%') => {
                out.push('%');
                continue;
            }
            other => {
                out.push('%');
                out.extend(short.then_some('-').into_iter().chain(other));
                continue;
            }
        };
        out += &ask(if short { brief } else { long }, time);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_hora_con_formatos_de_linux() {
        let at = SYSTEMTIME { wYear: 2026, wMonth: 12, wDayOfWeek: 5, wDay: 5, wHour: 9, wMinute: 7, wSecond: 3, wMilliseconds: 0 };
        assert_eq!(fecha("%H:%M:%S", &at), "09:07:03");
        assert_eq!(fecha("%-d/%m/%Y %-H 100%% %Q %", &at), "5/12/2026 9 100% %Q %");
        assert!(fecha("%A de %B", &at).len() > 8);
    }

    #[test]
    fn mide_el_procesador() {
        let (total, idle) = cpu_times().unwrap();
        assert!(total > idle && idle > 0);
        assert!(vivo(std::process::id()));
    }
}
