//! Listens to what the PC is playing (not the microphone) and extracts bands, tempo and beats.
use crate::platform::{Os, Sound};
use std::{
    collections::VecDeque,
    f32::consts::TAU,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

pub const RATE: f32 = 22050.;
pub const HOP: usize = 256;
const HOPS_PER_SEC: f32 = RATE / HOP as f32;
const HISTORY: usize = 512;
pub const BARS: usize = 16;

/// What the scene sees. Bands from 0 to 1, relative to the recent volume.
#[derive(Clone, Copy, Debug)]
pub struct Snapshot {
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub level: f32,
    pub music: bool,
    pub energetic: bool,
    pub bpm: f32,
    /// From low to high, 0 to 1.
    pub bars: [f32; BARS],
    beats: f64,
    at: Instant,
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot { bass: 0., mid: 0., treble: 0., level: 0., music: false, energetic: false, bpm: 120., bars: [0.; BARS], beats: 0., at: Instant::now() }
    }
}

impl Snapshot {
    /// Beats counted so far; the fraction is the position within the beat.
    pub fn beats(&self) -> f64 {
        self.beats + self.at.elapsed().as_secs_f64().min(1.) * self.bpm as f64 / 60.
    }

    /// One pulse per beat: 1 when it lands, fading right away.
    pub fn hit(&self) -> f32 {
        if self.music { (-(self.beats().fract() as f32) * 5.).exp() * self.level.sqrt() } else { 0. }
    }

    /// Made-up values, for `vitral snapshot` and for trying things in the editor.
    pub fn fake(music: bool, energetic: bool, beats: f64) -> Self {
        let v = if music { 0.8 } else { 0. };
        let wave = |i: usize| v * (0.55 + 0.45 * (beats as f32 * (1.9 + i as f32 * 0.13) + i as f32 * 1.7).sin()) * (1. - i as f32 * 0.025);
        Snapshot { bass: v, mid: v, treble: v, level: v, music, energetic, beats, bars: std::array::from_fn(wave), ..Default::default() }
    }

    /// If PipeWire stopped sending data, nothing is playing.
    fn fresh(self) -> Self {
        if self.at.elapsed() < Duration::from_millis(500) {
            return self;
        }
        Snapshot { bass: 0., mid: 0., treble: 0., level: 0., music: false, energetic: false, bars: [0.; BARS], ..self }
    }
}

/// Where each system leaves what it hears.
#[derive(Default)]
pub struct Ear {
    now: Mutex<Snapshot>,
    analyzer: Mutex<Analyzer>,
    stop: AtomicBool,
    interrupt: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Ear {
    pub fn push(&self, hop: &[f32; HOP]) {
        let mut an = self.analyzer.lock().unwrap();
        an.push(hop);
        *self.now.lock().unwrap() = an.snapshot();
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// `f` ends a recording that is waiting for sound. If nobody is listening any more, it runs right away.
    pub fn on_stop(&self, f: impl FnOnce() + Send + 'static) {
        let mut interrupt = self.interrupt.lock().unwrap();
        if self.stopped() { f() } else { *interrupt = Some(Box::new(f)) }
    }
}

/// Listens for as long as it exists; dropping it stops the recording.
pub struct Listener(Arc<Ear>);

impl Drop for Listener {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Relaxed);
        if let Some(f) = self.0.interrupt.lock().unwrap().take() {
            f();
        }
    }
}

impl Listener {
    pub fn start() -> Self {
        let me = Listener(Arc::default());
        let ear = me.0.clone();
        thread::spawn(move || {
            // The same problem is reported once, not on every retry.
            let mut told = String::new();
            while !ear.stopped() {
                *ear.analyzer.lock().unwrap() = Analyzer::default();
                let result = Os::capture(&ear);
                if ear.stopped() {
                    return;
                }
                if let Some(e) = result.err().filter(|e| *e != told) {
                    eprintln!("vitral: audio: {e}");
                    told = e;
                }
                thread::sleep(Duration::from_secs(5));
            }
        });
        me
    }

    pub fn get(&self) -> Snapshot {
        self.0.now.lock().unwrap().fresh()
    }
}

/// Listens only while there is a wallpaper in sight. It waits before stopping: people move windows all the time.
#[derive(Default)]
pub struct Attention {
    listener: Option<Listener>,
    unseen: Option<Instant>,
}

