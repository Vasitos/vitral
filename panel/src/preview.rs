//! The preview: the same engine that draws the desktop, inside the panel's window.
use crate::document::State;
use eframe::{egui, egui_glow, glow};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Instant, SystemTime},
};
use vitral::{
    asset::Asset,
    audio::{Listener, Snapshot},
    gfx::{Gfx, View},
    scene::{Action, Scene, Source, read},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sound {
    Silence,
    Music,
    Party,
    Real,
}

/// An image already read: its size and, once it is on the graphics card, its texture.
struct Stored {
    modified: Option<SystemTime>,
    info: Asset,
    tex: Option<glow::Texture>,
}

#[derive(Default)]
struct Inner {
    gfx: Option<Gfx>,
    scene: Option<Scene>,
    dir: PathBuf,
    /// By file, to avoid reading and uploading everything again on every change.
    cache: HashMap<String, Stored>,
    sharp: bool,
    /// One per scene image; from `scene.files.len()` on they are texts.
    tex: Vec<glow::Texture>,
    own_count: usize,
    leftover: Vec<glow::Texture>,
    fresh: bool,
    error: Option<String>,
    audio: Snapshot,
}

struct Cached<'a> {
    dir: &'a Path,
    codes: &'a BTreeMap<String, String>,
    cache: &'a mut HashMap<String, Stored>,
    leftover: &'a mut Vec<glow::Texture>,
}

impl Source for Cached<'_> {
    fn asset(&mut self, name: &str) -> Result<Asset, String> {
        let file = self.dir.join(name);
        let modified = fs::metadata(&file).and_then(|m| m.modified()).ok();
        if let Some(g) = self.cache.get(name).filter(|g| g.modified == modified && g.tex.is_some()) {
            return Ok(g.info.clone());
        }
        let full = Asset::load(&file)?;
        let info = Asset { data: Vec::new(), frames: full.frames.clone(), video: full.video.clone(), ..full };
        let old = self.cache.insert(name.into(), Stored { modified, info, tex: None });
        self.leftover.extend(old.and_then(|g| g.tex));
        Ok(full)
    }

    fn code(&mut self, name: &str) -> Result<String, String> {
        self.codes.get(name).map_or_else(|| read(&self.dir.join(name)), |c| Ok(c.clone()))
    }
}

impl Inner {
    fn load(&mut self, e: &State, dir: &Path) {
        let sharp = e.table.get("pixelated").and_then(|v| v.as_bool()) == Some(true);
        if self.dir != dir || self.sharp != sharp {
            // When a draft is saved its folder changes name.
            self.leftover.extend(self.cache.drain().filter_map(|(_, g)| g.tex));
            (self.dir, self.sharp) = (dir.into(), sharp);
        }
        let mut from = Cached { dir, codes: &e.codes, cache: &mut self.cache, leftover: &mut self.leftover };
        match Scene::build(e.table.clone(), dir, &mut from) {
            Ok(mut scene) => {
                if let Some(old) = self.scene.take() {
                    scene.adopt(old);
                }
                (self.scene, self.fresh, self.error) = (Some(scene), true, None);
            }
            // The last good version stays visible.
            Err(e) => self.error = Some(e),
        }
    }

    /// Only called with the OpenGL context ready.
    fn draw(&mut self, gl: &Arc<glow::Context>, w: f32, h: f32) -> Result<(), String> {
        if self.gfx.is_none() {
            self.gfx = Some(Gfx::new(gl.clone())?);
        }
        let gfx = self.gfx.as_mut().unwrap();
        let Some(scene) = &mut self.scene else {
            self.leftover.drain(..).chain(self.tex.drain(..).skip(self.own_count)).for_each(|t| gfx.delete(t));
            return gfx.prepare(&[]);
        };
        let mut result = Ok(());
        if std::mem::take(&mut self.fresh) {
            self.leftover.extend(self.tex.drain(..).skip(self.own_count));
            let files = &scene.files;
            let old: Vec<String> = self.cache.keys().filter(|k| !files.contains(k)).cloned().collect();
            self.leftover.extend(old.iter().filter_map(|k| self.cache.remove(k)?.tex));
            result = gfx.prepare(&scene.effects);
            self.own_count = files.len();
            for (i, a) in scene.assets.iter_mut().enumerate() {
                let saved = files.get(i).and_then(|f| self.cache.get_mut(f));
                let tex = match saved.as_ref().and_then(|g| g.tex) {
                    Some(t) => t,
                    None => gfx.upload(a, scene.sharp)?,
                };
                saved.map(|g| g.tex = Some(tex));
                a.data = Vec::new();
                self.tex.push(tex);
            }
            scene.changed.clear();
        }
        self.leftover.drain(..).for_each(|t| gfx.delete(t));
        // If an image did not fit on the card there is nothing to draw with; the error was already shown.
        if self.tex.len() != scene.assets.len() {
            return result;
        }
        gfx.refresh(scene, &mut self.tex)?;
        let mut quads = Vec::new();
        scene.draw(&self.audio, &mut quads);
        gfx.draw(View::cover(scene.size, w, h), w, h, &self.tex, &quads, Some((scene, &self.audio)));
        result
    }
}

