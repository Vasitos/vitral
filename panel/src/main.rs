//! Panel de vitral: elige fondos, los crea y ajusta cuánto gastan.
// En Windows, sin una ventana negra de consola detrás.
#![cfg_attr(windows, windows_subsystem = "windows")]
mod campos;
mod documento;
mod editor;
mod sistema;
mod tema;
mod vista;

use eframe::egui::{self, Align, CornerRadius, Layout, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, WidgetInfo, Role, pos2, vec2};
use egui_phosphor::regular as icono;
use documento::Documento;
use editor::Editor;
use sistema::Estado;
use std::{
    collections::HashMap,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::{Duration, Instant},
};
use vitral::config::{Aviso as DelMotor, Config, fondos, lista};
use tema::{Tema, fuerte};
use vista::Vista;

/// Los mismos topes que pone `vitral.service`.
const TOPE_CPU: f32 = 50.;
const TOPE_MEMORIA: f32 = if cfg!(windows) { 1024. } else { 512. };
/// Ancho de la barra lateral.
const LATERAL: f32 = 224.;
const CADA: Duration = Duration::from_secs(2);
const FLUIDEZ: [(u32, &str, &str); 3] = [
    (15, "Ahorro", "15 cuadros por segundo, para gastar lo mínimo."),
    (30, "Equilibrado", "30 cuadros por segundo, el punto medio."),
    (60, "Fluido", "60 cuadros por segundo, el que más gasta."),
];

enum Aviso {
    Estado(Result<Estado, String>),
    Mini(String, Result<image::RgbaImage, String>),
    /// Terminó de agregar: el nombre de su carpeta, o nada si se canceló.
    Agregado(Result<Option<String>, String>),
    /// Un fondo listo para editarse.
    Abierto(Result<Documento, String>),
    /// Se guardó en un archivo con ese nombre, o nada si se canceló.
    Compartido(Result<Option<String>, String>),
    /// Algo terminó, con un mensaje si hace falta decirlo.
    Hecho(Result<Option<String>, String>),
}

#[derive(PartialEq, Clone, Copy)]
enum Pagina {
    Fondos,
    Rendimiento,
    Ajustes,
}

struct Panel {
    tema: Tema,
    pagina: Pagina,
    config: Config,
    /// El archivo de ajustes está dañado: no se toca hasta que la persona lo decida.
    config_rota: Option<String>,
    sin_guardar: bool,
    fondos: Vec<(String, String)>,
    minis: HashMap<String, Option<TextureHandle>>,
    monitores: Vec<(String, String)>,
    estado: Estado,
    aviso: DelMotor,
    cpu: Option<f32>,
    medido: Option<(Instant, u64)>,
    agregando: bool,
    abriendo: bool,
    compartiendo: bool,
    /// El programa que reemplazó a este mientras estaba abierto.
    nueva: Option<std::path::PathBuf>,
    logo: Option<TextureHandle>,
    editor: Option<Editor>,
    vista: Vista,
    por_borrar: Option<(String, String)>,
    error: Option<String>,
    mensaje: Option<(String, Instant)>,
    avisos: Receiver<Aviso>,
    envia: Sender<Aviso>,
    ctx: egui::Context,
}

impl Panel {
    fn new(ctx: &egui::Context) -> Self {
        let (envia, avisos) = channel();
        let (config, config_rota) = match Config::load() {
            Ok(c) => (c, None),
            Err(e) => (Config::default(), Some(e)),
        };
        Panel {
            tema: tema::aplicar(ctx),
            pagina: Pagina::Fondos,
            config,
            config_rota,
            sin_guardar: false,
            fondos: Vec::new(),
            minis: HashMap::new(),
            monitores: Vec::new(),
            estado: Estado::default(),
            aviso: DelMotor::default(),
            cpu: None,
            medido: None,
            agregando: false,
            abriendo: false,
            compartiendo: false,
            nueva: None,
            logo: logo(ctx),
            editor: None,
            vista: Vista::default(),
            por_borrar: None,
            error: None,
            mensaje: None,
            avisos,
            envia,
            ctx: ctx.clone(),
        }
    }

    /// Empieza a mirar el sistema cada tanto.
    fn vigilar(mut self) -> Self {
        self.releer();
        let (tx, ctx) = (self.envia.clone(), self.ctx.clone());
        thread::spawn(move || {
            while tx.send(Aviso::Estado(sistema::estado())).is_ok() {
                ctx.request_repaint();
                thread::sleep(CADA);
            }
        });
        self
    }

    fn aparte(&self, work: impl FnOnce() -> Aviso + Send + 'static) {
        let (tx, ctx) = (self.envia.clone(), self.ctx.clone());
        thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
    }