impl Attention {
    /// To be called every couple of seconds at least.
    pub fn update(&mut self, wanted: bool, seen: bool) {
        if !wanted {
            self.listener = None;
        } else if seen {
            self.unseen = None;
            self.listener.get_or_insert_with(Listener::start);
        } else if self.unseen.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(10) {
            self.listener = None;
        }
    }

    pub fn get(&self) -> Snapshot {
        self.listener.as_ref().map(Listener::get).unwrap_or_default()
    }
}

/// Averages samples down to the rate the analysis uses.
pub struct Reducer {
    ratio: f32,
    turn: f32,
    sum: f32,
    count: f32,
    hop: Vec<f32>,
}

impl Reducer {
    pub fn new(rate: f32) -> Self {
        Reducer { ratio: RATE / rate, turn: 0., sum: 0., count: 0., hop: Vec::new() }
    }

    /// `frame` has one value per channel. Returns a chunk when one is complete.
    pub fn push(&mut self, frame: &[f32]) -> Option<[f32; HOP]> {
        self.sum += frame.iter().sum::<f32>() / frame.len().max(1) as f32;
        self.count += 1.;
        self.turn += self.ratio;
        if self.turn < 1. {
            return None;
        }
        self.turn -= 1.;
        self.hop.push(self.sum / self.count);
        (self.sum, self.count) = (0., 0.);
        let full = self.hop.as_slice().try_into().ok()?;
        self.hop.clear();
        Some(full)
    }
}

#[derive(Default)]
struct Band {
    env: f32,
    peak: f32,
    log: f32,
}

impl Band {
    /// Returns how much the band jumped (used to detect beats).
    fn push(&mut self, rms: f32) -> f32 {
        self.env = if rms > self.env { rms } else { self.env + (rms - self.env) * 0.12 };
        self.peak = (self.peak * 0.9985).max(self.env).max(0.004);
        let log = (1. + rms * 500.).ln();
        let rise = (log - self.log).max(0.);
        self.log = log;
        rise
    }

    fn value(&self) -> f32 {
        self.env / self.peak
    }
}

/// Lets through only what is close to one frequency.
#[derive(Default)]
struct Filter {
    k: [f32; 3],
    x: [f32; 2],
    y: [f32; 2],
    band: Band,
}

impl Filter {
    fn new(f: f32) -> Self {
        let w = TAU * f / RATE;
        let alpha = w.sin() / 3.;
        let a = 1. + alpha;
        Filter { k: [alpha / a, 2. * w.cos() / a, (1. - alpha) / a], ..Default::default() }
    }

    fn push(&mut self, hop: &[f32; HOP]) {
        let ([b, a1, a2], mut sum) = (self.k, 0.);
        for &x in hop {
            let y = b * (x - self.x[1]) + a1 * self.y[0] - a2 * self.y[1];
            (self.x, self.y) = ([x, self.x[0]], [y, self.y[0]]);
            sum += y * y;
        }
        // In silence the leftovers get so small that they slow the processor down.
        if sum < 1e-12 {
            self.y = [0.; 2];
        }
        self.band.push((sum / HOP as f32).sqrt());
    }
}

struct Analyzer {
    /// From 50 Hz to 9 kHz, spaced the way people hear them.
    bars: [Filter; BARS],
    lp: [f32; 3],
    bands: [Band; 4],
    onsets: VecDeque<f32>,
    hops: u64,
    last_sound: u64,
    loud: f32,
    loudest: f32,
    punch: f32,
    energetic: bool,
    bpm: f32,
    /// Speed correction to line up with the beat without jumping.
    nudge: f32,
    beats: f64,
}

impl Default for Analyzer {
    fn default() -> Self {
        let bars = std::array::from_fn(|i| Filter::new(50. * 180f32.powf(i as f32 / (BARS - 1) as f32)));
        Analyzer {
            bars,
            lp: [0.; 3],
            bands: Default::default(),
            onsets: VecDeque::new(),
            hops: 0,
            last_sound: 0,
            loud: 0.,
            loudest: 0.,
            punch: 0.,
            energetic: false,
            bpm: 0.,
            nudge: 0.,
            beats: 0.,
        }
    }
}

