//! Cuánto están trabajando el procesador y la gráfica, para hacerse a un lado cuando hacen falta.
use std::{fs, path::PathBuf};
use crate::config::Config;

/// Muestras seguidas para detenerse y para volver: un pico corto no cuenta.
const TO_PAUSE: u8 = 2;
const TO_RESUME: u8 = 3;
/// Para volver tiene que bajar esto del límite; si no, iría y vendría.
const MARGIN: f32 = 10.;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Reason {
    Cpu,
    Gpu,
}

#[derive(Default)]
pub struct Guard {
    pub reason: Option<Reason>,
    streak: u8,
}

impl Guard {
    /// `use_` es el uso en porcentaje; `None` si no se puede medir.
    pub fn step(&mut self, cpu: Option<f32>, gpu: Option<f32>, c: &Config) {
        if !c.pausar_con_carga {
            return *self = Guard::default();
        }
        let margin = if self.reason.is_some() { MARGIN } else { 0. };
        let over = |v: Option<f32>, limit: u32| v.is_some_and(|v| v >= limit as f32 - margin);
        let busy = if over(gpu, c.limite_gpu) {
            Some(Reason::Gpu)
        } else {
            over(cpu, c.limite_cpu).then_some(Reason::Cpu)
        };
        if busy.is_some() == self.reason.is_some() {
            self.streak = 0;
            self.reason = busy;
            return;
        }
        self.streak += 1;
        if self.streak >= if busy.is_some() { TO_PAUSE } else { TO_RESUME } {
            (self.reason, self.streak) = (busy, 0);
        }
    }
}

pub struct Meter {
    /// Tiempo total y desocupado del procesador en la muestra anterior.
    before: Option<(u64, u64)>,
    gpu: Gpu,
}

enum Gpu {
    Nvidia(Nvml),
    /// AMD e Intel lo publican en un archivo.
    File(PathBuf),
    None,
}

impl Meter {
    pub fn new() -> Self {
        let file = || {
            let cards = fs::read_dir("/sys/class/drm").ok()?.flatten();
            cards.map(|c| c.path().join("device/gpu_busy_percent")).find(|p| p.exists())
        };
        let gpu = Nvml::open().map(Gpu::Nvidia).or_else(|| file().map(Gpu::File)).unwrap_or(Gpu::None);
        Meter { before: None, gpu }
    }

    pub fn sample(&mut self) -> (Option<f32>, Option<f32>) {
        #[cfg(unix)]
        let now = fs::read_to_string("/proc/stat").ok().and_then(|s| parse_stat(&s));
        #[cfg(windows)]
        let now = crate::windows::cpu_times();
        let cpu = self.before.zip(now).and_then(|((t0, i0), (t1, i1))| {
            let total = t1.checked_sub(t0).filter(|t| *t > 0)? as f32;
            Some((1. - i1.saturating_sub(i0) as f32 / total).clamp(0., 1.) * 100.)
        });
        self.before = now;
        let gpu = match &self.gpu {
            Gpu::Nvidia(n) => n.usage(),
            Gpu::File(p) => fs::read_to_string(p).ok().and_then(|s| s.trim().parse().ok()),
            Gpu::None => None,
        };
        (cpu, gpu)
    }
}

#[cfg(any(unix, test))]
fn parse_stat(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().next()?.strip_prefix("cpu ")?;
    // user nice system idle iowait irq softirq steal
    let v: Vec<u64> = line.split_whitespace().take(8).map(|n| n.parse().ok()).collect::<Option<_>>()?;
    Some((v.iter().sum(), v.get(3)? + v.get(4)?))
}

/// La biblioteca del controlador de NVIDIA: preguntarle cuesta microsegundos; abrir `nvidia-smi` no.
struct Nvml {
    lib: libloading::Library,
    device: *mut std::ffi::c_void,
}

impl Nvml {
    fn open() -> Option<Self> {
        // SAFETY: firmas de nvml.h; el dispositivo vale mientras la biblioteca siga abierta.
        unsafe {
            let lib = libloading::Library::new(if cfg!(windows) { "nvml.dll" } else { "libnvidia-ml.so.1" }).ok()?;
            let init: libloading::Symbol<unsafe extern "C" fn() -> i32> = lib.get(b"nvmlInit_v2").ok()?;
            let by_index: libloading::Symbol<unsafe extern "C" fn(u32, *mut *mut std::ffi::c_void) -> i32> = lib.get(b"nvmlDeviceGetHandleByIndex_v2").ok()?;
            let mut device = std::ptr::null_mut();
            // shortcut: solo mira la primera gráfica NVIDIA; con varias habría que tomar la más ocupada.
            (init() == 0 && by_index(0, &mut device) == 0).then_some(())?;
            Some(Nvml { lib, device })
        }
    }

    fn usage(&self) -> Option<f32> {
        // nvmlUtilization_t: gpu y memoria, en porcentaje.
        let mut out = [0u32; 2];
        // SAFETY: como en `open`; `out` tiene el tamaño de nvmlUtilization_t.
        unsafe {
            let get: libloading::Symbol<unsafe extern "C" fn(*mut std::ffi::c_void, *mut u32) -> i32> = self.lib.get(b"nvmlDeviceGetUtilizationRates").ok()?;
            (get(self.device, out.as_mut_ptr()) == 0).then_some(out[0] as f32)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_detiene_con_carga_sostenida_y_vuelve_sin_parpadear() {
        let c = Config { limite_cpu: 80, limite_gpu: 70, ..Default::default() };
        let mut g = Guard::default();
        let mut run = |cpu: f32, gpu: Option<f32>| {
            g.step(Some(cpu), gpu, &c);
            g.reason
        };
        assert_eq!([run(95., None), run(20., None), run(95., None)], [None; 3], "un pico corto no cuenta");
        assert_eq!(run(95., None), Some(Reason::Cpu));
        assert_eq!([run(75., None), run(75., None), run(75., None), run(75., None)], [Some(Reason::Cpu); 4], "aún cerca del límite");
        assert_eq!([run(30., None), run(30., None), run(30., None)], [Some(Reason::Cpu), Some(Reason::Cpu), None]);
        assert_eq!([run(10., Some(90.)), run(10., Some(90.))], [None, Some(Reason::Gpu)]);
        g.step(Some(99.), Some(99.), &Config { pausar_con_carga: false, ..c.clone() });
        assert_eq!(g.reason, None);
    }

    #[test]
    fn mide_este_equipo() {
        assert_eq!(parse_stat("cpu  10 0 10 70 10 0 0 0 0 0\ncpu0 1"), Some((100, 80)));
        assert_eq!(parse_stat("nada"), None);
        let mut m = Meter::new();
        m.sample();
        std::thread::sleep(std::time::Duration::from_millis(60));
        let (cpu, gpu) = m.sample();
        assert!((0. ..=100.).contains(&cpu.unwrap()));
        assert!(gpu.is_none_or(|g| (0. ..=100.).contains(&g)));
    }
}
