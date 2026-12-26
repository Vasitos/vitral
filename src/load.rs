//! How busy the processor and the graphics card are, to step aside when they are needed.
use nvml_wrapper::Nvml;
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
    last: <Os as Load>::Cpu,
    gpu: Gpu,
}

enum Gpu {
    /// Its library: asking it takes microseconds; starting `nvidia-smi` does not.
    Nvidia(Nvml),
    /// AMD and Intel publish it in a file.
    File(PathBuf),
    None,
}

impl Meter {
    pub fn new() -> Self {
        let nvidia = Nvml::builder().lib_path(Os::NVML.as_ref()).init().ok();
        let gpu = nvidia.map(Gpu::Nvidia).or_else(|| Os::gpu_file().map(Gpu::File)).unwrap_or(Gpu::None);
        Meter { last: Default::default(), gpu }
    }

    pub fn sample(&mut self) -> (Option<f32>, Option<f32>) {
        let gpu = match &self.gpu {
            // shortcut: only looks at the first NVIDIA card; with several, the busiest one should be used.
            Gpu::Nvidia(n) => n.device_by_index(0).and_then(|d| d.utilization_rates()).ok().map(|u| u.gpu as f32),
            Gpu::File(p) => fs::read_to_string(p).ok().and_then(|s| s.trim().parse().ok()),
            Gpu::None => None,
        };
        (Os::cpu(&mut self.last), gpu)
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
        std::thread::sleep(std::time::Duration::from_millis(250));
        let (cpu, gpu) = m.sample();
        assert!((0. ..=100.).contains(&cpu.unwrap()));
        assert!(gpu.is_none_or(|g| (0. ..=100.).contains(&g)));
    }
}
