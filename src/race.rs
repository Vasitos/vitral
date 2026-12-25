//! The `race` layer: random runners overtaking each other, a click cheers them on, and after the finish another race starts.
use crate::{
    asset::{Asset, text_image},
    audio::Snapshot,
    scene::{Paint, Quad},
};
use serde::Deserialize;
use std::{f32::consts::TAU, fs, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Def {
    /// One subfolder per runner, with its name and one strip per pose.
    folder: String,
    /// How many run at once.
    runners: usize,
    /// Height of the feet in the first and the last lane.
    lanes: [f32; 2],
    /// How many pixels one pixel of the drawing takes.
    scale: f32,
    /// The same speed as the ground (`scroll`).
    speed: f32,
    /// Pixels from the start to the finish.
    length: f32,
    start: String,
    finish: String,
    shadow: String,
    dust: String,
    /// What floats above the runner you cheer.
    cheer: String,
    /// Standings board: its image and its corner.
    board: String,
    board_at: [f32; 2],
    /// What it signals to other layers when someone wins.
    emits: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pose {
    Wait,
    Ready,
    Run,
    Sprint,
    Skill,
    Stumble,
    Victory,
    Greeting,
    Tired,
    Crying,
}
/// In the same order as `Pose`.
const FILES: [&str; 10] = ["wait", "ready", "run", "sprint", "skill", "stumble", "victory", "greeting", "tired", "crying"];
/// How they were called until 0.1.0, with `.tira` at the end.
const OLD_FILES: [&str; 10] = ["espera", "lista", "correr", "sprint", "habilidad", "tropiezo", "victoria", "saludo", "cansada", "llanto"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Arrive,
    Count,
    Run,
    Finish,
    Leave,
}

/// Where the start and the finish end up on screen when the camera stops.
const STOP: f32 = 560.;
/// Around where the group runs, and how far away it can get.
const MIDDLE: f32 = 880.;
const RANGE: [f32; 2] = [100., 1720.];
/// How many seconds a cheer lasts, and a stumble.
const BOOST: f32 = 3.;
const FALL: f32 = 1.1;
const COUNT: f32 = 0.9;
const PARTY: f32 = 9.;
const NEVER: f32 = 1e6;
/// Measures of the board.
const ROW: f32 = 36.;

/// How far behind the line each one waits: staggered, so all of them are visible.
fn post(i: usize) -> f32 {
    110. + (i % 3) as f32 * 95.
}

/// A runner from the folder: its texture for each pose and its name.
struct Star {
    name: String,
    poses: [usize; FILES.len()],
    label: usize,
    wins: usize,
}

struct Runner {
    star: usize,
    x: f32,
    /// From -1 to 1: how well it is doing, and how long until that changes.
    form: f32,
    left: f32,
    /// Seconds since the last click and since the last stumble.
    boost: f32,
    fall: f32,
    place: Option<usize>,
    moving: bool,
    /// Its row on the board; it slides when the place changes.
    row: f32,
}

pub struct Race {
    lanes: [f32; 2],
    count: usize,
    scale: f32,
    speed: f32,
    length: f32,
    emits: Option<String>,
    marks: [usize; 2],
    shadow: usize,
    dust: usize,
    cheer: usize,
    board: usize,
    board_at: [f32; 2],
    stars: Vec<Star>,
    /// "1" to "8" for the board, and "3, 2, 1, GO!".
    digits: Vec<usize>,
    calls: Vec<usize>,
    runners: Vec<Runner>,
    phase: Phase,
    clock: f32,
    time: f32,
    stride: f32,
    /// Camera speed, in multiples of `speed`.
    pub pace: f32,
    start: f32,
    goal: f32,
}

impl Race {
    pub fn load(def: Def, dir: &Path, tex: &mut impl FnMut(String) -> Result<usize, String>) -> Result<Self, String> {
        let folder = dir.join(&def.folder);
        let entries = fs::read_dir(&folder).map_err(|e| tr!("{0}: {1}. This wallpaper needs its runners: see the README", folder.display(), e))?;
        let mut names: Vec<_> = entries.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        // Each one's name is written: not too many, and no endless names.
        names.truncate(100);
        if names.is_empty() || def.runners == 0 {
            return Err(tr!("{0}: the race needs at least one runner", folder.display()));
        }
        let mut stars = Vec::new();
        for name in names {
            let mut poses = [0; FILES.len()];
            for ((slot, file), old) in poses.iter_mut().zip(FILES).zip(OLD_FILES) {
                let old = format!("{}/{name}/{old}.tira", def.folder);
                *slot = tex(if dir.join(&old).exists() { old } else { format!("{}/{name}/{file}.strip", def.folder) })?;
            }
            stars.push(Star { name: name.chars().take(40).collect(), poses, label: 0, wins: 0 });
        }
        Ok(Race {
            lanes: def.lanes,
            count: def.runners.min(stars.len()),
            scale: def.scale,
            speed: def.speed,
            length: def.length,
            emits: def.emits,
            marks: [tex(def.start)?, tex(def.finish)?],
            shadow: tex(def.shadow)?,
            dust: tex(def.dust)?,
            cheer: tex(def.cheer)?,
            board: tex(def.board)?,
            board_at: def.board_at,
            stars,
            digits: Vec::new(),
            calls: Vec::new(),
            runners: Vec::new(),
            phase: Phase::Arrive,
            clock: 0.,
            time: 0.,
            stride: 0.,
            pace: 0.,
            start: STOP,
            goal: -NEVER,
        })
    }

    /// Writes the texts only once, as images.
    pub fn write(&mut self, assets: &mut Vec<Asset>) -> Result<(), String> {
        let mut label = |text: &str, size: f32| -> Result<usize, String> {
            assets.push(text_image(text, "Noto Sans", size, 800, 0.2)?);
            Ok(assets.len() - 1)
        };
        for s in &mut self.stars {
            (s.label, s.wins) = (label(&s.name, 22.)?, label(&tr!("{0} wins!", s.name), 76.)?);
        }
        self.digits = (1..=self.count).map(|n| label(&n.to_string(), 22.)).collect::<Result<_, _>>()?;
        self.calls = ["3", "2", "1", tr!("GO!")].iter().map(|t| label(t, 170.)).collect::<Result<_, _>>()?;
        Ok(())
    }

    /// The strip where they run.
    // shortcut: the whole strip takes the mouse (the desktop menu works everywhere else); following each runner would mean changing the zone on every frame.
    pub fn hit(&self) -> [f32; 4] {
        let top = self.lanes[0] - 56. * self.scale;
        [0., top, 1920., self.lanes[1] + 10. - top]
    }

    fn lane(&self, i: usize) -> f32 {
        self.lanes[0] + (self.lanes[1] - self.lanes[0]) * i as f32 / (self.count.max(2) - 1) as f32
    }

    /// The one under the mouse; if they overlap, the one in front.
    fn at(&self, p: [f32; 2]) -> Option<usize> {
        let near = |i: &usize| (self.runners[*i].x - p[0]).abs() < 17. * self.scale && (0. ..54. * self.scale).contains(&(self.lane(*i) - p[1]));
        (0..self.runners.len()).rev().find(near)
    }

    pub fn click(&mut self, p: [f32; 2]) -> bool {
        let Some(i) = self.at(p) else { return false };
        let r = &mut self.runners[i];
        // While a cheer lasts, another click extends it without repeating the skill.
        r.boost = if r.boost < BOOST { r.boost.min(0.6) } else { 0. };
        r.fall = NEVER;
        true
    }

    /// Indexes from first to last place.
    fn standings(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.runners.len()).collect();
        let key = |i: usize| (self.runners[i].place.unwrap_or(usize::MAX), -self.runners[i].x);
        order.sort_by(|&a, &b| key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal));
        order
    }

    fn enter(&mut self, phase: Phase) {
        (self.phase, self.clock) = (phase, 0.);
    }

    /// `road`: how far the scenery moved in this frame; times `speed` it is the ground's pixels.
    pub fn update(&mut self, dt: f32, road: f32, audio: &Snapshot, rand: &mut impl FnMut() -> f32, out: &mut Vec<String>) {
        self.time += dt;
        self.clock += dt;
        self.stride += dt * (0.9 + self.pace);
        self.start -= road * self.speed;
        self.goal -= road * self.speed;
        let brake = |mark: f32| ((mark - STOP) / self.speed * 1.5).clamp(0., 1.2);
        let (want, rate) = match self.phase {
            Phase::Run if audio.energetic => (1.5, 1.5),
            Phase::Run if audio.music => (1.1, 1.5),
            Phase::Run => (0.85, 1.5),
            Phase::Count => (0., 6.),
            Phase::Finish => (brake(self.goal), 6.),
            Phase::Arrive | Phase::Leave => (brake(self.start), 6.),
        };
        self.pace += (want - self.pace) * (dt * rate).min(1.);

        if self.runners.is_empty() {
            self.line_up(rand);
            // The first time they are already lined up at the start.
            self.runners.iter_mut().enumerate().for_each(|(i, r)| r.x = self.start - post(i));
        }
        let last = self.goal - MIDDLE < 5000.;
        for (i, r) in self.runners.iter_mut().enumerate() {
            r.boost = (r.boost + dt).min(NEVER);
            r.fall = (r.fall + dt).min(NEVER);
            let mut go = |target: f32, speed: f32| {
                let step = (target - r.x).clamp(-speed * dt, speed * dt);
                r.x += step;
                (target - r.x).abs() > 1.
            };
            r.moving = match self.phase {
                Phase::Arrive => go(self.start - post(i), 430.),
                Phase::Count => false,
                Phase::Leave => go(NEVER, 430. + 22. * i as f32),
                Phase::Finish if r.place.is_some() => go(STOP + 150. + (self.count - 1 - r.place.unwrap()) as f32 * 1015. / (self.count.max(2) - 1) as f32, 420.),
                Phase::Finish => go(NEVER, 220.),
                Phase::Run => {
                    r.left -= dt;
                    if r.left <= 0. {
                        (r.form, r.left) = (rand() * 2. - 1., 2. + 2.5 * rand());
                        if rand() < 0.02 && !last && self.clock > 5. && r.boost > BOOST {
                            r.fall = 0.;
                        }
                    }
                    let push = if r.fall < FALL { -260. } else if r.boost < BOOST { 130. } else { 0. };
                    let v = r.form * if last { 140. } else { 100. } + push - (r.x - MIDDLE) * 0.12;
                    r.x = (r.x + v * dt).clamp(RANGE[0], RANGE[1]);
                    true
                }
            };
        }
        let mut done = self.runners.iter().filter(|r| r.place.is_some()).count();
        for i in self.standings() {
            let r = &mut self.runners[i];
            if matches!(self.phase, Phase::Run | Phase::Finish) && r.place.is_none() && r.x >= self.goal {
                r.place = Some(done);
                r.fall = NEVER;
                done += 1;
                if done == 1 {
                    out.extend(self.emits.clone());
                    self.enter(Phase::Finish);
                }
            }
        }
        for (rank, i) in self.standings().into_iter().enumerate() {
            let r = &mut self.runners[i];
            r.row += (rank as f32 - r.row) * (dt * 8.).min(1.);
        }
        let still = self.runners.iter().all(|r| !r.moving);
        match self.phase {
            Phase::Arrive if still && self.start - STOP < 3. => self.enter(Phase::Count),
            Phase::Count if self.clock >= COUNT * 3. => {
                self.goal = self.start + self.length;
                self.enter(Phase::Run);
            }
            Phase::Finish if self.clock >= PARTY && still => {
                self.start = STOP + 2800.;
                self.enter(Phase::Leave);
            }
            Phase::Leave if self.runners.iter().all(|r| r.x > 2100.) => {
                self.line_up(rand);
                self.enter(Phase::Arrive);
            }
            _ => {}
        }
    }

    fn line_up(&mut self, rand: &mut impl FnMut() -> f32) {
        let mut bag: Vec<usize> = (0..self.stars.len()).collect();
        self.runners = (0..self.count)
            .map(|i| {
                let star = bag.swap_remove((rand() * bag.len() as f32) as usize % bag.len());
                Runner { star, x: -150. - 90. * rand() - 60. * i as f32, form: 0., left: rand(), boost: NEVER, fall: NEVER, place: None, moving: true, row: i as f32 }
            })
            .collect();
    }

    /// What it does, how far into the animation it is (in loops) and whether it repeats.
    fn pose(&self, i: usize, audio: &Snapshot) -> (Pose, f32) {
        let r = &self.runners[i];
        let own = i as f32 * 0.37;
        let legs = own + if audio.music { (audio.beats() % 4096.) as f32 } else { self.stride };
        let calm = own + self.time;
        if r.fall < FALL {
            return (Pose::Stumble, r.fall / FALL);
        }
        if r.boost < 0.6 && (self.phase != Phase::Finish || r.moving) {
            return (Pose::Skill, r.boost / 0.6);
        }
        if r.moving {
            let rush = self.phase == Phase::Run && (r.boost < BOOST || audio.energetic || (self.goal - MIDDLE < 5000. && r.form > 0.3));
            return (if rush { Pose::Sprint } else { Pose::Run }, legs);
        }
        match (self.phase, r.place) {
            (Phase::Finish, Some(0)) => (Pose::Victory, calm * 1.8),
            (Phase::Finish, Some(1 | 2)) => (Pose::Greeting, calm * 1.5),
            (Phase::Finish, Some(n)) if n == self.count - 1 => (Pose::Crying, calm),
            (Phase::Finish, _) => (Pose::Tired, calm * 1.3),
            (Phase::Count, _) => (Pose::Ready, calm * 1.2),
            _ => (Pose::Wait, calm),
        }
    }

    pub fn draw(&self, assets: &[Asset], audio: &Snapshot, pointer: Option<[f32; 2]>, out: &mut Vec<Quad>) {
        let quad = |tex: usize, center: [f32; 2], k: f32, color: [f32; 4]| {
            let [w, h] = assets[tex].canvas.map(|v| v as f32 * k / 2.);
            // Whole pixels: that way pixel art does not shake.
            Quad { tex: Paint::Image(tex), layer: 0, center: [(center[0] - w).round() + w, (center[1] - h).round() + h], half: [w, h], rot: 0., mirror: false, color, add: false }
        };
        let k = self.scale;
        for (tex, x) in self.marks.into_iter().zip([self.start, self.goal]) {
            let [w, h] = assets[tex].canvas.map(|v| v as f32 * k);
            if x > -w && x < 1920. + w {
                out.push(quad(tex, [x, self.lanes[1] + 6. * k - h / 2.], k, [1.; 4]));
            }
        }
        let order = self.standings();
        let over = pointer.and_then(|p| self.at(p));
        for (i, r) in self.runners.iter().enumerate() {
            let feet = self.lane(i);
            out.push(quad(self.shadow, [r.x, feet - k], k, [1., 1., 1., 0.35]));
            if r.moving {
                for n in 0..3 {
                    let t = (self.stride * 1.4 + n as f32 / 3. + i as f32 * 0.21).fract();
                    let x = r.x - 10. * k - t * 130. * (0.4 + self.pace);
                    out.push(quad(self.dust, [x, feet - k - t * 6. * k], k * (0.5 + t), [1., 1., 1., (1. - t) * 0.55]));
                }
            }
            let (pose, t) = self.pose(i, audio);
            let tex = self.stars[r.star].poses[pose as usize];
            let frames = assets[tex].layers;
            let mut q = quad(tex, [r.x, feet - 32. * k], k, [1.; 4]);
            q.layer = (t.fract() * frames as f32) as u32 % frames;
            out.push(q);
        }
        // On top of all of them: the cheer and the names.
        for (i, r) in self.runners.iter().enumerate() {
            let head = self.lane(i) - 52. * k;
            if r.boost < BOOST {
                for n in 0..3 {
                    let t = (r.boost * 0.9 + n as f32 / 3.).fract();
                    let x = r.x + ((n as f32 + t) * TAU / 3.).sin() * 12. * k;
                    out.push(quad(self.cheer, [x, head + 6. * k - t * 16. * k], k, [1., 1., 1., (1. - t).min(0.5) * 2.]));
                }
            }
            let leads = self.phase == Phase::Run && order.first() == Some(&i) && self.clock > 3.;
            if leads || over == Some(i) || r.boost < BOOST {
                out.push(quad(self.stars[r.star].label, [r.x, head], 1., if leads { GOLD } else { [1.; 4] }));
            }
        }
        let [bx, by] = self.board_at;
        let [bw, bh] = assets[self.board].canvas.map(|v| v as f32 * k);
        out.push(quad(self.board, [bx + bw / 2., by + bh / 2.], k, [1.; 4]));
        let line = |row: f32| by + 13. * k + ROW * (row + 0.5);
        for (n, &tex) in self.digits.iter().enumerate() {
            out.push(quad(tex, [bx + 9. * k, line(n as f32)], 1., if n == 0 { GOLD } else { [1.; 4] }));
        }
        for r in &self.runners {
            let tex = self.stars[r.star].label;
            let w = assets[tex].canvas[0] as f32;
            let color = if r.boost < BOOST { [1., 0.65, 0.85, 1.] } else if r.row < 0.5 { GOLD } else { [1.; 4] };
            out.push(quad(tex, [bx + 15. * k + w / 2., line(r.row)], 1., color));
        }
        // A banner that pops in and settles.
        let pop = |tex: usize, t: f32, y: f32, alpha: f32| quad(tex, [960., y], 1. + 0.5 * (-t * 9.).exp(), [1., 1., 1., alpha]);
        let n = (self.clock / COUNT) as usize;
        match self.phase {
            Phase::Count => out.push(pop(self.calls[n.min(2)], self.clock % COUNT, 380., 1.)),
            Phase::Run if n == 0 => out.push(pop(self.calls[3], self.clock, 380., ((COUNT - self.clock) * 4.).min(1.))),
            Phase::Finish => {
                if let Some(&w) = order.first() {
                    out.push(pop(self.stars[self.runners[w].star].wins, self.clock, 330., 1.));
                }
            }
            _ => {}
        }
    }
}