impl Analyzer {
    fn push(&mut self, hop: &[f32; HOP]) {
        let k = |f: f32| 1. - (-TAU * f / RATE).exp();
        let (kb, km) = (k(150.), k(2000.));
        let mut sum = [0f32; 4];
        for &x in hop {
            self.lp[0] += (x - self.lp[0]) * kb;
            self.lp[1] += (self.lp[0] - self.lp[1]) * kb;
            self.lp[2] += (x - self.lp[2]) * km;
            for (s, v) in sum.iter_mut().zip([self.lp[1], self.lp[2] - self.lp[0], x - self.lp[2], x]) {
                *s += v * v;
            }
        }
        let rms = sum.map(|s| (s / HOP as f32).sqrt());
        let mut rise = [0f32; 4];
        for i in 0..4 {
            rise[i] = self.bands[i].push(rms[i]);
        }
        self.bars.iter_mut().for_each(|b| b.push(hop));
        self.hops += 1;
        if rms[3] > 0.0015 {
            self.last_sound = self.hops;
        }
        self.onsets.push_back(rise[0] + rise[1] * 0.4 + rise[2] * 0.4);
        if self.onsets.len() > HISTORY {
            self.onsets.pop_front();
        }

        // Loud = high for what has been playing, and the rhythm hits too. With hysteresis.
        self.loud += (rms[3] - self.loud) * 0.008;
        self.loudest = (self.loudest * 0.9997).max(self.loud).max(0.004);
        self.punch += (rise[0] - self.punch) * 0.004;
        let (volume, hit) = if self.energetic { (0.45, 0.04) } else { (0.6, 0.06) };
        self.energetic = self.loud / self.loudest > volume && self.punch > hit;

        if self.bpm == 0. {
            self.bpm = 120.;
        }
        self.beats += (self.bpm as f64 / 60. + self.nudge as f64) / HOPS_PER_SEC as f64;
        if self.hops % 43 == 0 && self.onsets.len() >= HISTORY / 2 && self.music() {
            self.track_tempo();
        }
    }

    fn music(&self) -> bool {
        self.last_sound > 0 && self.hops - self.last_sound < (1.5 * HOPS_PER_SEC) as u64
    }