    /// Vuelve a mirar qué fondos y monitores hay, y pide las miniaturas que falten.
    fn releer(&mut self) {
        self.fondos = lista();
        self.monitores = sistema::monitores();
        let new: Vec<_> = self.fondos.iter().map(|f| f.0.clone()).filter(|id| !self.minis.contains_key(id)).collect();
        if new.is_empty() {
            return;
        }
        self.minis.extend(new.iter().map(|id| (id.clone(), None)));
        // De a una: dibujar varias a la vez cargaría el equipo.
        let (tx, ctx) = (self.envia.clone(), self.ctx.clone());
        thread::spawn(move || {
            for id in new {
                let img = sistema::miniatura(&fondos().join(&id), &id, &[]);
                let _ = tx.send(Aviso::Mini(id, img));
                ctx.request_repaint();
            }
        });
    }

    /// Abre el editor; copiar un fondo grande puede tardar, así que va aparte.
    fn editar(&mut self, id: Option<String>) {
        self.abriendo = true;
        self.aparte(move || Aviso::Abierto(id.map_or_else(Documento::nuevo, |id| Documento::abrir(&id))));
    }

    /// Instala un `.vitral`, o crea un fondo con una imagen. Sin archivo, pregunta cuál.
    fn agregar(&mut self, file: Option<String>) {
        self.agregando = true;
        self.aparte(move || {
            let types = format!("*.vitral {}", sistema::IMAGENES);
            let file = file.map_or_else(|| sistema::elegir_archivo("Elige un fondo compartido o una imagen", &types), |f| Ok(Some(f)));
            Aviso::Agregado(file.and_then(|f| f.map(|f| sistema::agregar(&f)).transpose()))
        });
    }

    fn servicio(&mut self, action: &'static str) {
        self.aparte(move || Aviso::Hecho(sistema::servicio(action).map(|_| None)));
    }

    fn di(&mut self, text: impl Into<String>) {
        self.mensaje = Some((text.into(), Instant::now()));
    }

    /// Con el archivo de ajustes dañado no cambia nada: guardarlos ahora borraría los de la persona.
    fn poner(&mut self, id: String) -> bool {
        let ok = self.config_rota.is_none();
        if ok {
            self.config.fondo = id;
            self.sin_guardar = true;
        }
        ok
    }

