//! Escucha lo que suena en el PC (no el micrófono) y saca bandas, tempo y golpes.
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

const RATE: f32 = 22050.;
const HOP: usize = 256;
const HOPS_PER_SEC: f32 = RATE / HOP as f32;
const HISTORY: usize = 512;
pub const BARS: usize = 16;

/// Lo que ve la escena. Bandas de 0 a 1, relativas al volumen reciente.
#[derive(Clone, Copy, Debug)]
pub struct Snapshot {
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub level: f32,
    pub music: bool,
    pub energetic: bool,
    pub bpm: f32,
    /// De grave a aguda, de 0 a 1.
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
    /// Golpes contados hasta ahora; la parte decimal es la posición dentro del golpe.
    pub fn beats(&self) -> f64 {
        self.beats + self.at.elapsed().as_secs_f64().min(1.) * self.bpm as f64 / 60.
    }

    /// Un pulso por golpe: 1 al caer, y se apaga enseguida.
    pub fn hit(&self) -> f32 {
        if self.music { (-(self.beats().fract() as f32) * 5.).exp() * self.level.sqrt() } else { 0. }
    }

    /// Valores inventados, para `vitral foto` y para probar en el editor.
    pub fn fake(music: bool, energetic: bool, beats: f64) -> Self {
        let v = if music { 0.8 } else { 0. };
        let wave = |i: usize| v * (0.55 + 0.45 * (beats as f32 * (1.9 + i as f32 * 0.13) + i as f32 * 1.7).sin()) * (1. - i as f32 * 0.025);
        Snapshot { bass: v, mid: v, treble: v, level: v, music, energetic, beats, bars: std::array::from_fn(wave), ..Default::default() }
    }

    /// Si PipeWire dejó de mandar datos no hay nada sonando.
    fn fresh(self) -> Self {
        if self.at.elapsed() < Duration::from_millis(500) {
            return self;
        }
        Snapshot { bass: 0., mid: 0., treble: 0., level: 0., music: false, energetic: false, bars: [0.; BARS], ..self }
    }
}

#[derive(Default)]
struct Shared {
    now: Mutex<Snapshot>,
    #[cfg(unix)]
    child: Mutex<Option<std::process::Child>>,
    stop: AtomicBool,
}

/// Escucha mientras exista; al soltarlo deja de grabar.
pub struct Listener(Arc<Shared>);

impl Drop for Listener {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Relaxed);
        #[cfg(unix)]
        if let Some(child) = &mut *self.0.child.lock().unwrap() {
            let _ = child.kill();
        }
    }
}