const GOLD: [f32; 4] = [1., 0.86, 0.35, 1.];

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1. / 30.;

    struct Track {
        race: Race,
        assets: Vec<Asset>,
        rng: u32,
        wins: usize,
    }

    impl Track {
        fn new(seed: u32) -> Self {
            let dir = std::env::temp_dir().join(format!("vitral-race-{}-{seed}", std::process::id()));
            for n in 0..10 {
                fs::create_dir_all(dir.join(format!("runners/Number {n}"))).unwrap();
            }
            let def = r#"
                folder = "runners"
                runners = 8
                lanes = [700, 1000]
                scale = 4
                speed = 700
                length = 12000
                start = "a"
                finish = "a"
                shadow = "a"
                dust = "a"
                cheer = "a"
                board = "a"
                board_at = [0, 0]
                emits = "meta"
            "#;
            let race = Race::load(toml::from_str(def).unwrap(), &dir, &mut |_| Ok(0)).unwrap();
            fs::remove_dir_all(&dir).unwrap();
            Track { race, assets: vec![Asset::rgba(8, 8, vec![255; 256])], rng: seed, wins: 0 }
        }

        fn step(&mut self) {
            let (mut out, road, rng) = (Vec::new(), self.race.pace * DT, &mut self.rng);
            let mut rand = || {
                *rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (*rng >> 8) as f32 / (1 << 24) as f32
            };
            self.race.update(DT, road, &Snapshot::fake(false, false, 0.), &mut rand, &mut out);
            self.wins += out.len();
        }

        fn until(&mut self, phase: Phase) {
            let steps = (0..30 * 90).take_while(|_| {
                self.step();
                self.race.phase != phase
            });
            assert!(steps.count() < 30 * 90, "never reached {phase:?}");
        }
    }

    #[test]
    fn every_race_ends_and_another_starts() {
        for seed in 1..=12 {
            let mut t = Track::new(seed);
            for round in 1..=3 {
                t.until(Phase::Run);
                let mut stars: Vec<_> = t.race.runners.iter().map(|r| r.star).collect();
                stars.sort();
                stars.dedup();
                assert_eq!(stars.len(), 8, "nobody is repeated");
                assert!((t.race.start - STOP).abs() < 3.);
                while t.race.phase == Phase::Run {
                    t.step();
                    assert!(t.race.runners.iter().all(|r| (0. ..=1920.).contains(&r.x)), "all on screen");
                }
                assert_eq!(t.wins, round, "signals only once");
                t.until(Phase::Leave);
                let mut places: Vec<_> = t.race.runners.iter().map(|r| r.place.unwrap()).collect();
                places.sort();
                assert_eq!(places, (0..8).collect::<Vec<_>>());
                assert!((t.race.goal - STOP).abs() < 5., "the camera stops at the finish: {}", t.race.goal);
            }
        }
    }

    #[test]
    fn cheering_a_runner_helps_it_win() {
        let favourite_wins = |cheer: bool| {
            (1..=40).filter(move |&seed| {
                let mut t = Track::new(seed * 7919);
                t.until(Phase::Run);
                while t.race.phase == Phase::Run {
                    let r = &t.race.runners[7];
                    if cheer && r.boost > 1. {
                        // It goes in the front lane: nobody covers it.
                        let p = [r.x, t.race.lane(7) - 50.];
                        assert!(t.race.click(p));
                        assert!(t.race.runners[7].boost < BOOST);
                    }
                    t.step();
                }
                t.race.runners[7].place == Some(0)
            })
        };
        let (alone, helped) = (favourite_wins(false).count(), favourite_wins(true).count());
        assert!(alone < 15 && helped >= 36, "alone {alone}, cheered {helped} of 40");
    }

    #[test]
    fn clicking_the_grass_cheers_nobody() {
        let mut t = Track::new(3);
        t.until(Phase::Count);
        assert!(!t.race.click([1800., 900.]));
        assert!(t.race.runners.iter().all(|r| r.boost >= NEVER));
        // Without texts the board cannot be drawn; with them, every number must stay valid.
        let mut assets = std::mem::take(&mut t.assets);
        t.race.write(&mut assets).unwrap();
        for _ in 0..30 * 40 {
            t.step();
            let mut out = Vec::new();
            t.race.draw(&assets, &Snapshot::fake(true, true, 3.), Some([800., 900.]), &mut out);
            assert!(out.iter().all(|q| matches!(q.tex, Paint::Image(t) if q.layer < assets[t].layers) && q.center.iter().chain(&q.half).all(|v| v.is_finite())));
        }
    }
}
