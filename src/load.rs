//! How busy the processor and the graphics card are, to step aside when they are needed.
use nvml_wrapper::Nvml;
use std::{fs, path::PathBuf};
use crate::{config::Config, platform::{Load, Os}};

/// Samples in a row needed to pause and to resume: a short spike does not count.
const TO_PAUSE: u8 = 2;
const TO_RESUME: u8 = 3;
/// To resume it must drop this far below the limit; otherwise it would flip back and forth.
const MARGIN: f32 = 10.;

/// From this use of the graphics card, whatever is fullscreen is a game: an editor or a video stays far below.
const GAME: f32 = 40.;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Reason {
    Cpu,
    Gpu,
    Game,
}

/// What the system says about the windows that fill a monitor.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Fullscreen {
    Nothing,
    /// A game, a video, an editor: it does not say which.
    Something,
    Game,
}

/// A reason to pause that only comes and goes after several samples in a row.
#[derive(Default)]
struct Steady {
    now: Option<Reason>,
    streak: u8,
}

impl Steady {
    fn step(&mut self, new: Option<Reason>) {
        if new.is_some() != self.now.is_some() {
            self.streak += 1;
            if self.streak < if new.is_some() { TO_PAUSE } else { TO_RESUME } {
                return;
            }
        }
        *self = Steady { now: new, streak: 0 };
    }
}

#[derive(Default)]
pub struct Guard {
    load: Steady,
    game: Steady,
}

impl Guard {
    pub fn reason(&self) -> Option<Reason> {
        self.game.now.or(self.load.now)
    }

    /// `cpu` and `gpu` are the usage in percent; `None` if it cannot be measured.
    pub fn step(&mut self, cpu: Option<f32>, gpu: Option<f32>, full: Fullscreen, c: &Config) {
        let over = |v: f32, limit: f32, s: &Steady| v >= limit - if s.now.is_some() { MARGIN } else { 0. };
        let busy = |v: Option<f32>, limit: u32| v.is_some_and(|v| over(v, limit as f32, &self.load));
        let load = if busy(gpu, c.gpu_limit) { Some(Reason::Gpu) } else { busy(cpu, c.cpu_limit).then_some(Reason::Cpu) };
        // Without a way to measure the card, better to step aside.
        let game = full == Fullscreen::Game || gpu.is_none_or(|v| over(v, GAME, &self.game));
        if c.pause_on_load { self.load.step(load) } else { self.load = Steady::default() }
        if c.pause_in_games && full != Fullscreen::Nothing { self.game.step(game.then_some(Reason::Game)) } else { self.game = Steady::default() }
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
            g.step(Some(cpu), gpu, Fullscreen::Nothing, &c);
            g.reason()
        };
        assert_eq!([run(95., None), run(20., None), run(95., None)], [None; 3], "a short spike does not count");
        assert_eq!(run(95., None), Some(Reason::Cpu));
        assert_eq!([run(75., None), run(75., None), run(75., None), run(75., None)], [Some(Reason::Cpu); 4], "still close to the limit");
        assert_eq!([run(30., None), run(30., None), run(30., None)], [Some(Reason::Cpu), Some(Reason::Cpu), None]);
        assert_eq!([run(10., Some(90.)), run(10., Some(90.))], [None, Some(Reason::Gpu)]);
        g.step(Some(99.), Some(99.), Fullscreen::Nothing, &Config { pause_on_load: false, ..c.clone() });
        assert_eq!(g.reason(), None);
    }

    #[test]
    fn only_a_game_pauses_when_fullscreen() {
        use Fullscreen::*;
        let c = Config::default();
        let last = |full, gpu: Option<f32>, c: &Config| {
            let mut g = Guard::default();
            (0..9).for_each(|_| g.step(Some(20.), gpu, full, c));
            g.reason()
        };
        assert_eq!(last(Something, Some(5.), &c), None, "an editor or a video");
        assert_eq!(last(Something, Some(70.), &c), Some(Reason::Game));
        assert_eq!(last(Something, None, &c), Some(Reason::Game), "it cannot be known");
        assert_eq!(last(Game, Some(3.), &c), Some(Reason::Game), "a light game");
        assert_eq!(last(Nothing, Some(70.), &c), None);
        assert_eq!(last(Game, Some(70.), &Config { pause_in_games: false, ..c.clone() }), None);
        let mut g = Guard::default();
        let mut run = |full, gpu| {
            g.step(Some(20.), Some(gpu), full, &c);
            g.reason().is_some()
        };
        assert_eq!([60., 60., 35., 35., 20., 60., 20., 20., 20.].map(|v| run(Something, v)), [false, true, true, true, true, true, true, true, false], "a loading screen does not wake it");
        assert_eq!([run(Game, 9.), run(Game, 9.), run(Nothing, 9.)], [false, true, false], "leaving the game wakes it at once");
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