impl Listener {
    pub fn start() -> Self {
        let me = Listener(Arc::default());
        let shared = me.0.clone();
        thread::spawn(move || {
            // Un mismo problema se cuenta una vez, no en cada intento.
            let mut told = String::new();
            while !shared.stop.load(Ordering::Relaxed) {
                let result = capture(&shared);
                if shared.stop.load(Ordering::Relaxed) {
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

/// Junta muestras hasta la frecuencia que usa el análisis.
#[cfg(any(windows, test))]
struct Reducer {
    ratio: f32,
    turn: f32,
    sum: f32,
    count: f32,
    hop: Vec<f32>,
}

#[cfg(any(windows, test))]
impl Reducer {
    fn new(rate: f32) -> Self {
        Reducer { ratio: RATE / rate, turn: 0., sum: 0., count: 0., hop: Vec::new() }
    }

    /// `frame` trae un valor por canal. Devuelve un tramo cuando se completa.
    fn push(&mut self, frame: &[f32]) -> Option<[f32; HOP]> {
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

/// En Windows, grabar de una salida de sonido entrega lo que suena en ella.
#[cfg(windows)]
fn capture(shared: &Arc<Shared>) -> Result<(), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let find = || cpal::default_host().default_output_device().ok_or("no hay salida de sonido".to_string());
    let id = |d: &cpal::Device| d.id().map(|i| i.to_string()).unwrap_or_default();
    let device = find()?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let channels = config.channels().max(1) as usize;
    let (mut an, mut reducer) = (Analyzer::default(), Reducer::new(config.sample_rate() as f32));
    let (tx, broken) = std::sync::mpsc::channel();
    let to = shared.clone();
    let hear = move |data: &[f32], _: &cpal::InputCallbackInfo| {
        for hop in data.chunks_exact(channels).filter_map(|f| reducer.push(f)) {
            an.push(&hop);
            *to.now.lock().unwrap() = an.snapshot();
        }
    };
    let fail = move |e: cpal::Error| drop(tx.send(e.to_string()));
    let stream = device.build_input_stream(config.config(), hear, fail, None).map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    while !shared.stop.load(Ordering::Relaxed) {
        if let Ok(e) = broken.recv_timeout(Duration::from_secs(2)) {
            return Err(e);
        }
        // Cambió la salida, por ejemplo al conectar unos audífonos.
        if find().is_ok_and(|now| id(&now) != id(&device)) {
            return Ok(());
        }
    }
    Ok(())
}

#[cfg(unix)]
fn capture(shared: &Shared) -> Result<(), String> {
    use rustix::process::{Signal, set_parent_process_death_signal};
    use std::{
        io::Read,
        os::unix::process::CommandExt,
        process::{Child, Command, Stdio},
    };
    // node.passive deja que la tarjeta de sonido se duerma cuando nadie más la usa.
    let props = "{ stream.capture.sink=true node.passive=true node.name=vitral media.name=vitral }";
    let mut record = Command::new("pw-record");
    // Que no quede grabando si vitral se cierra de golpe.
    unsafe { record.pre_exec(|| Ok(set_parent_process_death_signal(Some(Signal::TERM))?)) };
    let mut child = record
        .args(["-P", props, "--raw", "--format=f32", "--rate=22050", "--channels=1", "--latency=20ms", "-"])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("pw-record: {e}"))?;
    let mut out = child.stdout.take().unwrap();
    *shared.child.lock().unwrap() = Some(child);
    if shared.stop.load(Ordering::Relaxed) {
        // Se soltó justo mientras arrancaba.
        shared.child.lock().unwrap().as_mut().map(Child::kill);
    }
    let mut an = Analyzer::default();
    let mut buf = [0u8; HOP * 4];
    while out.read_exact(&mut buf).is_ok() {
        let mut hop = [0f32; HOP];
        for (s, b) in hop.iter_mut().zip(buf.chunks_exact(4)) {
            *s = f32::from_le_bytes(b.try_into().unwrap());
        }
        an.push(&hop);
        *shared.now.lock().unwrap() = an.snapshot();
    }
    let mut child = shared.child.lock().unwrap().take().unwrap();
    let _ = child.kill();
    Err(format!("pw-record terminó ({:?}), reintento en 5 s", child.wait()))
}

#[derive(Default)]
struct Band {
    env: f32,
    peak: f32,
    log: f32,
}

impl Band {
    /// Devuelve cuánto subió de golpe la banda (para detectar los golpes).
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

/// Deja pasar solo lo que está cerca de una frecuencia.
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
        // En silencio los restos se vuelven tan chicos que frenan al procesador.
        if sum < 1e-12 {
            self.y = [0.; 2];
        }
        self.band.push((sum / HOP as f32).sqrt());
    }
}

struct Analyzer {
    /// De 50 Hz a 9 kHz, repartidas como las oye la gente.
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
    /// Corrección de velocidad para alinearse con el golpe sin dar saltos.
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

        // Fuerte = suena alto para lo que viene sonando y además el ritmo pega. Con histéresis.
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

        // Hace cuántos saltos cayó el último golpe.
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

    /// Bombo de 60 Hz en cada golpe con un colchón suave de fondo.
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
    fn baja_la_frecuencia_sin_perder_el_tono() {
        // Un segundo de 440 Hz en estéreo a 48 kHz.
        let mut r = Reducer::new(48000.);
        let out: Vec<f32> = (0..48000).filter_map(|i| r.push(&[(TAU * 440. * i as f32 / 48000.).sin(); 2])).flatten().collect();
        assert!((out.len() as f32 - RATE).abs() <= HOP as f32, "{}", out.len());
        let ups = out.windows(2).filter(|w| w[0] <= 0. && w[1] > 0.).count() as f32;
        assert!((ups / (out.len() as f32 / RATE) - 440.).abs() < 5., "{ups}");
    }

    #[test]
    fn sigue_el_tempo_y_la_fase() {
        for bpm in [90., 128., 150.] {
            let mut an = Analyzer::default();
            let phase = play(&mut an, bpm, 14., 0.5);
            assert!((an.bpm - bpm).abs() < 2., "esperaba {bpm}, salió {}", an.bpm);
            let error = an.beats.fract() as f32 - phase;
            let error = (error - error.round()).abs();
            assert!(error < 0.15, "fase corrida {error} a {bpm} bpm");
            assert!(an.snapshot().music);
        }
    }

    #[test]
    fn cada_tono_enciende_su_banda() {
        for (f, want) in [(60., 0..3), (700., 6..9), (6000., 13..16)] {
            let mut an = Analyzer::default();
            for h in 0..200 {
                an.push(&std::array::from_fn(|i| (TAU * f * (h * HOP + i) as f32 / RATE).sin() * 0.3));
            }
            let loud: Vec<f32> = an.bars.iter().map(|b| b.band.env).collect();
            let best = (0..BARS).max_by(|&a, &b| loud[a].total_cmp(&loud[b])).unwrap();
            assert!(want.contains(&best), "{f} Hz encendió la {best}");
            assert!(an.snapshot().bars.iter().all(|v| (0. ..=1.).contains(v)));
        }
    }

    #[test]
    fn silencio_y_bajones() {
        let mut an = Analyzer::default();
        play(&mut an, 128., 3., 0.);
        assert!(!an.snapshot().music);
        play(&mut an, 128., 6., 0.6);
        play(&mut an, 128., 8., 0.06);
        assert!(an.snapshot().music && !an.snapshot().energetic, "pegada {}", an.punch);
        play(&mut an, 128., 3., 0.);
        assert_eq!(an.snapshot().bass, 0.);
    }

    /// Para afinar con una canción: ffmpeg -i tema.mp3 -ac 1 -ar 22050 -f f32le tema.raw
    /// VITRAL_AUDIO=tema.raw cargo test -- --ignored --nocapture cancion
    #[test]
    #[ignore = "necesita VITRAL_AUDIO"]
    fn cancion() {
        let raw = std::fs::read(std::env::var("VITRAL_AUDIO").unwrap()).unwrap();
        let mut an = Analyzer::default();
        for (n, buf) in raw.chunks_exact(HOP * 4).enumerate() {
            let hop: Vec<f32> = buf.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
            an.push(hop.as_slice().try_into().unwrap());
            if n % 172 == 171 {
                let s = an.snapshot();
                let secs = n as f32 / HOPS_PER_SEC;
                println!("{secs:5.1}s bpm {:5.1} volumen {:.2} pegada {:.3} {} graves {:.2} medios {:.2} agudos {:.2}", s.bpm, an.loud / an.loudest, an.punch, if s.energetic { "FUERTE" } else { "suave " }, s.bass, s.mid, s.treble);
            }
        }
    }
}