    fn track_tempo(&mut self) {
        let mean = self.onsets.iter().sum::<f32>() / self.onsets.len() as f32;
        let h: Vec<f32> = self.onsets.iter().map(|v| v - mean).collect();
        let at = |p: f32| {
            let i = p as usize;
            h[i] + (h.get(i + 1).unwrap_or(&h[i]) - h[i]) * p.fract()
        };
        let similar = |lag: f32| {
            let from = lag.ceil() as usize;
            if from + 32 > h.len() {
                return 0.;
            }
            (from..h.len()).map(|i| h[i] * at(i as f32 - lag)).sum::<f32>() / (h.len() - from) as f32
        };
        let score = |bpm: f32| {
            let lag = HOPS_PER_SEC * 60. / bpm;
            let prior = (-0.5 * ((bpm / 125.).log2() / 0.6).powi(2)).exp();
            let sticky = if (bpm / self.bpm - 1.).abs() < 0.03 { 1.15 } else { 1. };
            (similar(lag) + 0.6 * similar(lag * 2.) + 0.4 * similar(lag * 4.)) * prior * sticky
        };
        let best = (140..=360).map(|b| b as f32 / 2.).map(|b| (b, score(b))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        if best.1 <= 0. {
            self.nudge = 0.;
            return;
        }
        self.bpm = best.0;

        // How many hops ago the last beat landed.
        let period = HOPS_PER_SEC * 60. / self.bpm;
        let end = (h.len() - 1) as f32;
        let hit = |ago: f32| (0..).map(|k| end - ago - k as f32 * period).take_while(|&p| p >= 0.).map(at).sum::<f32>();
        let ago = (0..period as usize * 2).map(|i| i as f32 / 2.).max_by(|a, b| hit(*a).total_cmp(&hit(*b))).unwrap();
        let error = ago / period - self.beats.fract() as f32;
        self.nudge = (error - error.round()).clamp(-0.25, 0.25);
    }

    fn snapshot(&self) -> Snapshot {
        let music = self.music();
        let v = |i: usize| if music { self.bands[i].value() } else { 0. };
        Snapshot {
            bass: v(0),
            mid: v(1),
            treble: v(2),
            level: v(3),
            music,
            energetic: music && self.energetic,
            bpm: self.bpm,
            bars: std::array::from_fn(|i| if music { self.bars[i].band.value() } else { 0. }),
            beats: self.beats,
            at: Instant::now(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 60 Hz kick on every beat with a soft pad behind it.
    fn play(an: &mut Analyzer, bpm: f32, secs: f32, gain: f32) -> f32 {
        let period = RATE * 60. / bpm;
        let hops = (secs * HOPS_PER_SEC) as usize;
        for h in 0..hops {
            let mut hop = [0f32; HOP];
            for (i, s) in hop.iter_mut().enumerate() {
                let n = (h * HOP + i) as f32;
                let t = (n % period) / RATE;
                *s = gain * ((TAU * 60. * t).sin() * (-t * 18.).exp() * 0.8 + (TAU * 440. * n / RATE).sin() * 0.05);
            }
            an.push(&hop);
        }
        ((hops * HOP) as f32 % period) / period
    }

    #[test]
    fn resampling_keeps_the_tone() {
        // One second of 440 Hz in stereo at 48 kHz.
        let mut r = Reducer::new(48000.);
        let out: Vec<f32> = (0..48000).filter_map(|i| r.push(&[(TAU * 440. * i as f32 / 48000.).sin(); 2])).flatten().collect();
        assert!((out.len() as f32 - RATE).abs() <= HOP as f32, "{}", out.len());
        let ups = out.windows(2).filter(|w| w[0] <= 0. && w[1] > 0.).count() as f32;
        assert!((ups / (out.len() as f32 / RATE) - 440.).abs() < 5., "{ups}");
    }

    #[test]
    fn follows_tempo_and_phase() {
        for bpm in [90., 128., 150.] {
            let mut an = Analyzer::default();
            let phase = play(&mut an, bpm, 14., 0.5);
            assert!((an.bpm - bpm).abs() < 2., "expected {bpm}, got {}", an.bpm);
            let error = an.beats.fract() as f32 - phase;
            let error = (error - error.round()).abs();
            assert!(error < 0.15, "phase off by {error} at {bpm} bpm");
            assert!(an.snapshot().music);
        }
    }

    #[test]
    fn every_tone_lights_its_band() {
        for (f, want) in [(60., 0..3), (700., 6..9), (6000., 13..16)] {
            let mut an = Analyzer::default();
            for h in 0..200 {
                an.push(&std::array::from_fn(|i| (TAU * f * (h * HOP + i) as f32 / RATE).sin() * 0.3));
            }
            let loud: Vec<f32> = an.bars.iter().map(|b| b.band.env).collect();
            let best = (0..BARS).max_by(|&a, &b| loud[a].total_cmp(&loud[b])).unwrap();
            assert!(want.contains(&best), "{f} Hz lit up {best}");
            assert!(an.snapshot().bars.iter().all(|v| (0. ..=1.).contains(v)));
        }
    }

    #[test]
    fn silence_and_drops() {
        let mut an = Analyzer::default();
        play(&mut an, 128., 3., 0.);
        assert!(!an.snapshot().music);
        play(&mut an, 128., 6., 0.6);
        play(&mut an, 128., 8., 0.06);
        assert!(an.snapshot().music && !an.snapshot().energetic, "punch {}", an.punch);
        play(&mut an, 128., 3., 0.);
        assert_eq!(an.snapshot().bass, 0.);
    }

    /// To tune with a song: ffmpeg -i song.mp3 -ac 1 -ar 22050 -f f32le song.raw
    /// VITRAL_AUDIO=song.raw cargo test -- --ignored --nocapture song
    #[test]
    #[ignore = "needs VITRAL_AUDIO"]
    fn song() {
        let raw = std::fs::read(std::env::var("VITRAL_AUDIO").unwrap()).unwrap();
        let mut an = Analyzer::default();
        for (n, buf) in raw.chunks_exact(HOP * 4).enumerate() {
            let hop: Vec<f32> = buf.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
            an.push(hop.as_slice().try_into().unwrap());
            if n % 172 == 171 {
                let s = an.snapshot();
                let secs = n as f32 / HOPS_PER_SEC;
                println!("{secs:5.1}s bpm {:5.1} volume {:.2} punch {:.3} {} bass {:.2} mids {:.2} treble {:.2}", s.bpm, an.loud / an.loudest, an.punch, if s.energetic { "LOUD" } else { "soft" }, s.bass, s.mid, s.treble);
            }
        }
    }
}
