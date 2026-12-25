//! La vista previa: el mismo motor que dibuja el escritorio, dentro de la ventana del panel.
use crate::documento::Estado;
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
pub enum Sonido {
    Silencio,
    Musica,
    Fiesta,
    Real,
}

/// Una imagen ya leída: sus medidas y, cuando está en la tarjeta gráfica, su textura.
struct Guardada {
    hora: Option<SystemTime>,
    medidas: Asset,
    tex: Option<glow::Texture>,
}

#[derive(Default)]
struct Interno {
    gfx: Option<Gfx>,
    scene: Option<Scene>,
    dir: PathBuf,
    /// Por archivo, para no leer ni subir todo de nuevo en cada cambio.
    cache: HashMap<String, Guardada>,
    nitido: bool,
    /// Una por imagen de la escena; desde `scene.files.len()` son textos.
    tex: Vec<glow::Texture>,
    propias: usize,
    sobra: Vec<glow::Texture>,
    nueva: bool,
    error: Option<String>,
    audio: Snapshot,
}

struct Fuente<'a> {
    dir: &'a Path,
    codigos: &'a BTreeMap<String, String>,
    cache: &'a mut HashMap<String, Guardada>,
    sobra: &'a mut Vec<glow::Texture>,
}

impl Source for Fuente<'_> {
    fn asset(&mut self, name: &str) -> Result<Asset, String> {
        let file = self.dir.join(name);
        let hora = fs::metadata(&file).and_then(|m| m.modified()).ok();
        if let Some(g) = self.cache.get(name).filter(|g| g.hora == hora && g.tex.is_some()) {
            return Ok(g.medidas.clone());
        }
        let full = Asset::load(&file)?;
        let medidas = Asset { data: Vec::new(), frames: full.frames.clone(), ..full };
        let old = self.cache.insert(name.into(), Guardada { hora, medidas, tex: None });
        self.sobra.extend(old.and_then(|g| g.tex));
        Ok(full)
    }

    fn code(&mut self, name: &str) -> Result<String, String> {
        self.codigos.get(name).map_or_else(|| read(&self.dir.join(name)), |c| Ok(c.clone()))
    }
}

impl Interno {
    fn poner(&mut self, e: &Estado, dir: &Path) {
        let nitido = e.tabla.get("pixelado").and_then(|v| v.as_bool()) == Some(true);
        if self.dir != dir || self.nitido != nitido {
            // Al guardar un borrador su carpeta cambia de nombre.
            self.sobra.extend(self.cache.drain().filter_map(|(_, g)| g.tex));
            (self.dir, self.nitido) = (dir.into(), nitido);
        }
        let mut from = Fuente { dir, codigos: &e.codigos, cache: &mut self.cache, sobra: &mut self.sobra };
        match Scene::build(e.tabla.clone(), dir, &mut from) {
            Ok(mut scene) => {
                if let Some(old) = self.scene.take() {
                    scene.adopt(old);
                }
                (self.scene, self.nueva, self.error) = (Some(scene), true, None);
            }
            // Se sigue viendo la última versión buena.
            Err(e) => self.error = Some(e),
        }
    }

