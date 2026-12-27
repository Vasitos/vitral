//! What every monitor shows. A wallpaper on several monitors is loaded once, and one nobody shows is dropped.
use crate::{
    audio::Snapshot,
    config::{Config, wallpaper_dir},
    gfx::{Gfx, View},
    scene::{Paint, Quad, Scene, stamp},
};
use std::{collections::HashMap, fs, path::Path, time::SystemTime};

pub struct Show {
    id: String,
    /// Names of the monitors that have it.
    on: Vec<String>,
    pub scene: Scene,
    pub tex: Vec<glow::Texture>,
    quads: Vec<Quad>,
    /// The ones of the previous frame, to notice when nothing moves.
    before: Vec<Quad>,
    /// Changes every time there is something new to see; no two wallpapers have the same one.
    pub version: u64,
    /// More than one monitor will ask for this frame.
    shared: bool,
    edited: Option<SystemTime>,
}

impl Show {
    pub fn view(&self, [w, h]: [f32; 2]) -> View {
        View::cover(self.scene.size, w, h)
    }

    /// `size` is the monitor's, in pixels.
    pub fn paint(&self, gfx: &mut Gfx, size: [f32; 2], detail: u32, audio: &Snapshot) -> Result<(), String> {
        // Enlarging pixel art would blur it.
        let detail = if self.scene.sharp { 100 } else { detail };
        gfx.frame(size, detail, self.shared.then_some(self.version), |g| g.draw(self.view(size), size[0], size[1], &self.tex, &self.quads, Some((&self.scene, audio))))
    }
}

#[derive(Default)]
pub struct Stage {
    shows: Vec<Show>,
    /// How many versions there have been, among all.
    versions: u64,
    /// The ones that could not be loaded, and when they were last touched: they are tried again after a change.
    broken: HashMap<String, Option<SystemTime>>,
}

/// When anything in the folder was last touched.
fn touched(dir: &Path) -> Option<SystemTime> {
    fs::read_dir(dir).ok()?.flatten().filter_map(|e| stamp(&e.path())).max()
}

impl Stage {
    pub fn on(&self, monitor: &str) -> Option<&Show> {
        self.shows.iter().find(|s| s.on.iter().any(|m| m == monitor))
    }

    pub fn on_mut(&mut self, monitor: &str) -> Option<&mut Show> {
        self.shows.iter_mut().find(|s| s.on.iter().any(|m| m == monitor))
    }

    /// Puts on every monitor what the settings say for this moment. Tells whether something changed.
    /// If a wallpaper is broken its monitors stay as they were; it only fails if one is left with nothing.
    pub fn sync(&mut self, gfx: &mut Gfx, config: &Config, monitors: &[String]) -> Result<bool, String> {
        let mut changed = false;
        let mut plan = Vec::new();
        for m in monitors {
            let now = self.on(m).map(|s| s.id.clone());
            let mut result = Err(String::new());
            // Something is better than a black screen: what was there, or the wallpaper of the other monitors.
            for id in [Some(config.wallpaper_on(m)), now, Some(config.wallpaper.clone())].into_iter().flatten() {
                match self.load(gfx, &id, &mut changed) {
                    Ok(()) => {
                        result = Ok(id);
                        break;
                    }
                    Err(e) => result = Err(e),
                }
            }
            plan.push((m, result?));
        }
        for s in &mut self.shows {
            let on: Vec<String> = plan.iter().filter(|(_, id)| *id == s.id).map(|(m, _)| m.to_string()).collect();
            changed |= on != s.on;
            s.on = on;
        }
        for s in self.shows.extract_if(.., |s| s.on.is_empty()) {
            s.tex.into_iter().for_each(|t| gfx.delete(t));
        }
        if changed {
            gfx.keep_effects(|source| self.shows.iter().any(|s| s.scene.effects.iter().any(|e| e.source == source)));
        }
        Ok(changed)
    }

    /// Loads it if it is new or was edited.
    fn load(&mut self, gfx: &mut Gfx, id: &str, changed: &mut bool) -> Result<(), String> {
        let at = self.shows.iter().position(|s| s.id == id);
        let dir = match wallpaper_dir(id) {
            Ok(dir) => dir,
            // It was deleted while being shown.
            Err(_) if at.is_some() => return Ok(()),
            Err(e) => return self.fail(id, None, e),
        };
        if at.is_some_and(|i| self.shows[i].scene.edited(&dir) == self.shows[i].edited) {
            return Ok(());
        }
        // From before loading: whatever changes meanwhile is handled on the next round.
        let when = touched(&dir);
        if self.broken.get(id).is_some_and(|b| *b == when) {
            return if at.is_some() { Ok(()) } else { Err(tr!("the wallpaper “{0}” has an error", id)) };
        }
        let loaded = Scene::load(&dir).and_then(|mut scene| Ok((scene.edited(&dir), gfx.load(&mut scene)?, scene)));
        let (edited, tex, scene) = match loaded {
            Ok(all) => all,
            Err(e) if at.is_some() => return self.fail(id, when, e).or(Ok(())),
            Err(e) => return self.fail(id, when, e),
        };
        println!("vitral: wallpaper “{}”", scene.name);
        self.broken.remove(id);
        *changed = true;
        match at {
            Some(i) => {
                let old = std::mem::replace(&mut self.shows[i].tex, tex);
                old.into_iter().for_each(|t| gfx.delete(t));
                (self.shows[i].scene, self.shows[i].edited) = (scene, edited);
                // So the next frame counts as new even if everything is in the same place.
                self.shows[i].quads.clear();
            }
            None => self.shows.push(Show { id: id.into(), on: Vec::new(), scene, tex, quads: Vec::new(), before: Vec::new(), version: 0, shared: false, edited }),
        }
        Ok(())
    }

    /// Said once, not every second.
    fn fail(&mut self, id: &str, when: Option<SystemTime>, e: String) -> Result<(), String> {
        if self.broken.insert(id.into(), when) != Some(when) {
            eprintln!("vitral: staying as it was: {e}");
        }
        Err(e)
    }

    /// Moves forward the wallpapers of the monitors that will be drawn.
    pub fn step(&mut self, gfx: &Gfx, drawn: impl Fn(&str) -> bool, dt: f32, audio: &Snapshot, brightness: f32) -> Result<(), String> {
        for s in &mut self.shows {
            let monitors = s.on.iter().filter(|m| drawn(m)).count();
            if monitors == 0 {
                continue;
            }
            s.shared = monitors > 1;
            s.scene.update(dt, audio);
            let mut new = !s.scene.changed.is_empty();
            gfx.refresh(&mut s.scene, &mut s.tex)?;
            std::mem::swap(&mut s.quads, &mut s.before);
            s.quads.clear();
            s.scene.draw(audio, &mut s.quads);
            // With premultiplied alpha, darkening the color is enough.
            for q in &mut s.quads {
                q.color[..3].iter_mut().for_each(|c| *c *= brightness);
            }
            new |= s.quads != s.before || s.quads.iter().any(|q| matches!(q.tex, Paint::Effect(_)) && q.color[3] > 0.);
            if new {
                self.versions += 1;
                s.version = self.versions;
            }
        }
        Ok(())
    }

    /// The mouse is on this monitor, or on none.
    pub fn pointer(&mut self, on: Option<(&str, [f32; 2])>) {
        for s in &mut self.shows {
            s.scene.pointer(on.filter(|(m, _)| s.on.iter().any(|o| o == m)).map(|(_, p)| p));
        }
    }
}