    fn atender(&mut self) {
        while let Ok(aviso) = self.avisos.try_recv() {
            match aviso {
                Aviso::Estado(Ok(e)) => {
                    let now = Instant::now();
                    self.cpu = match (self.medido, e.cpu_ns) {
                        (Some((then, before)), Some(ns)) if ns >= before => Some((ns - before) as f32 / (now - then).as_nanos().max(1) as f32 * 100.),
                        _ => None,
                    };
                    self.medido = e.cpu_ns.map(|ns| (now, ns));
                    self.estado = e;
                    self.nueva = sistema::version_nueva();
                    self.aviso = if self.estado.encendido { DelMotor::load() } else { DelMotor::default() };
                    self.releer();
                    // Alguien pudo cambiar los ajustes desde la terminal.
                    if !self.sin_guardar {
                        match Config::load() {
                            Ok(c) => (self.config, self.config_rota) = (c, None),
                            Err(e) => self.config_rota = Some(e),
                        }
                    }
                }
                Aviso::Mini(id, Ok(img)) => {
                    let size = [img.width() as usize, img.height() as usize];
                    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &img);
                    let tex = self.ctx.load_texture(&id, pixels, egui::TextureOptions::LINEAR);
                    self.minis.insert(id, Some(tex));
                }
                Aviso::Mini(id, Err(e)) => eprintln!("vitral-panel: {id}: {e}"),
                Aviso::Agregado(result) => {
                    self.agregando = false;
                    match result {
                        Ok(Some(id)) => {
                            self.releer();
                            if self.poner(id) {
                                self.di("Fondo agregado y puesto");
                            } else {
                                self.di("Fondo agregado. Para ponerlo, arregla antes los ajustes");
                            }
                        }
                        Ok(None) => {}
                        Err(e) => self.error = Some(format!("No se pudo agregar el fondo: {e}")),
                    }
                }
                Aviso::Compartido(result) => {
                    self.compartiendo = false;
                    match result {
                        Ok(Some(name)) => self.di(format!("Listo para compartir: {name}")),
                        Ok(None) => {}
                        Err(e) => self.error = Some(format!("No se pudo guardar el archivo: {e}")),
                    }
                }
                Aviso::Abierto(result) => {
                    self.abriendo = false;
                    match result {
                        Ok(doc) => self.editor = Some(Editor::new(doc)),
                        Err(e) => self.error = Some(format!("No se pudo abrir el editor: {e}")),
                    }
                }
                Aviso::Hecho(Ok(text)) => {
                    self.releer();
                    if let Some(text) = text {
                        self.di(text);
                    }
                }
                Aviso::Hecho(Err(e)) => self.error = Some(e),
                Aviso::Estado(Err(e)) => self.error = Some(e),
            }
        }
    }

    fn lateral(&mut self, ui: &mut Ui) {
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.add_space(8.);
            if let Some(logo) = &self.logo {
                ui.add(egui::Image::new(logo).fit_to_exact_size(vec2(34., 34.)));
            }
            ui.label(fuerte("Vitral", 22.));
        });
        ui.add_space(12.);
        ui.spacing_mut().item_spacing.y = 4.;
        for (page, icon, title) in [
            (Pagina::Fondos, icono::IMAGES, "Fondos"),
            (Pagina::Rendimiento, icono::GAUGE, "Rendimiento"),
            (Pagina::Ajustes, icono::SLIDERS_HORIZONTAL, "Ajustes"),
        ] {
            if self.tema.nav(ui, self.pagina == page, icon, title) {
                self.pagina = page;
            }
        }
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            let mut on = self.estado.encendido;
            let busy = |name: &str, v: Option<u32>| format!("En pausa: {name} al {}\u{a0}%", v.unwrap_or(0));
            let note = match self.cpu {
                _ if on && self.aviso.pausa.is_some() => match self.aviso.pausa.as_deref() {
                    Some("cpu") => busy("procesador", self.aviso.cpu),
                    Some("gpu") => busy("gráfica", self.aviso.gpu),
                    _ => "En pausa: hay algo a pantalla completa".into(),
                },
                Some(cpu) if on => format!("{cpu:.1}\u{a0}% de CPU"),
                _ if on => "Funcionando".into(),
                _ if cfg!(windows) => "Se ve el fondo de Windows".into(),
                _ => "Se ve el fondo de Plasma".into(),
            };
            let width = ui.available_width();
            ui.allocate_ui(vec2(width, 72.), |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 0)).show(ui, |ui| {
                    if self.tema.fila(ui, if on { "Encendido" } else { "Apagado" }, &note, &mut on) {
                        self.estado.encendido = on;
                        self.servicio(if on { "start" } else { "stop" });
                    }
                });
            });
        });
    }

    fn titulo(&self, ui: &mut Ui, title: &str, note: &str) {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            ui.label(fuerte(title, 25.));
            self.tema.nota(ui, note);
        });
    }

    fn fondos(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(fuerte("Fondos", 25.));
            let free = self.libre();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let r = ui.add_enabled(free, self.tema.principal(format!("{}  Crear", icono::PAINT_BRUSH)));
                if r.on_hover_text("Arma un fondo con imágenes, efectos y texto").clicked() {
                    self.editar(None);
                }
                let r = ui.add_enabled(free, egui::Button::new("Abrir archivo").min_size(vec2(0., 40.)));
                if r.on_hover_text("Un fondo compartido (.vitral), una imagen o un GIF").clicked() {
                    self.agregar(None);
                }
                if !free {
                    ui.add(egui::Spinner::new().size(18.).color(self.tema.acento));
                }
            });
        });
        // Debajo de los botones: a su lado no cabe en una ventana chica.
        self.tema.nota(ui, "Haz clic en uno para ponerlo.");
        ui.add_space(14.);
        if self.fondos.is_empty() {
            self.tema.tarjeta(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(30.);
                    ui.label(RichText::new(icono::IMAGE).size(40.).color(self.tema.tenue));
                    ui.label(fuerte("Todavía no hay fondos", 17.));
                    self.tema.nota(ui, "Usa «Crear» para armar uno, o abre uno que te compartieron.");
                    ui.add_space(30.);
                });
            });
            return;
        }
        let gap = 16.;
        let width = ui.available_width();
        let columns = ((width + gap) / (250. + gap)).floor().max(1.);
        let size = vec2(((width + gap) / columns - gap).min(380.), 0.);
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        let all = self.fondos.clone();
        for row in all.chunks(columns as usize) {
            ui.horizontal(|ui| row.iter().for_each(|(id, name)| self.fondo(ui, size.x, id, name)));
        }
    }

    fn fondo(&mut self, ui: &mut Ui, width: f32, id: &str, name: &str) {
        let t = self.tema;
        let on = self.config.fondo == id;
        let picture = width * 9. / 16.;
        let (rect, r) = ui.allocate_exact_size(vec2(width, picture + 52.), Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), on, format!("Fondo {name}")));
        let hot = r.hovered() || r.has_focus();
        ui.painter().rect_filled(rect, CornerRadius::same(12), tema::mix(t.tarjeta, t.texto, if hot { 0.07 } else { 0. }));
        let top = Rect::from_min_size(rect.min, vec2(width, picture));
        let round = CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 };
        match self.minis.get(id) {
            Some(Some(tex)) => egui::Image::new(tex).corner_radius(round).paint_at(ui, top),
            _ => {
                ui.painter().rect_filled(top, round, tema::mix(t.tarjeta, t.texto, 0.08));
                ui.painter().text(top.center(), egui::Align2::CENTER_CENTER, icono::IMAGE, egui::FontId::proportional(32.), t.tenue);
            }
        }
        let line = Stroke::new(if on { 2. } else { 1. }, if on { t.acento } else if hot { t.tenue } else { t.borde });
        ui.painter().rect_stroke(rect, CornerRadius::same(12), line, StrokeKind::Inside);
        t.foco(ui, &r, rect, 12);

        let bottom = Rect::from_min_max(pos2(rect.left() + 14., top.bottom()), pos2(rect.right() - 8., rect.bottom()));
        let mut foot = ui.new_child(egui::UiBuilder::new().max_rect(bottom).layout(Layout::right_to_left(Align::Center)));
        foot.style_mut().interaction.selectable_labels = false;
        foot.spacing_mut().item_spacing.x = 4.;
        if on {
            foot.add_space(6.);
            foot.label(RichText::new(format!("{} En uso", icono::CHECK_CIRCLE)).size(13.5).color(t.acento_texto));
        } else if t.icono(&mut foot, icono::TRASH, &format!("Quitar {name}"), true) {
            self.por_borrar = Some((id.into(), name.into()));
        }
        if t.icono(&mut foot, icono::PENCIL_SIMPLE, &format!("Editar {name}"), self.libre()) {
            self.editar(Some(id.into()));
        }
        if t.icono(&mut foot, icono::SHARE_NETWORK, &format!("Compartir {name}"), self.libre()) {
            self.compartiendo = true;
            let id = id.to_string();
            self.aparte(move || Aviso::Compartido(sistema::compartir(&id)));
        }
        foot.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(fuerte(name, 15.)).truncate()));
        if r.clicked() && !on {
            self.config.fondo = id.into();
            self.sin_guardar = true;
            self.di(format!("Ahora se ve «{name}»"));
        }
    }

    fn rendimiento(&mut self, ui: &mut Ui) {
        let t = self.tema;
        self.titulo(ui, "Rendimiento", "Cuánto puede gastar el fondo en tu equipo.");
        ui.add_space(14.);
        ui.columns(2, |c| {
            let cpu = self.cpu.filter(|_| self.estado.encendido);
            let mem = self.estado.memoria.filter(|_| self.estado.encendido).map(|m| m as f32 / 1_048_576.);
            let show = |v: Option<f32>, f: fn(f32) -> String| v.map_or("—".into(), f);
            t.tarjeta(&mut c[0], |ui| t.medidor(ui, "Uso de un núcleo", &show(cpu, |v| format!("{v:.1}\u{a0}%")), &format!("tope {TOPE_CPU:.0}\u{a0}%"), cpu.unwrap_or(0.) / TOPE_CPU));
            t.tarjeta(&mut c[1], |ui| t.medidor(ui, "Memoria", &show(mem, |v| format!("{v:.0} MB")), &format!("tope {TOPE_MEMORIA:.0} MB"), mem.unwrap_or(0.) / TOPE_MEMORIA));
        });
        t.nota(ui, format!("Los topes los hace cumplir {}: aunque algo falle, el fondo no puede pasarse.", if cfg!(windows) { "Windows" } else { "Linux" }));
        ui.add_space(14.);

        ui.label(fuerte("Fluidez", 17.));
        let wide = (ui.available_width() - 24.) / 3.;
        let size = if wide >= 190. { vec2(wide, 88.) } else { vec2(ui.available_width(), 62.) };
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(12., 10.);
            ui.horizontal_wrapped(|ui| {
                for (fps, title, note) in FLUIDEZ {
                    if t.opcion(ui, size, self.config.fps == fps, title, note) {
                        self.config.fps = fps;
                    }
                }
            });
        });
        ui.add_space(14.);

        t.tarjeta(ui, |ui| {
            t.fila(ui, "Detener mientras juego", "Con algo a pantalla completa, el fondo se detiene en todos los monitores.", &mut self.config.pausar_en_juegos);
            ui.separator();
            let c = &mut self.config;
            t.fila(ui, "Detener si el equipo está ocupado", "Se detiene cuando el uso pasa del límite y vuelve solo cuando baja. Un clic en el fondo lo despierta 30 segundos.", &mut c.pausar_con_carga);
            ui.add_enabled_ui(c.pausar_con_carga, |ui| {
                let now = |v: Option<u32>| v.map_or("sin medir".into(), |v| format!("ahora {v}\u{a0}%"));
                t.porcentaje(ui, "Límite del procesador", &now(self.aviso.cpu), &mut c.limite_cpu, 20);
                t.porcentaje(ui, "Límite de la gráfica", &now(self.aviso.gpu), &mut c.limite_gpu, 20);
            });
            ui.separator();
            let mut percent = (c.brillo * 100.).round() as u32;
            if t.porcentaje(ui, "Brillo del fondo", "", &mut percent, 20) {
                c.brillo = percent as f32 / 100.;
            }
        });
        t.nota(ui, "En un monitor tapado por una ventana no se dibuja nada.");
    }

    fn ajustes(&mut self, ui: &mut Ui) {
        let t = self.tema;
        self.titulo(ui, "Ajustes", "Se guardan solos y se aplican al momento.");
        ui.add_space(14.);
        ui.label(fuerte("El fondo", 17.));
        t.tarjeta(ui, |ui| {
            t.fila(ui, "Bailar con la música", "Escucha lo que suena por tus parlantes, nunca el micrófono.", &mut self.config.musica);
            ui.separator();
            t.fila(ui, "Responder a los clics", "Las zonas interactivas del fondo, como el agua del lago.", &mut self.config.clics);
            // En Windows los iconos los sigue mostrando Windows.
            if cfg!(unix) {
                ui.separator();
                t.fila(ui, "Iconos del escritorio", "Muestra lo que tengas en tu carpeta Escritorio.", &mut self.config.iconos);
            }
        });
        ui.add_space(14.);
        ui.label(fuerte("Monitores", 17.));
        t.tarjeta(ui, |ui| {
            if self.monitores.is_empty() {
                t.nota(ui, "No se detectó ningún monitor.");
            }
            for (i, (name, size)) in self.monitores.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                let off = &mut self.config.monitores_apagados;
                let mut on = !off.contains(name);
                if t.fila(ui, name, size, &mut on) {
                    off.retain(|m| m != name);
                    if !on {
                        off.push(name.clone());
                    }
                }
            }
        });
        ui.add_space(14.);
        ui.label(fuerte("Arranque", 17.));
        t.tarjeta(ui, |ui| {
            let mut on = self.estado.al_iniciar;
            if t.fila(ui, "Abrir con la sesión", "El fondo arranca cuando inicias sesión.", &mut on) {
                self.estado.al_iniciar = on;
                self.servicio(if on { "enable" } else { "disable" });
            }
        });
    }

    /// No hay otra cosa a medias con los fondos.
    fn libre(&self) -> bool {
        !self.agregando && !self.abriendo && !self.compartiendo
    }

    fn problemas(&mut self, ui: &mut Ui) {
        let t = self.tema;
        if let Some(new) = self.nueva.clone() {
            let accent = egui::Frame::new().fill(tema::mix(t.fondo, t.acento, 0.12)).stroke(Stroke::new(1., t.acento)).corner_radius(10).inner_margin(14);
            accent.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(fuerte("Se instaló una versión nueva", 15.));
                t.nota(ui, "Esta ventana sigue siendo la anterior.");
                if ui.button("Abrir la nueva").clicked() {
                    vitral::spawn(&mut std::process::Command::new(new));
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.add_space(12.);
        }
        let frame = || egui::Frame::new().fill(tema::mix(t.fondo, t.error, 0.12)).stroke(Stroke::new(1., t.error)).corner_radius(10).inner_margin(14);
        if let Some(e) = self.config_rota.clone() {
            frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(fuerte(format!("{}  El archivo de ajustes tiene un error", icono::WARNING), 15.));
                t.nota(ui, format!("{e}\nCorrígelo a mano, o vuelve a los ajustes de fábrica."));
                if ui.button("Volver a los ajustes de fábrica").clicked() {
                    self.config = Config::default();
                    self.config_rota = None;
                    self.sin_guardar = true;
                }
            });
            ui.add_space(12.);
        }
        if let Some(e) = self.error.clone() {
            frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Cerrar").clicked() {
                            self.error = None;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(format!("{}  {e}", icono::WARNING)).wrap());
                        });
                    });
                });
            });
            ui.add_space(12.);
        }
    }

    fn confirmar(&mut self, ctx: &egui::Context) {
        let Some((id, name)) = self.por_borrar.clone() else { return };
        let modal = egui::Modal::new(egui::Id::unique("quitar")).frame(egui::Frame::popup(&ctx.global_style()).inner_margin(22)).show(ctx, |ui| {
            ui.set_width(360.);
            ui.label(fuerte(format!("¿Quitar «{name}»?"), 18.));
            self.tema.nota(ui, "Se mueve a la papelera; desde ahí lo puedes recuperar.");
            ui.add_space(10.);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let yes = ui.button(RichText::new("Mover a la papelera").color(self.tema.error)).clicked();
                (yes, ui.button("Cancelar").clicked())
            }).inner
        });
        let (yes, no) = modal.inner;
        if yes {
            self.minis.remove(&id);
            self.aparte(move || Aviso::Hecho(sistema::a_la_papelera(&id).map(|_| Some(format!("«{name}» está en la papelera")))));
        }
        if yes || no || modal.should_close() {
            self.por_borrar = None;
        }
    }

    fn mensaje(&mut self, ctx: &egui::Context) {
        let Some((text, since)) = &self.mensaje else { return };
        let left = Duration::from_secs(4).saturating_sub(since.elapsed());
        if left.is_zero() {
            self.mensaje = None;
            return;
        }
        ctx.request_repaint_after(left);
        // Centrado sobre la página, sin tapar la barra lateral.
        let room = ctx.content_rect().width() - LATERAL;
        egui::Area::new(egui::Id::unique("mensaje")).anchor(egui::Align2::CENTER_BOTTOM, vec2(LATERAL / 2., -20.)).interactable(false).show(ctx, |ui| {
            ui.set_max_width(room - 48.);
            egui::Frame::new().fill(self.tema.texto).corner_radius(10).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(format!("{}  {text}", icono::CHECK)).color(self.tema.fondo)).truncate());
            });
        });
    }
}