    /// Solo se llama con el contexto de OpenGL listo.
    fn dibujar(&mut self, gl: &Arc<glow::Context>, w: f32, h: f32) -> Result<(), String> {
        if self.gfx.is_none() {
            self.gfx = Some(Gfx::new(gl.clone())?);
        }
        let gfx = self.gfx.as_mut().unwrap();
        let Some(scene) = &mut self.scene else {
            self.sobra.drain(..).chain(self.tex.drain(..).skip(self.propias)).for_each(|t| gfx.delete(t));
            return gfx.prepare(&[]);
        };
        let mut result = Ok(());
        if std::mem::take(&mut self.nueva) {
            self.sobra.extend(self.tex.drain(..).skip(self.propias));
            let files = &scene.files;
            let old: Vec<String> = self.cache.keys().filter(|k| !files.contains(k)).cloned().collect();
            self.sobra.extend(old.iter().filter_map(|k| self.cache.remove(k)?.tex));
            result = gfx.prepare(&scene.effects);
            self.propias = files.len();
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
        self.sobra.drain(..).for_each(|t| gfx.delete(t));
        // Si una imagen no cupo en la tarjeta no hay con qué dibujar; el error ya se mostró.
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

pub struct Vista {
    dentro: Arc<Mutex<Interno>>,
    hecho: Option<Estado>,
    pub sonido: Sonido,
    oido: Option<Listener>,
    antes: Instant,
    golpes: f64,
}

impl Default for Vista {
    fn default() -> Self {
        Vista { dentro: Arc::default(), hecho: None, sonido: Sonido::Silencio, oido: None, antes: Instant::now(), golpes: 0. }
    }
}

impl Vista {
    fn dentro(&self) -> MutexGuard<'_, Interno> {
        self.dentro.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Rehace la escena si el documento cambió.
    pub fn mostrar(&mut self, e: &Estado, dir: &Path) {
        let moved = self.dentro().dir != dir;
        if moved || self.hecho.as_ref() != Some(e) {
            self.dentro().poner(e, dir);
            self.hecho = Some(e.clone());
        }
    }

    pub fn al_dia(&self, e: &Estado) -> bool {
        self.hecho.as_ref() == Some(e)
    }

    pub fn error(&self) -> Option<String> {
        self.dentro().error.clone()
    }

    pub fn caja(&self, capa: usize) -> Option<[f32; 4]> {
        self.dentro().scene.as_ref()?.bounds(capa)
    }

    pub fn raton(&self, p: Option<[f32; 2]>) {
        if let Some(s) = &mut self.dentro().scene {
            s.pointer(p);
        }
    }

    pub fn clic(&self, p: [f32; 2]) -> Option<Action> {
        self.dentro().scene.as_mut()?.click(p)
    }

    /// Avanza la animación y la deja lista para dibujarse en `rect`.
    pub fn pintar(&mut self, ui: &egui::Ui, rect: egui::Rect) {
        let dt = self.antes.elapsed().as_secs_f32().min(0.1);
        self.antes = Instant::now();
        self.golpes += dt as f64 * 2.;
        if (self.sonido == Sonido::Real) != self.oido.is_some() {
            self.oido = (self.sonido == Sonido::Real).then(Listener::start);
        }
        let audio = match (self.sonido, &self.oido) {
            (Sonido::Musica, _) => Snapshot::fake(true, false, self.golpes),
            (Sonido::Fiesta, _) => Snapshot::fake(true, true, self.golpes),
            (Sonido::Real, Some(l)) => l.get(),
            _ => Snapshot::default(),
        };
        let mut dentro = self.dentro();
        dentro.audio = audio;
        if let Some(s) = &mut dentro.scene {
            s.update(dt, &audio);
        }
        drop(dentro);
        self.encolar(ui, rect);
    }

    fn encolar(&self, ui: &egui::Ui, rect: egui::Rect) {
        let dentro = self.dentro.clone();
        let paint = move |info: egui::PaintCallbackInfo, painter: &egui_glow::Painter| {
            let mut d = dentro.lock().unwrap_or_else(PoisonError::into_inner);
            let v = info.viewport_in_pixels();
            if let Err(e) = d.dibujar(painter.gl(), v.width_px as f32, v.height_px as f32) {
                d.error = Some(e);
            }
        };
        ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(egui_glow::CallbackFn::new(paint)) });
    }

    /// Al cerrar el editor suelta las imágenes; hace falta un cuadro más, porque solo al dibujar hay OpenGL.
    pub fn soltar(&mut self, ui: &egui::Ui) {
        if self.hecho.take().is_none() {
            return;
        }
        (self.oido, self.sonido) = (None, Sonido::Silencio);
        let mut d = self.dentro();
        let tex: Vec<_> = d.cache.drain().filter_map(|(_, g)| g.tex).collect();
        d.sobra.extend(tex);
        (d.scene, d.error, d.dir) = (None, None, PathBuf::new());
        drop(d);
        self.encolar(ui, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1., 1.)));
    }
}
