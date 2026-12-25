//! How busy the processor and the graphics card are, to step aside when they are needed.
use std::{fs, path::PathBuf};
use crate::{config::Config, platform::{Load, Os}};

/// Samples in a row needed to pause and to resume: a short spike does not count.
const TO_PAUSE: u8 = 2;
const TO_RESUME: u8 = 3;
/// To resume it must drop this far below the limit; otherwise it would flip back and forth.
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
    /// `use_` is the usage in percent; `None` if it cannot be measured.
    pub fn step(&mut self, cpu: Option<f32>, gpu: Option<f32>, c: &Config) {
        if !c.pause_on_load {
            return *self = Guard::default();
        }
        let margin = if self.reason.is_some() { MARGIN } else { 0. };
        let over = |v: Option<f32>, limit: u32| v.is_some_and(|v| v >= limit as f32 - margin);
        let busy = if over(gpu, c.gpu_limit) {
            Some(Reason::Gpu)
        } else {
            over(cpu, c.cpu_limit).then_some(Reason::Cpu)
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
    /// Total and idle processor time in the previous sample.
    before: Option<(u64, u64)>,
    gpu: Gpu,
}

enum Gpu {
    Nvidia(Nvml),
    /// AMD and Intel publish it in a file.
    File(PathBuf),
    None,
}

impl Meter {
    pub fn new() -> Self {
        let gpu = Nvml::open().map(Gpu::Nvidia).or_else(|| Os::gpu_file().map(Gpu::File)).unwrap_or(Gpu::None);
        Meter { before: None, gpu }
    }

    pub fn sample(&mut self) -> (Option<f32>, Option<f32>) {
        let now = Os::cpu_times();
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

/// The NVIDIA driver library: asking it takes microseconds; starting `nvidia-smi` does not.
struct Nvml {
    lib: libloading::Library,
    device: *mut std::ffi::c_void,
}

impl Nvml {
    fn open() -> Option<Self> {
        // SAFETY: signatures from nvml.h; the device is valid while the library stays open.
        unsafe {
            let lib = libloading::Library::new(Os::NVML).ok()?;
            let init: libloading::Symbol<unsafe extern "C" fn() -> i32> = lib.get(b"nvmlInit_v2").ok()?;
            let by_index: libloading::Symbol<unsafe extern "C" fn(u32, *mut *mut std::ffi::c_void) -> i32> = lib.get(b"nvmlDeviceGetHandleByIndex_v2").ok()?;
            let mut device = std::ptr::null_mut();
            // shortcut: only looks at the first NVIDIA card; with several, the busiest one should be used.
            (init() == 0 && by_index(0, &mut device) == 0).then_some(())?;
            Some(Nvml { lib, device })
        }
    }

    fn usage(&self) -> Option<f32> {
        // nvmlUtilization_t: gpu and memory, in percent.
        let mut out = [0u32; 2];
        // SAFETY: as in `open`; `out` has the size of nvmlUtilization_t.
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
    fn pauses_under_sustained_load_and_returns_without_flicker() {
        let c = Config { cpu_limit: 80, gpu_limit: 70, ..Default::default() };
        let mut g = Guard::default();
        let mut run = |cpu: f32, gpu: Option<f32>| {
            g.step(Some(cpu), gpu, &c);
            g.reason
        };
        assert_eq!([run(95., None), run(20., None), run(95., None)], [None; 3], "a short spike does not count");
        assert_eq!(run(95., None), Some(Reason::Cpu));
        assert_eq!([run(75., None), run(75., None), run(75., None), run(75., None)], [Some(Reason::Cpu); 4], "still close to the limit");
        assert_eq!([run(30., None), run(30., None), run(30., None)], [Some(Reason::Cpu), Some(Reason::Cpu), None]);
        assert_eq!([run(10., Some(90.)), run(10., Some(90.))], [None, Some(Reason::Gpu)]);
        g.step(Some(99.), Some(99.), &Config { pause_on_load: false, ..c.clone() });
        assert_eq!(g.reason, None);
    }

    #[test]
    fn measures_this_computer() {
        let mut m = Meter::new();
        m.sample();
        std::thread::sleep(std::time::Duration::from_millis(60));
        let (cpu, gpu) = m.sample();
        assert!((0. ..=100.).contains(&cpu.unwrap()));
        assert!(gpu.is_none_or(|g| (0. ..=100.).contains(&g)));
    }
}