pub struct Preview {
    inner: Arc<Mutex<Inner>>,
    built: Option<State>,
    pub sound: Sound,
    listener: Option<Listener>,
    before: Instant,
    beats: f64,
}

impl Default for Preview {
    fn default() -> Self {
        Preview { inner: Arc::default(), built: None, sound: Sound::Silence, listener: None, before: Instant::now(), beats: 0. }
    }
}

impl Preview {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Rebuilds the scene if the document changed.
    pub fn show(&mut self, e: &State, dir: &Path) {
        let moved = self.inner().dir != dir;
        if moved || self.built.as_ref() != Some(e) {
            self.inner().load(e, dir);
            self.built = Some(e.clone());
        }
    }

    pub fn up_to_date(&self, e: &State) -> bool {
        self.built.as_ref() == Some(e)
    }

    pub fn error(&self) -> Option<String> {
        self.inner().error.clone()
    }

    pub fn bounds(&self, layer: usize) -> Option<[f32; 4]> {
        self.inner().scene.as_ref()?.bounds(layer)
    }

    pub fn mouse(&self, p: Option<[f32; 2]>) {
        if let Some(s) = &mut self.inner().scene {
            s.pointer(p);
        }
    }

    pub fn click(&self, p: [f32; 2]) -> Option<Action> {
        self.inner().scene.as_mut()?.click(p)
    }

    /// Advances the animation and leaves it ready to be drawn in `rect`.
    pub fn paint(&mut self, ui: &egui::Ui, rect: egui::Rect) {
        let dt = self.before.elapsed().as_secs_f32().min(0.1);
        self.before = Instant::now();
        self.beats += dt as f64 * 2.;
        if (self.sound == Sound::Real) != self.listener.is_some() {
            self.listener = (self.sound == Sound::Real).then(Listener::start);
        }
        let audio = match (self.sound, &self.listener) {
            (Sound::Music, _) => Snapshot::fake(true, false, self.beats),
            (Sound::Party, _) => Snapshot::fake(true, true, self.beats),
            (Sound::Real, Some(l)) => l.get(),
            _ => Snapshot::default(),
        };
        let mut inner = self.inner();
        inner.audio = audio;
        if let Some(s) = &mut inner.scene {
            s.update(dt, &audio);
        }
        drop(inner);
        self.enqueue(ui, rect);
    }

    fn enqueue(&self, ui: &egui::Ui, rect: egui::Rect) {
        let inner = self.inner.clone();
        let paint = move |info: egui::PaintCallbackInfo, painter: &egui_glow::Painter| {
            let mut d = inner.lock().unwrap_or_else(PoisonError::into_inner);
            let v = info.viewport_in_pixels();
            if let Err(e) = d.draw(painter.gl(), v.width_px as f32, v.height_px as f32) {
                d.error = Some(e);
            }
        };
        ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(egui_glow::CallbackFn::new(paint)) });
    }

    /// When the editor closes, releases the images; it takes one more frame, because OpenGL is only there while drawing.
    pub fn release(&mut self, ui: &egui::Ui) {
        if self.built.take().is_none() {
            return;
        }
        (self.listener, self.sound) = (None, Sound::Silence);
        let mut d = self.inner();
        let tex: Vec<_> = d.cache.drain().filter_map(|(_, g)| g.tex).collect();
        d.leftover.extend(tex);
        (d.scene, d.error, d.dir) = (None, None, PathBuf::new());
        drop(d);
        self.enqueue(ui, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1., 1.)));
    }
}