impl eframe::App for Panel {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.atender();
        if self.editor.is_some() {
            self.pintar_editor(ui);
        } else {
            self.pintar(ui);
            self.vista.soltar(ui);
        }
        self.guardar();
    }
}

impl Panel {
    fn pintar_editor(&mut self, ui: &mut Ui) {
        let Some(editor) = &mut self.editor else { return };
        let out = editor.pintar(ui, self.tema, &mut self.vista);
        if let Some((id, poner)) = out.guardado {
            self.minis.remove(&id);
            self.releer();
            if poner && !self.poner(id) {
                self.error = Some("El fondo se guardó, pero no se puso: primero hay que arreglar los ajustes.".into());
            }
        }
        if out.cerrar {
            self.editor = None;
        }
    }

    fn pintar(&mut self, ui: &mut Ui) {
        let before = self.config.clone();
        let t = self.tema;
        let side = egui::Frame::new().fill(t.barra).inner_margin(12);
        egui::Panel::left("lateral").exact_size(LATERAL).resizable(false).frame(side).show(ui, |ui| self.lateral(ui));
        let body = egui::Frame::new().fill(t.fondo);
        egui::CentralPanel::default().frame(body).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt(self.pagina as u8).auto_shrink(false).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(28, 22)).show(ui, |ui| {
                    ui.set_width(ui.available_width().min(1240.));
                    self.problemas(ui);
                    if self.config_rota.is_some() {
                        ui.disable();
                    }
                    match self.pagina {
                        Pagina::Fondos => self.fondos(ui),
                        Pagina::Rendimiento => self.rendimiento(ui),
                        Pagina::Ajustes => self.ajustes(ui),
                    }
                });
            });
        });
        let ctx = self.ctx.clone();
        self.confirmar(&ctx);
        self.mensaje(&ctx);
        self.sin_guardar |= self.config != before && self.config_rota.is_none();
    }

    fn guardar(&mut self) {
        // Al arrastrar el brillo se guarda al soltar, no en cada paso.
        if self.sin_guardar && !self.ctx.input(|i| i.pointer.any_down()) {
            self.sin_guardar = false;
            if let Err(e) = self.config.save() {
                self.error = Some(format!("No se pudo guardar: {e}"));
            }
        }
    }
}

fn dibujo() -> Option<vitral::asset::Asset> {
    // El dibujo mide 64: así queda nítido también en pantallas densas.
    let svg = include_str!("../vitral.svg").replacen("viewBox", "width=\"128\" height=\"128\" viewBox", 1);
    vitral::asset::render_svg(svg.as_bytes(), &Default::default()).ok()
}

fn logo(ctx: &egui::Context) -> Option<TextureHandle> {
    let img = dibujo()?;
    let size = img.canvas.map(|v| v as usize);
    Some(ctx.load_texture("logo", egui::ColorImage::from_rgba_premultiplied(size, &img.data), egui::TextureOptions::LINEAR))
}

fn main() -> eframe::Result {
    // Así arranca el fondo con la sesión en Windows.
    if std::env::args().nth(1).is_some_and(|a| a == "--fondo") {
        if let Err(e) = sistema::servicio("start") {
            eprintln!("{e}");
        }
        return Ok(());
    }
    documento::limpiar_borradores();
    let ready = sistema::preparar();
    let view = egui::ViewportBuilder::default().with_app_id("vitral").with_title("Vitral").with_inner_size([1240., 760.]).with_min_inner_size([640., 480.]);
    // En Linux el icono sale de `vitral.desktop`; en Windows hay que darlo aquí.
    let icon = dibujo().map(|a| egui::IconData { width: a.canvas[0] as u32, height: a.canvas[1] as u32, rgba: a.data }).unwrap_or_default();
    let view = view.with_icon(icon);
    eframe::run_native("vitral", eframe::NativeOptions { viewport: view, ..Default::default() }, Box::new(|cc| {
        let mut panel = Panel::new(&cc.egui_ctx).vigilar();
        panel.error = ready.err();
        // Así llega un .vitral abierto desde el explorador de archivos.
        if let Some(file) = std::env::args().nth(1) {
            panel.agregar(Some(file));
        }
        Ok(Box::new(panel))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Shape, epaint::ClippedShape, vec2};

    const LARGO: &str = "Un nombre de fondo larguísimo que nadie debería poner pero alguien pondrá";
    const PEGADO: &str = "IMG_20261224_WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW";

    fn aplanar(shape: &Shape, clip: Rect, texts: &mut Vec<(String, Rect, Rect)>, boxes: &mut Vec<(Rect, usize)>) {
        match shape {
            Shape::Vec(all) => all.iter().for_each(|s| aplanar(s, clip, texts, boxes)),
            Shape::Text(t) if !t.galley.text().trim().is_empty() => texts.push((t.galley.text().into(), t.visual_bounding_rect(), clip)),
            Shape::Rect(r) if r.rect.intersect(clip).is_positive() => boxes.push((r.rect.intersect(clip), texts.len())),
            _ => {}
        }
    }

    /// Textos que se salen de su botón o tarjeta, que se cortan a los lados, que pisan a otro o que algo tapa.
    fn desbordes(shapes: &[ClippedShape]) -> Vec<String> {
        let (mut texts, mut boxes) = (Vec::new(), Vec::new());
        shapes.iter().for_each(|s| aplanar(&s.shape, s.clip_rect, &mut texts, &mut boxes));
        let mut bad = Vec::new();
        for (i, (text, r, clip)) in texts.iter().enumerate() {
            if r.left() < clip.left() - 1. || r.right() > clip.right() + 1. {
                // Los campos de texto se desplazan por dentro.
                if clip.height() < 40. {
                    continue;
                }
                bad.push(format!("cortado: {text:?} {r:?}"));
            }
            // Lo que tapa el borde de una lista que se desplaza no cuenta.
            let r = &r.intersect(Rect::from_x_y_ranges(r.x_range(), clip.y_range()));
            for (b, _) in boxes.iter().filter(|(b, _)| r.height() > 3. && b.contains(r.center()) && !b.expand(1.).contains_rect(*r)) {
                bad.push(format!("se sale: {text:?} {r:?} de {b:?}"));
            }
            // Lo que se dibuja después queda encima. Si lo cubre entero es una ventana encima, a propósito.
            for b in boxes.iter().filter(|(b, after)| *after > i && !b.contains_rect(*r)).map(|(b, _)| b.intersect(*r)) {
                if b.width() > 1. && b.height() > 3. {
                    bad.push(format!("tapado: {text:?} {r:?} por {b:?}"));
                }
            }
            for (other, o, _) in &texts[..i] {
                let both = r.intersect(*o);
                if both.width() > 1. && both.height() > 3. {
                    bad.push(format!("se pisan: {text:?} y {other:?}"));
                }
            }
        }
        bad
    }

    #[test]
    fn ningun_texto_se_desborda() {
        let ctx = egui::Context::default();
        let mut bad = Vec::new();
        for pagina in [Pagina::Fondos, Pagina::Rendimiento, Pagina::Ajustes] {
            for caso in 0..6 {
                for width in [640., 700., 780., 900., 1000., 1280., 1920.] {
                    let mut p = Panel::new(&ctx);
                    (p.pagina, p.config, p.config_rota) = (pagina, Config::default(), None);
                    p.fondos = [("lago", "Lago de aurora"), ("a", LARGO), ("b", PEGADO)].map(|(a, b)| (a.into(), b.into())).into();
                    p.monitores = vec![("DP-2".into(), "LC27T55, 1920 × 1080".into()), ("HDMI-A-1".into(), format!("{PEGADO}, 3840 × 2160"))];
                    p.estado = Estado { encendido: caso != 1, al_iniciar: true, cpu_ns: Some(1), memoria: Some(536_870_912) };
                    p.cpu = Some(100.4);
                    p.aviso = DelMotor { cpu: Some(100), gpu: (caso != 2).then_some(100), pausa: [None, None, Some("cpu"), Some("gpu"), Some("juego"), None][caso].map(Into::into), pid: 1 };
                    match caso {
                        1 => p.fondos.clear(),
                        2 => (p.error, p.agregando) = (Some(format!("No se pudo agregar el fondo: /home/{PEGADO}/{PEGADO}.gif: {LARGO}")), true),
                        3 => p.config_rota = Some(format!("/home/{PEGADO}/config.toml:\nTOML parse error at line 1, column 7\n{LARGO}")),
                        4 => (p.nueva, p.compartiendo) = (Some("/x".into()), true),
                        5 => p.di(format!("Ahora se ve «{LARGO}»")),
                        _ => {}
                    }
                    let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(width, 2400.))), ..Default::default() };
                    let mut shapes = Vec::new();
                    // egui acomoda el tamaño de algunas cosas en el segundo cuadro.
                    for _ in 0..3 {
                        let mut out = ctx.run_ui(input(), |ui| p.pintar(ui));
                        out.textures_delta.clear();
                        shapes = out.shapes;
                    }
                    bad.extend(desbordes(&shapes).into_iter().map(|e| format!("página {}, caso {caso}, ancho {width}: {e}", pagina as u8)));
                    // La confirmación tapa la página a propósito: se mira aparte.
                    if caso == 0 && pagina == Pagina::Fondos {
                        p.por_borrar = Some(("b".into(), PEGADO.into()));
                        for _ in 0..3 {
                            let mut out = ctx.run_ui(input(), |ui| {
                                let ctx = ui.ctx().clone();
                                p.confirmar(&ctx);
                            });
                            out.textures_delta.clear();
                            shapes = out.shapes;
                        }
                        bad.extend(desbordes(&shapes).into_iter().map(|e| format!("confirmar, ancho {width}: {e}")));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} desbordes:\n{}", bad.len(), bad.join("\n"));
    }

    #[test]
    fn agregar_un_fondo_no_borra_unos_ajustes_danados() {
        let _casa = documento::tests::Casa::nueva();
        let file = vitral::config::config_file();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        for (text, saved) in [("fps = 60\nbrillo = \"roto", false), ("fps = 60", true)] {
            std::fs::write(&file, text).unwrap();
            let mut p = Panel::new(&egui::Context::default());
            p.envia.send(Aviso::Agregado(Ok(Some("nuevo".into())))).unwrap();
            p.atender();
            p.guardar();
            let now = std::fs::read_to_string(&file).unwrap();
            assert_eq!((now != text, now.contains("\"nuevo\"")), (saved, saved), "{now}");
        }
    }

    #[test]
    fn el_editor_no_desborda_textos() {
        let _casa = documento::tests::Casa::nueva();
        let mut bad = Vec::new();
        let ctx = egui::Context::default();
        let t = tema::aplicar(&ctx);
        let mut doc = Documento::nuevo().unwrap();
        documento::catalogo().iter().for_each(|p| assert!(doc.pieza(&p.dir).is_ok()));
        std::fs::write(doc.dir.join("a.svg"), "<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/>").unwrap();
        for layer in [
            "tipo = 'personaje'\nx = 1\ny = 1\nancho = 50\nzona = [1, 1, 9, 9]\nestado = [{ cuando = 'reposo', archivo = 'a.svg' }, { cuando = 'musica', archivo = 'a.svg' }]",
            "tipo = 'objeto'\narchivos = ['a.svg', 'a.svg']\narea = [1, 1, 9, 9]",
            "tipo = 'imagen'\narchivo = 'a.svg'",
            "tipo = 'boton'\nzona = [1, 1, 9, 9]\nemite = 'x'",
            "tipo = 'luz'\ncentro = [1, 1]\nradio = [9, 9]\ncolor = [1, 1, 1]",
        ] {
            doc.agregar(toml::from_str(layer).unwrap());
        }
        let count = doc.capas().len();
        for i in 0..count {
            let long = if i % 2 == 0 { LARGO } else { PEGADO };
            doc.capa_mut(i).unwrap().insert("nombre".into(), long.into());
        }
        let mut editor = Editor::new(doc);
        let mut vista = Vista::default();
        for width in [640., 800., 1059., 1100., 1920.] {
            for i in 0..=count + 1 {
                // Al final, sin nada elegido, y el catálogo solo: tapa lo demás a propósito.
                let catalog = i == count + 1;
                // El aviso flota sobre el marco de la capa elegida, así que se mira sin ella.
                editor.probar_estado((i < count).then_some(i), if i == count { PEGADO } else { "" });
                let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(width, if catalog { 700. } else { 3600. }))), ..Default::default() };
                let mut shapes = Vec::new();
                for _ in 0..3 {
                    let mut out = ctx.run_ui(input(), |ui| {
                        if catalog {
                            let ctx = ui.ctx().clone();
                            editor.catalogo(&ctx, t);
                        } else {
                            editor.pintar(ui, t, &mut vista);
                        }
                    });
                    out.textures_delta.clear();
                    shapes = out.shapes;
                }
                bad.extend(desbordes(&shapes).into_iter().map(|e| format!("ancho {width}, capa {i}: {e}")));
            }
        }
        editor.probar_estado(None, "");
        assert!(bad.is_empty(), "{} desbordes:\n{}", bad.len(), bad.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    }
}
