//! El editor de fondos: capas a la izquierda, vista previa al centro y opciones a la derecha.
use crate::{
    campos::{self, ESTADO, GRUPOS, Pide},
    documento::{self, Documento, Pieza, catalogo, real},
    sistema,
    tema::{Tema, fuerte, mix},
    vista::{Sonido, Vista},
};
use eframe::egui::{self, Align, Color32, CornerRadius, Key, Layout, Modifiers, Pos2, Rect, RichText, Role, Sense, Stroke, StrokeKind, TextureHandle, Ui, WidgetInfo, pos2, vec2};
use egui_phosphor::regular as icono;
use std::{
    collections::HashMap,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::{Duration, Instant},
};
use vitral::{agregar, efecto::PLANTILLA, importar::Cut};
use toml::{Table, Value};

/// Con menos ancho que esto, capas y opciones van en un solo lado.
const ANCHO: f32 = 1060.;
const LADO: f32 = 300.;
/// Medio lado de las esquinas que se arrastran, en puntos.
const ESQUINA: f32 = 6.;
/// Desde qué distancia se pega al centro o al borde, en puntos.
const IMAN: f32 = 7.;
const SECCIONES: [(&str, &str); 6] = [("fondos", "Fondos animados"), ("clima", "Clima y ambiente"), ("musica", "Música"), ("interactivo", "Para hacer clic"), ("texto", "Texto"), ("mias", "Tus piezas")];

/// Lo que el editor le cuenta al panel en cada cuadro.
#[derive(Default)]
pub struct Salida {
    /// Se guardó en esta carpeta; `true` para ponerlo ya de fondo.
    pub guardado: Option<(String, bool)>,
    pub cerrar: bool,
}

/// A dónde va el archivo que se está eligiendo.
#[derive(Clone)]
enum Destino {
    Capa,
    /// Capa, animación del personaje, clave y lugar en la lista.
    Campo(usize, Option<usize>, &'static str, Option<usize>),
    Animacion(usize),
}

enum Llega {
    Archivo(Destino, Result<Option<String>, String>),
    Mini(String, image::RgbaImage),
}

struct Arrastre {
    capa: usize,
    /// La esquina que se tomó (0 izquierda o arriba, 1 derecha o abajo); sin ella se mueve entera.
    esquina: Option<[usize; 2]>,
    original: Table,
    caja: [f32; 4],
    desde: [f32; 2],
}

#[derive(PartialEq, Clone, Copy)]
enum Ventana {
    Ninguna,
    Catalogo,
    Salir,
}

pub struct Editor {
    doc: Documento,
    elegida: Option<usize>,
    probar: bool,
    ventana: Ventana,
    /// Al terminar de preguntar hay que cerrar todo el panel, no solo el editor.
    cerrar_todo: bool,
    codigo: Option<String>,
    arrastre: Option<Arrastre>,
    guias: [Option<f32>; 2],
    /// Dónde quedó cada capa en el último cuadro, para mostrarlo en números.
    cajas: Vec<Option<[f32; 4]>>,
    piezas: Vec<Pieza>,
    minis: HashMap<String, Option<TextureHandle>>,
    ocupado: bool,
    error: Option<String>,
    aviso: Option<(String, Instant)>,
    llega: Receiver<Llega>,
    envia: Sender<Llega>,
}

fn nombre_de(capa: &Table) -> String {
    let own = capa.get("nombre").and_then(Value::as_str).filter(|n| !n.is_empty());
    let first = capa.get("archivos").and_then(|a| a.get(0));
    let file = capa.get("archivo").or(first).or(capa.get("accion")).or(capa.get("emite").filter(|_| documento::tipo(capa) == "boton")).and_then(Value::as_str).map(|f| f.rsplit('/').next().unwrap_or(f).split('.').next().unwrap_or(f));
    let kind = campos::de(documento::tipo(capa)).1;
    own.map(Into::into).or(file.map(|f| format!("{kind}: {f}"))).unwrap_or(kind.into())
}

fn tabla(text: &str) -> Table {
    toml::from_str(text).expect("plantilla")
}

fn corta(name: &str, tex: &str) -> String {
    format!("{name}  {tex}")
}

impl Editor {
    pub fn new(doc: Documento) -> Self {
        let (envia, llega) = channel();
        Editor {
            doc,
            elegida: None,
            probar: false,
            ventana: Ventana::Ninguna,
            cerrar_todo: false,
            codigo: None,
            arrastre: None,
            guias: [None; 2],
            cajas: Vec::new(),
            piezas: Vec::new(),
            minis: HashMap::new(),
            ocupado: false,
            error: None,
            aviso: None,
            llega,
            envia,
        }
    }

    #[cfg(test)]
    pub fn probar_estado(&mut self, elegida: Option<usize>, aviso: &str) {
        (self.elegida, self.ventana, self.piezas) = (elegida, Ventana::Ninguna, catalogo());
        self.aviso = None;
        if !aviso.is_empty() {
            self.di(aviso);
        }
    }

    fn di(&mut self, text: impl Into<String>) {
        self.aviso = Some((text.into(), Instant::now()));
    }

    fn elegir(&mut self, ctx: &egui::Context, to: Destino, cut: Cut) {
        self.ocupado = true;
        let (tx, ctx, dir) = (self.envia.clone(), ctx.clone(), self.doc.dir.clone());
        thread::spawn(move || {
            let file = sistema::elegir_archivo("Elige una imagen o un GIF", sistema::IMAGENES).and_then(|f| f.map(|f| agregar::traer(f.as_ref(), &dir, cut)).transpose());
            let _ = tx.send(Llega::Archivo(to, file));
            ctx.request_repaint();
        });
    }

    fn atender(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.llega.try_recv() {
            match m {
                Llega::Mini(key, img) => {
                    let pixels = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img);
                    let tex = ctx.load_texture(&key, pixels, egui::TextureOptions::LINEAR);
                    self.minis.insert(key, Some(tex));
                }
                Llega::Archivo(to, result) => {
                    self.ocupado = false;
                    match result {
                        Ok(None) => {}
                        Ok(Some(name)) => {
                            self.doc.trajo(&name);
                            self.recibir(to, name);
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
            }
        }
    }

    fn recibir(&mut self, to: Destino, name: String) {
        self.doc.ya();
        match to {
            Destino::Capa => {
                let mut capa = tabla("tipo = \"imagen\"");
                capa.insert("archivo".into(), name.clone().into());
                if let Ok(a) = vitral::asset::Asset::load(&self.doc.dir.join(&name)) {
                    let area = encajar(a.canvas.map(|v| v as f32), self.doc.tamano());
                    capa.insert("area".into(), Value::Array(area.iter().map(|v| real(v.round() as f64)).collect()));
                }
                self.elegida = Some(self.doc.agregar(capa));
            }
            Destino::Animacion(capa) => {
                let mut state = tabla("cuando = \"musica\"");
                state.insert("archivo".into(), name.into());
                if let Some(Value::Array(a)) = self.doc.capa_mut(capa).and_then(|c| c.get_mut("estado")) {
                    a.push(Value::Table(state));
                }
            }
            Destino::Campo(capa, state, key, at) => {
                let Some(mut t) = self.doc.capa_mut(capa) else { return };
                if let Some(i) = state {
                    let Some(s) = t.get_mut("estado").and_then(|e| e.get_mut(i)).and_then(Value::as_table_mut) else { return };
                    t = s;
                }
                match (at, t.get_mut(key)) {
                    (Some(i), Some(Value::Array(a))) if i < a.len() => a[i] = name.into(),
                    (Some(_), Some(Value::Array(a))) => a.push(name.into()),
                    _ => drop(t.insert(key.into(), name.into())),
                }
            }
        }
        self.doc.ya();
    }

    pub fn pintar(&mut self, ui: &mut Ui, t: Tema, vista: &mut Vista) -> Salida {
        let ctx = ui.ctx().clone();
        self.atender(&ctx);
        let mut out = Salida::default();
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.doc.sucio() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                (self.ventana, self.cerrar_todo) = (Ventana::Salir, true);
            } else {
                self.doc.descartar();
            }
        }
        if self.ocupado {
            // El archivo que se está eligiendo va a una capa por su número: nada se puede mover hasta que llegue.
            ui.disable();
        } else if self.ventana == Ventana::Ninguna {
            self.teclas(&ctx, &mut out);
        }

        let bar = egui::Frame::new().fill(t.barra).inner_margin(egui::Margin::symmetric(14, 9));
        egui::Panel::top("editor-barra").frame(bar).show(ui, |ui| self.barra(ui, t, vista, &mut out));
        // A la derecha, el sitio de la barra de desplazamiento, para que no pise los controles.
        let side = egui::Frame::new().fill(t.barra).inner_margin(egui::Margin { left: 12, right: 2, top: 10, bottom: 10 });
        let room = |ui: &mut Ui| ui.set_width(ui.available_width() - 10.);
        if ui.available_width() >= ANCHO {
            egui::Panel::left("editor-capas").exact_size(250.).resizable(false).frame(side).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    room(ui);
                    self.capas(ui, t);
                });
            });
            egui::Panel::right("editor-opciones").exact_size(LADO).resizable(false).frame(side).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt(self.elegida).auto_shrink(false).show(ui, |ui| {
                    room(ui);
                    self.opciones(ui, t);
                });
            });
        } else {
            egui::Panel::right("editor-todo").exact_size(LADO).resizable(false).frame(side).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    room(ui);
                    self.capas(ui, t);
                    ui.add_space(10.);
                    ui.separator();
                    self.opciones(ui, t);
                });
            });
        }
        if let Some(name) = self.codigo.clone() {
            let frame = egui::Frame::new().fill(t.barra).inner_margin(egui::Margin::symmetric(14, 10));
            egui::Panel::bottom("editor-codigo").default_size(280.).size_range(160.0..=520.).resizable(true).frame(frame).show(ui, |ui| self.escribir(ui, t, &name));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(t.fondo).inner_margin(16)).show(ui, |ui| self.lienzo(ui, t, vista));

        match self.ventana {
            Ventana::Catalogo => self.catalogo(&ctx, t),
            Ventana::Salir => self.salir(&ctx, t, &mut out),
            Ventana::Ninguna => {}
        }
        self.doc.asentar(self.arrastre.is_none() && !ctx.input(|i| i.pointer.any_down()));
        // El código se prueba al dejar de escribir; lo demás, al momento.
        let writing = self.codigo.is_some() && self.doc.por_asentar() && self.doc.hace() < Duration::from_millis(300);
        if !writing {
            vista.mostrar(&self.doc.ahora, &self.doc.dir);
        }
        let calm = ctx.input(|i| i.focused);
        ctx.request_repaint_after(Duration::from_millis(if calm { 33 } else { 100 }));
        if out.cerrar {
            self.doc.descartar();
            if self.cerrar_todo {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        out
    }

    fn guardar(&mut self, poner: bool, out: &mut Salida) -> bool {
        match self.doc.guardar() {
            Ok(id) => {
                self.error = None;
                self.di(if poner { "Guardado y puesto de fondo" } else { "Guardado" });
                out.guardado = Some((id, poner));
                true
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }

    fn salir_o_preguntar(&mut self, out: &mut Salida) {
        if self.doc.sucio() {
            (self.ventana, self.cerrar_todo) = (Ventana::Salir, false);
        } else {
            out.cerrar = true;
        }
    }

    fn deshacer(&mut self, atras: bool) {
        if atras { self.doc.deshacer() } else { self.doc.rehacer() }
        self.elegida = self.elegida.filter(|i| *i < self.doc.capas().len());
        self.codigo = self.codigo.take().filter(|c| self.doc.codigo(c).is_ok());
    }

    fn teclas(&mut self, ctx: &egui::Context, out: &mut Salida) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
            self.guardar(false, out);
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let key = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || key(Modifiers::COMMAND, Key::Y) {
            self.deshacer(false);
        } else if key(Modifiers::COMMAND, Key::Z) {
            self.deshacer(true);
        }
        let Some(i) = self.elegida else { return };
        if key(Modifiers::NONE, Key::Delete) {
            self.quitar(i);
        } else if key(Modifiers::COMMAND, Key::D) {
            self.duplicar(i);
        } else if key(Modifiers::NONE, Key::Escape) {
            self.elegida = None;
        }
    }

    fn quitar(&mut self, i: usize) {
        self.doc.ya();
        self.doc.quitar(i);
        self.doc.ya();
        self.elegida = None;
        self.di("Capa eliminada. Ctrl+Z la devuelve");
    }

    fn duplicar(&mut self, i: usize) {
        self.doc.ya();
        self.elegida = self.doc.duplicar(i);
        self.doc.ya();
    }

    fn barra(&mut self, ui: &mut Ui, t: Tema, vista: &mut Vista, out: &mut Salida) {
        // Si no cabe en un renglón, los controles de la vista previa bajan al segundo.
        let wide = ui.available_width() >= 900.;
        ui.horizontal(|ui| {
            ui.set_height(40.);
            if ui.button(corta(icono::ARROW_LEFT, "Fondos")).clicked() {
                self.salir_o_preguntar(out);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(t.principal("Poner de fondo".into())).on_hover_text("Guarda y lo pone en tu escritorio").clicked() {
                    self.guardar(true, out);
                }
                let dirty = self.doc.sucio() || self.doc.id.is_none();
                if ui.add_enabled(dirty, egui::Button::new(if dirty { "Guardar" } else { "Guardado" }).min_size(vec2(96., 40.))).on_hover_text("Ctrl+S").clicked() {
                    self.guardar(false, out);
                }
                if wide {
                    ui.add_space(4.);
                    ui.allocate_ui_with_layout(vec2(376., 40.), Layout::left_to_right(Align::Center), |ui| self.controles(ui, t, vista));
                }
                let mut name = self.doc.nombre().to_string();
                let edit = egui::TextEdit::singleline(&mut name).hint_text("Nombre del fondo").margin(vec2(10., 9.)).desired_width(ui.available_width() - 20.);
                let r = ui.add(edit);
                r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Nombre del fondo"));
                if r.changed() {
                    self.doc.ahora.tabla.insert("nombre".into(), name.into());
                }
            });
        });
        if !wide {
            ui.horizontal(|ui| self.controles(ui, t, vista));
        }
    }

    fn controles(&mut self, ui: &mut Ui, t: Tema, vista: &mut Vista) {
        let (back, forward) = self.doc.puede();
        if t.icono(ui, icono::ARROW_COUNTER_CLOCKWISE, "Deshacer", back) {
            self.deshacer(true);
        }
        if t.icono(ui, icono::ARROW_CLOCKWISE, "Rehacer", forward) {
            self.deshacer(false);
        }
        let sounds = [(Sonido::Silencio, "En silencio"), (Sonido::Musica, "Con música"), (Sonido::Fiesta, "Música fuerte"), (Sonido::Real, "Lo que suena")];
        let now = sounds.iter().find(|s| s.0 == vista.sonido).unwrap().1;
        let list = egui::ComboBox::from_id_salt("sonido").width(168.).selected_text(corta(icono::MUSIC_NOTE, now)).show_ui(ui, |ui| {
            for (kind, name) in sounds {
                if t.renglon(ui, vista.sonido == kind, name) {
                    vista.sonido = kind;
                }
            }
        });
        list.response.on_hover_text("Qué música se imagina la vista previa");
        let (icon, name) = if self.probar { (icono::STOP, "Terminar") } else { (icono::PLAY, "Probar") };
        let button = if self.probar { t.principal(corta(icon, name)) } else { egui::Button::new(corta(icon, name)) }.min_size(vec2(112., 40.));
        if ui.add(button).on_hover_text("El ratón actúa como en el escritorio").clicked() {
            self.probar = !self.probar;
            self.arrastre = None;
        }
    }

    fn capas(&mut self, ui: &mut Ui, t: Tema) {
        ui.horizontal(|ui| {
            ui.label(fuerte("Capas", 17.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.ocupado {
                    ui.add(egui::Spinner::new().size(18.).color(t.acento));
                } else if ui.add(t.principal(corta(icono::PLUS, "Agregar"))).clicked() {
                    self.abrir_catalogo(ui.ctx());
                }
            });
        });
        ui.add_space(4.);
        if self.doc.capas().is_empty() {
            t.nota(ui, "Todavía no hay nada. Usa «Agregar» para poner una imagen, un efecto o texto.");
        }
        ui.spacing_mut().item_spacing.y = 3.;
        let mut hide = None;
        // Arriba en la lista es adelante en el fondo, como en cualquier editor de imágenes.
        for i in (0..self.doc.capas().len()).rev() {
            let Some(capa) = self.doc.capa(i) else { continue };
            let (icon, _, _) = campos::de(documento::tipo(capa));
            let (name, hidden) = (nombre_de(capa), capa.get("oculta").and_then(Value::as_bool) == Some(true));
            let on = self.elegida == Some(i);
            let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::click());
            r.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, format!("Capa {name}")));
            if on || r.hovered() {
                ui.painter().rect_filled(rect, CornerRadius::same(8), if on { mix(t.barra, t.acento, 0.18) } else { mix(t.barra, t.texto, 0.07) });
            }
            t.foco(ui, &r, rect.shrink(2.), 8);
            let color = if hidden { t.tenue } else if on { t.acento_texto } else { t.texto };
            ui.painter().text(rect.left_center() + vec2(10., 0.), egui::Align2::LEFT_CENTER, icon, egui::FontId::proportional(18.), color);
            let mut row = ui.new_child(egui::UiBuilder::new().id_salt(i).max_rect(Rect::from_min_max(rect.min + vec2(38., 0.), rect.max - vec2(3., 0.))).layout(Layout::right_to_left(Align::Center)));
            row.style_mut().interaction.selectable_labels = false;
            let (eye, verb) = if hidden { (icono::EYE_SLASH, "Mostrar") } else { (icono::EYE, "Ocultar") };
            if t.icono(&mut row, eye, &format!("{verb} {name}"), true) {
                hide = Some((i, !hidden));
            }
            row.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(&name).size(14.).color(color)).truncate()));
            if r.clicked() {
                self.elegida = if on { None } else { Some(i) };
            }
        }
        if let Some((i, hidden)) = hide {
            let capa = self.doc.capa_mut(i).unwrap();
            if hidden { drop(capa.insert("oculta".into(), true.into())) } else { drop(capa.remove("oculta")) }
        }
    }

    fn opciones(&mut self, ui: &mut Ui, t: Tema) {
        ui.spacing_mut().item_spacing.y = 6.;
        match self.elegida.filter(|i| self.doc.capa(*i).is_some()) {
            Some(i) => self.de_capa(ui, t, i),
            None => self.de_fondo(ui, t),
        }
    }

    fn de_fondo(&mut self, ui: &mut Ui, t: Tema) {
        ui.label(fuerte("El fondo", 17.));
        t.nota(ui, "Elige una capa para cambiarla, o arrástrala en la vista previa.");
        ui.add_space(8.);
        ui.label(RichText::new("Tamaño del lienzo").size(14.));
        let mut size = self.doc.tamano().map(f64::from);
        if campos::pareja(ui, &["ancho", "alto"], &mut size, 64.0..=7680.) {
            self.doc.ahora.tabla.insert("tamano".into(), Value::Array(size.iter().map(|v| real(v.round())).collect()));
        }
        let mut sharp = self.doc.ahora.tabla.get("pixelado").and_then(Value::as_bool) == Some(true);
        if t.fila(ui, "Pixel art", "Las imágenes chicas se agrandan con los píxeles nítidos.", &mut sharp) {
            self.doc.ahora.tabla.insert("pixelado".into(), sharp.into());
        }
        ui.add_space(8.);
        let all: Vec<usize> = (0..self.doc.capas().len()).collect();
        if ui.add_enabled(!all.is_empty(), egui::Button::new("Guardar todo como pieza")).on_hover_text("Para usar todas estas capas juntas en otro fondo").clicked() {
            self.hacer_pieza(self.doc.nombre().to_string(), &all);
        }
    }

    fn hacer_pieza(&mut self, name: String, cuales: &[usize]) {
        match self.doc.guardar_pieza(&name, cuales) {
            Ok(()) => self.di(format!("«{name}» ya está en «Agregar», en tus piezas")),
            Err(e) => self.error = Some(format!("No se pudo guardar la pieza: {e}")),
        }
    }

    fn de_capa(&mut self, ui: &mut Ui, t: Tema, i: usize) {
        let mut capa = self.doc.capa(i).unwrap().clone();
        let kind = documento::tipo(&capa).to_string();
        let (icon, title, fields) = campos::de(&kind);
        ui.label(fuerte(corta(icon, title), 17.));
        let (mut up, mut down, mut copy, mut out, mut piece) = (false, false, false, false, false);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            up = t.icono(ui, icono::ARROW_UP, "Traer adelante", i + 1 < self.doc.capas().len());
            down = t.icono(ui, icono::ARROW_DOWN, "Llevar atrás", i > 0);
            copy = t.icono(ui, icono::COPY, "Duplicar", true);
            piece = t.icono(ui, icono::PUZZLE_PIECE, "Guardar como pieza", true);
            out = t.icono(ui, icono::TRASH, "Eliminar la capa", true);
        });
        let id = ui.label(RichText::new("Nombre").size(14.)).id;
        let mut name = capa.get("nombre").and_then(Value::as_str).unwrap_or_default().to_string();
        if ui.add(egui::TextEdit::singleline(&mut name).hint_text(nombre_de(&capa)).desired_width(f32::INFINITY).margin(vec2(10., 8.))).labelled_by(id).changed() {
            if name.is_empty() { drop(capa.remove("nombre")) } else { drop(capa.insert("nombre".into(), name.into())) }
        }
        let signals = self.doc.senales();
        let mut asks = None;
        for f in campos::del_grupo(fields, "") {
            asks = campos::campo(ui, t, f, &mut capa, &signals).or(asks);
        }
        // Al activar el reloj, un texto cualquiera no dice la hora: se cambia por ella.
        let clock = |c: &Table| c.get("reloj").and_then(Value::as_bool) == Some(true);
        if clock(&capa) && !self.doc.capa(i).is_some_and(clock) && !capa.get("texto").and_then(Value::as_str).is_some_and(|t| t.contains('%')) {
            capa.insert("texto".into(), "%H:%M".into());
        }
        if kind == "efecto" {
            let file = capa.get("archivo").and_then(Value::as_str).unwrap_or_default().to_string();
            let result = self.doc.codigo(&file).and_then(|code| campos::ajustes(ui, &code, &mut capa));
            if let Err(e) = result {
                ui.label(RichText::new(e).size(13.).color(t.error));
            }
            ui.add_space(4.);
            if ui.button(corta(icono::CODE, "Editar el código")).clicked() {
                self.codigo = Some(file);
            }
        }
        if kind == "personaje" {
            asks = self.animaciones(ui, t, i, &mut capa, &signals).or(asks);
        }
        self.posicion(ui, i, &kind, &mut capa);
        for group in GRUPOS.iter().skip(1) {
            if campos::del_grupo(fields, group).next().is_some() {
                egui::CollapsingHeader::new(fuerte(*group, 14.5)).id_salt((*group, kind.as_str())).show_unindented(ui, |ui| {
                    for f in campos::del_grupo(fields, group) {
                        asks = campos::campo(ui, t, f, &mut capa, &signals).or(asks.take());
                    }
                });
            }
        }
        if Some(&capa) != self.doc.capa(i) {
            *self.doc.capa_mut(i).unwrap() = capa.clone();
        }
        if let Some(Pide::Archivo(key, at)) = asks {
            self.elegir(ui.ctx(), Destino::Campo(i, None, key, at), Cut::Nothing);
        }
        if up || down {
            let other = if up { i + 1 } else { i - 1 };
            self.doc.ya();
            if self.doc.intercambiar(i, other) {
                self.elegida = Some(other);
            }
            self.doc.ya();
        }
        if copy {
            self.duplicar(i);
        }
        if piece {
            self.hacer_pieza(nombre_de(&capa), &[i]);
        }
        if out {
            self.quitar(i);
        }
    }

    fn animaciones(&mut self, ui: &mut Ui, t: Tema, i: usize, capa: &mut Table, signals: &[String]) -> Option<Pide> {
        ui.add_space(6.);
        ui.label(fuerte("Animaciones", 14.5));
        t.nota(ui, "Con varias iguales, va alternando entre ellas.");
        let mut out = None;
        let states = capa.get_mut("estado").and_then(Value::as_array_mut)?;
        // Sin una para la calma el motor no sabe qué mostrar.
        let calm = states.iter().filter(|s| s.get("cuando").and_then(Value::as_str) == Some("reposo")).count();
        for (n, s) in states.iter_mut().enumerate() {
            let Some(s) = s.as_table_mut() else { continue };
            let rest = s.get("cuando").and_then(Value::as_str) == Some("reposo");
            let file = s.get("archivo").and_then(Value::as_str).unwrap_or_default().split('.').next().unwrap_or_default().to_string();
            egui::CollapsingHeader::new(RichText::new(format!("{}. {file}", n + 1)).size(14.)).id_salt(("estado", n)).show(ui, |ui| {
                for f in ESTADO {
                    if let Some(Pide::Archivo(key, _)) = campos::campo(ui, t, f, s, signals) {
                        self.elegir(ui.ctx(), Destino::Campo(i, Some(n), key, None), Cut::Nothing);
                    }
                }
                let last = rest && calm == 1;
                let r = ui.add_enabled(!last, egui::Button::new(corta(icono::TRASH, "Quitar")));
                if r.on_disabled_hover_text("Hace falta al menos una «En calma»").clicked() {
                    out = Some(n);
                }
            });
        }
        if let Some(n) = out {
            states.remove(n);
        }
        if ui.button(corta(icono::PLUS, "Agregar animación")).clicked() {
            self.elegir(ui.ctx(), Destino::Animacion(i), Cut::Nothing);
        }
        None
    }

    /// Posición y tamaño en números: lo mismo que arrastrar, para quien no puede o quiere ser exacto.
    fn posicion(&mut self, ui: &mut Ui, i: usize, kind: &str, capa: &mut Table) {
        let Some(now) = self.cajas.get(i).copied().flatten().filter(|_| documento::se_mueve(kind)) else { return };
        ui.add_space(6.);
        ui.label(fuerte("Posición y tamaño", 14.5));
        let mut v = now.map(f64::from);
        let moved = campos::pareja(ui, &["x", "y"], &mut v[..2], -20000.0..=20000.);
        let (w, h) = (v[2], v[3]);
        let sized = campos::pareja(ui, &["ancho", "alto"], &mut v[2..], 4.0..=20000.);
        if sized && documento::proporcional(kind) {
            if v[2] != w { v[3] = h * v[2] / w } else { v[2] = w * v[3] / h }
        }
        let mut to = v.map(|v| v as f32);
        let mut set = moved || sized;
        ui.horizontal_wrapped(|ui| {
            let [w, h] = self.doc.tamano();
            if matches!(kind, "imagen" | "efecto") && ui.button("Llenar").on_hover_text("Cubre todo el fondo").clicked() {
                let k = if kind == "efecto" { [w / now[2], h / now[3]] } else { [(w / now[2]).max(h / now[3]); 2] };
                let size = [now[2] * k[0], now[3] * k[1]];
                (to, set) = ([(w - size[0]) / 2., (h - size[1]) / 2., size[0], size[1]], true);
            }
            if ui.button("Centrar").clicked() {
                (to, set) = ([(w - now[2]) / 2., (h - now[3]) / 2., now[2], now[3]], true);
            }
        });
        if set {
            *capa = documento::llevar(capa, now, to);
        }
    }

    fn escribir(&mut self, ui: &mut Ui, t: Tema, name: &str) {
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(fuerte(corta(icono::CODE, name), 15.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| close = ui.button("Cerrar").clicked());
        });
        match self.doc.codigo(name) {
            Ok(mut code) => {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    let edit = egui::TextEdit::multiline(&mut code).code_editor().desired_width(f32::INFINITY).desired_rows(12);
                    let r = ui.add(edit);
                    r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Código del efecto"));
                    if r.changed() {
                        self.doc.ahora.codigos.insert(name.into(), code);
                    }
                });
            }
            Err(e) => drop(ui.label(RichText::new(e).color(t.error))),
        }
        if close {
            self.codigo = None;
        }
    }

    fn lienzo(&mut self, ui: &mut Ui, t: Tema, vista: &mut Vista) {
        let [w, h] = self.doc.tamano();
        let error = self.error.clone().or(vista.error().filter(|_| vista.al_dia(&self.doc.ahora)));
        if let Some(e) = error {
            let frame = egui::Frame::new().fill(mix(t.fondo, t.error, 0.12)).stroke(Stroke::new(1., t.error)).corner_radius(10).inner_margin(12);
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical().max_height(110.).show(ui, |ui| ui.add(egui::Label::new(corta(icono::WARNING, &e)).wrap()));
                if self.error.is_some() && ui.button("Cerrar").clicked() {
                    self.error = None;
                }
            });
        }
        let note = if self.probar { "Estás probando: el ratón actúa como en el escritorio." } else { "Arrastra para mover y usa las esquinas para agrandar. Con las flechas se mueve de a un píxel." };
        t.nota(ui, note);
        let room = ui.available_rect_before_wrap();
        let k = (room.width() / w).min(room.height() / h).max(0.01);
        let rect = Rect::from_center_size(pos2(room.center().x, room.top() + h * k / 2.), vec2(w, h) * k);
        let r = ui.allocate_rect(rect, Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Vista previa"));
        ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
        vista.pintar(ui, rect);
        self.cajas = (0..self.doc.capas().len()).map(|i| vista.caja(i)).collect();
        let to_scene = |p: Pos2| [(p.x - rect.left()) / k, (p.y - rect.top()) / k];
        if self.probar {
            vista.raton(r.hover_pos().map(to_scene));
            if let Some(p) = r.interact_pointer_pos().filter(|_| r.clicked()) {
                match vista.clic(to_scene(p)) {
                    Some(vitral::scene::Action::PausarMusica) => self.di("En el escritorio, esto pausa la música"),
                    Some(vitral::scene::Action::SiguienteCancion) => self.di("En el escritorio, esto pasa a la siguiente canción"),
                    None => {}
                }
            }
        } else {
            vista.raton(None);
            self.mano(ui, t, vista, &r, rect, k);
        }
        ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1., if self.probar { t.acento } else { t.borde }), StrokeKind::Outside);
        self.mensaje(ui, t, rect);
    }

    /// Elegir, mover y agrandar capas sobre la vista previa.
    fn mano(&mut self, ui: &mut Ui, t: Tema, vista: &Vista, r: &egui::Response, rect: Rect, k: f32) {
        let to_scene = |p: Pos2| [(p.x - rect.left()) / k, (p.y - rect.top()) / k];
        let to_screen = |[x, y, w, h]: [f32; 4]| Rect::from_min_size(rect.min + vec2(x, y) * k, vec2(w, h) * k);
        let size = self.doc.tamano();
        let movable = |d: &Documento, i: usize| d.capa(i).is_some_and(|c| documento::se_mueve(documento::tipo(c)));
        let corner = |b: Rect, p: Pos2| {
            let all = [[0, 0], [1, 0], [0, 1], [1, 1]];
            all.into_iter().find(|c| Rect::from_center_size(esquina(b, *c), egui::Vec2::splat(ESQUINA * 2. + 10.)).contains(p))
        };
        let selected = self.elegida.filter(|i| movable(&self.doc, *i)).and_then(|i| Some((i, vista.caja(i)?)));

        let press = ui.input(|i| i.pointer.press_origin());
        let hover = r.hover_pos().and_then(|p| selected.and_then(|(_, b)| corner(to_screen(b), p)));
        if let Some(c) = hover.or(self.arrastre.as_ref().and_then(|a| a.esquina)) {
            ui.set_cursor_icon(if c[0] == c[1] { egui::CursorIcon::ResizeNwSe } else { egui::CursorIcon::ResizeNeSw });
        }
        if let Some(p) = press.filter(|_| r.drag_started()) {
            let grabbed = selected.and_then(|(i, b)| Some((i, b, corner(to_screen(b), p)?)));
            // Lo que ya está elegido se puede tomar aunque tenga algo adelante.
            let keep = selected.filter(|(_, b)| to_screen(*b).contains(p));
            let hit = grabbed.map(|(i, b, c)| (i, b, Some(c))).or(keep.map(|(i, b)| (i, b, None))).or_else(|| {
                let i = self.bajo(vista, to_scene(p))?;
                let b = vista.caja(i)?;
                self.elegida = Some(i);
                // Lo que cubre todo solo se elige: moverlo sin querer desarma el fondo.
                (movable(&self.doc, i) && !cubre(b, size)).then_some((i, b, None))
            });
            if let Some((capa, caja, esquina)) = hit {
                self.doc.ya();
                self.arrastre = Some(Arrastre { capa, esquina, original: self.doc.capa(capa).unwrap().clone(), caja, desde: to_scene(p) });
            }
        }
        if let (Some(a), Some(p)) = (&self.arrastre, r.interact_pointer_pos().filter(|_| r.dragged())) {
            let now = to_scene(p);
            let by = [now[0] - a.desde[0], now[1] - a.desde[1]];
            let fixed = documento::proporcional(documento::tipo(&a.original)) != ui.input(|i| i.modifiers.shift);
            let (to, guides) = match a.esquina {
                None => pegar([a.caja[0] + by[0], a.caja[1] + by[1], a.caja[2], a.caja[3]], size, IMAN / k),
                Some(c) => (agrandar(a.caja, c, by, fixed), [None; 2]),
            };
            let (i, new) = (a.capa, documento::llevar(&a.original, a.caja, to));
            self.guias = guides;
            if let Some(c) = self.doc.capa_mut(i) {
                *c = new;
            }
        }
        if r.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
            if self.arrastre.take().is_some() {
                self.doc.ya();
            }
            self.guias = [None; 2];
        }
        if let Some(p) = r.interact_pointer_pos().filter(|_| r.clicked()) {
            self.elegida = self.bajo(vista, to_scene(p));
        }
        if let Some((i, b)) = selected.filter(|_| ui.is_enabled() && !ui.ctx().egui_wants_keyboard_input()) {
            let step = if ui.input(|i| i.modifiers.shift) { 10. } else { 1. };
            let press = |k| ui.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, k) + i.count_and_consume_key(Modifiers::SHIFT, k)) as f32 * step;
            let by = [press(Key::ArrowRight) - press(Key::ArrowLeft), press(Key::ArrowDown) - press(Key::ArrowUp)];
            if by != [0.; 2] {
                let new = documento::llevar(self.doc.capa(i).unwrap(), b, [b[0] + by[0], b[1] + by[1], b[2], b[3]]);
                *self.doc.capa_mut(i).unwrap() = new;
            }
        }

        let p = ui.painter().with_clip_rect(rect.expand(ESQUINA + 2.));
        for (axis, guide) in self.guias.iter().enumerate() {
            if let Some(v) = guide {
                let line = Stroke::new(1., t.acento);
                if axis == 0 { p.vline(rect.left() + v * k, rect.y_range(), line) } else { p.hline(rect.x_range(), rect.top() + v * k, line) };
            }
        }
        let over = r.hover_pos().filter(|_| self.arrastre.is_none() && hover.is_none()).and_then(|p| self.bajo(vista, to_scene(p))).filter(|i| self.elegida != Some(*i));
        if let Some(b) = over.and_then(|i| vista.caja(i)) {
            p.rect_stroke(to_screen(b), CornerRadius::ZERO, Stroke::new(1., t.acento.gamma_multiply(0.6)), StrokeKind::Inside);
        }
        if let Some((_, b)) = selected {
            let b = to_screen(b);
            // Doble línea: se distingue sobre fondos claros y oscuros.
            p.rect_stroke(b, CornerRadius::ZERO, Stroke::new(3., Color32::from_black_alpha(140)), StrokeKind::Middle);
            p.rect_stroke(b, CornerRadius::ZERO, Stroke::new(1.5, t.acento), StrokeKind::Middle);
            for c in [[0, 0], [1, 0], [0, 1], [1, 1]] {
                let handle = Rect::from_center_size(esquina(b, c), egui::Vec2::splat(ESQUINA * 2.));
                p.rect(handle, CornerRadius::same(3), Color32::WHITE, Stroke::new(1.5, t.acento), StrokeKind::Inside);
            }
        }
    }

    /// La capa de más adelante en ese punto. Primero lo que se ve, luego zonas y partículas, y al final lo que cubre todo.
    fn bajo(&self, vista: &Vista, p: [f32; 2]) -> Option<usize> {
        let size = self.doc.tamano();
        let inside = |b: &[f32; 4]| p[0] >= b[0] && p[0] < b[0] + b[2] && p[1] >= b[1] && p[1] < b[1] + b[3];
        let all: Vec<_> = (0..self.doc.capas().len()).rev().filter_map(|i| Some((i, vista.caja(i).filter(inside)?))).collect();
        let rank = |(i, b): &&(usize, [f32; 4])| {
            let faint = self.doc.capa(*i).is_some_and(|c| matches!(documento::tipo(c), "boton" | "particulas" | "luz"));
            if cubre(*b, size) { 2 } else { faint as u8 }
        };
        // Con el mismo rango gana la primera, que es la de más adelante.
        all.iter().min_by_key(rank).map(|(i, _)| *i)
    }

    fn mensaje(&mut self, ui: &mut Ui, t: Tema, rect: Rect) {
        let Some((text, since)) = &self.aviso else { return };
        if since.elapsed() > Duration::from_secs(4) {
            self.aviso = None;
            return;
        }
        let galley = egui::WidgetText::from(RichText::new(corta(icono::CHECK, text)).color(t.fondo)).into_galley(ui, Some(egui::TextWrapMode::Truncate), rect.width() - 60., egui::TextStyle::Body);
        let at = Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 34.), galley.size() + vec2(32., 20.));
        ui.painter().rect_filled(at, CornerRadius::same(10), t.texto);
        ui.painter().galley(at.min + vec2(16., 10.), galley, t.fondo);
    }

    fn abrir_catalogo(&mut self, ctx: &egui::Context) {
        self.ventana = Ventana::Catalogo;
        self.piezas = catalogo();
        let new: Vec<Pieza> = self.piezas.iter().filter(|p| !self.minis.contains_key(&clave(p))).cloned().collect();
        self.minis.extend(new.iter().map(|p| (clave(p), None)));
        let (tx, ctx) = (self.envia.clone(), ctx.clone());
        // De a una, para no cargar el equipo.
        thread::spawn(move || {
            for p in new {
                match sistema::miniatura(&p.dir, &clave(&p), &["musica", "3"]) {
                    Ok(img) => drop(tx.send(Llega::Mini(clave(&p), img))),
                    Err(e) => eprintln!("vitral-panel: {}: {e}", p.nombre),
                }
                ctx.request_repaint();
            }
        });
    }

    pub fn catalogo(&mut self, ctx: &egui::Context, t: Tema) {
        let screen = ctx.content_rect().size();
        let size = vec2((screen.x - 80.).min(880.), (screen.y - 140.).min(640.));
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(20);
        let mut done = false;
        let modal = egui::Modal::new(egui::Id::unique("catalogo")).frame(frame).show(ctx, |ui| {
            ui.set_width(size.x);
            ui.horizontal(|ui| {
                ui.label(fuerte("Agregar al fondo", 20.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| done = t.icono(ui, icono::X, "Cerrar", true));
            });
            ui.add_space(6.);
            egui::ScrollArea::vertical().max_height(size.y).min_scrolled_height(size.y - 60.).auto_shrink(false).show(ui, |ui| {
                ui.set_width(ui.available_width() - 12.);
                ui.label(fuerte("Lo tuyo", 15.));
                let own: [(&str, &str, &str); 8] = [
                    (icono::IMAGE, "Imagen o GIF", "PNG, JPG, WebP o SVG"),
                    (icono::SCISSORS, "GIF sin fondo", "Le quita el fondo blanco"),
                    (icono::TEXT_T, "Texto", "Lo que quieras escribir"),
                    (icono::PERSON_SIMPLE_RUN, "Personaje", "Cambia de animación con la música y los clics"),
                    (icono::SUN, "Luz", "Un resplandor que late"),
                    (icono::SPARKLE, "Partículas", "Destellos con cada golpe"),
                    (icono::CURSOR_CLICK, "Zona de clic", "Pausa la música, etc."),
                    (icono::CODE, "Efecto con código", "Escribe el tuyo en GLSL"),
                ];
                let mut chosen = None;
                rejilla(ui, own.len(), |ui, n, w| {
                    let (icon, name, note) = own[n];
                    if t.opcion_icono(ui, vec2(w, 72.), icon, name, note) {
                        chosen = Some(n);
                    }
                });
                if let Some(n) = chosen {
                    done = true;
                    self.propio(ui.ctx(), n);
                }
                let mut piece = None;
                for (key, title) in SECCIONES {
                    // Un grupo desconocido, de una pieza ajena, cae con las tuyas.
                    let known = |g: &str| SECCIONES.iter().any(|s| s.0 == g);
                    let all: Vec<&Pieza> = self.piezas.iter().filter(|p| p.grupo == key || key == "mias" && !known(&p.grupo)).collect();
                    if all.is_empty() {
                        continue;
                    }
                    ui.add_space(12.);
                    ui.label(fuerte(title, 15.));
                    rejilla(ui, all.len(), |ui, n, w| {
                        if self.tarjeta(ui, t, all[n], w) {
                            piece = Some(all[n].clone());
                        }
                    });
                }
                if let Some(p) = piece {
                    done = true;
                    self.doc.ya();
                    match self.doc.pieza(&p.dir) {
                        Ok(i) => self.elegida = Some(i).filter(|i| self.doc.capa(*i).is_some()),
                        Err(e) => self.error = Some(e),
                    }
                    self.doc.ya();
                }
                ui.add_space(12.);
                ui.horizontal_wrapped(|ui| {
                    if ui.button(corta(icono::FOLDER_OPEN, "Abrir la carpeta de piezas")).clicked() {
                        let dir = vitral::config::piezas();
                        let _ = std::fs::create_dir_all(&dir);
                        sistema::abrir_carpeta(&dir);
                    }
                    t.nota(ui, "Cada carpeta que pongas ahí aparece en esta lista.");
                });
            });
        });
        if done || modal.should_close() {
            self.ventana = Ventana::Ninguna;
        }
    }

    fn tarjeta(&self, ui: &mut Ui, t: Tema, p: &Pieza, width: f32) -> bool {
        let picture = width * 9. / 16.;
        let text = |s: RichText, ui: &Ui| egui::WidgetText::from(s).into_galley(ui, Some(egui::TextWrapMode::Truncate), width - 20., egui::TextStyle::Body);
        let name = text(fuerte(&p.nombre, 14.), ui);
        let mut about = egui::text::LayoutJob::simple(p.descripcion.clone(), egui::FontId::proportional(12.5), t.tenue, width - 20.);
        about.wrap.max_rows = 2;
        let about = ui.fonts_mut(|f| f.layout_job(about));
        let (rect, r) = ui.allocate_exact_size(vec2(width, picture + 70.), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Agregar {}: {}", p.nombre, p.descripcion)));
        let hot = r.hovered() || r.has_focus();
        let paint = ui.painter();
        paint.rect_filled(rect, CornerRadius::same(10), mix(t.tarjeta, t.texto, if hot { 0.1 } else { 0.04 }));
        let top = Rect::from_min_size(rect.min, vec2(width, picture));
        let round = CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 };
        match self.minis.get(&clave(p)) {
            Some(Some(tex)) => egui::Image::new(tex).corner_radius(round).paint_at(ui, top),
            _ => drop(paint.rect_filled(top, round, Color32::BLACK)),
        }
        ui.painter().rect_stroke(rect, CornerRadius::same(10), Stroke::new(1., if hot { t.tenue } else { t.borde }), StrokeKind::Inside);
        ui.painter().galley(pos2(rect.left() + 10., top.bottom() + 7.), name, t.texto);
        ui.painter().galley(pos2(rect.left() + 10., top.bottom() + 28.), about, t.tenue);
        t.foco(ui, &r, rect, 10);
        r.on_hover_text(&p.descripcion).clicked()
    }

    /// Lo que se agrega sin partir de una pieza, en el orden del catálogo.
    fn propio(&mut self, ctx: &egui::Context, n: usize) {
        let [w, h] = self.doc.tamano();
        let at = |v: f32| v.round();
        let table = match n {
            0 => return self.elegir(ctx, Destino::Capa, Cut::Nothing),
            1 => return self.elegir(ctx, Destino::Capa, Cut::Holes),
            2 => tabla(&format!("tipo = \"texto\"\ntexto = \"Escribe aquí\"\nx = {}\ny = {}\nalto = {}\nalinear = \"centro\"", at(w / 2.), at(h * 0.42), at(h * 0.09))),
            4 => tabla(&format!("tipo = \"luz\"\ncentro = [{}, {}]\nradio = [{}, {}]\ncolor = [1.0, 0.75, 0.45]\nbase = 0.35\nfuerza = 0.5\ncon = \"graves\"", at(w / 2.), at(h / 2.), at(h * 0.35), at(h * 0.35))),
            6 => tabla(&format!("tipo = \"boton\"\nzona = [{}, {}, {}, {}]\naccion = \"pausar-musica\"", at(w * 0.42), at(h * 0.42), at(w * 0.16), at(h * 0.16))),
            _ => {
                let made = match n {
                    3 => self.archivo_base("personaje.svg", PERSONAJE).map(|f| tabla(&format!("tipo = \"personaje\"\nx = {}\ny = {}\nancho = {}\nzona = [{}, {}, {}, {}]\nrebote = 0.05\nestado = [{{ cuando = \"reposo\", archivo = \"{f}\" }}]", at(w / 2. - h * 0.2), at(h * 0.3), at(h * 0.4), at(w / 2. - h * 0.2), at(h * 0.3), at(h * 0.4), at(h * 0.4)))),
                    5 => self.archivo_base("destello.svg", DESTELLO).map(|f| tabla(&format!("tipo = \"particulas\"\narchivos = [\"{f}\"]\norigen = [{}, {}]\ndispersion = [{}, {}]\npor_segundo = 6.0\nsiempre = true\npor_golpe = 4\nvida = 2.5\nvelocidad = 90.0\nangulo = 90.0\nabanico = 360.0\ntamano = [18.0, 46.0]\ncolores = [[1.0, 0.9, 0.55], [0.7, 0.85, 1.0]]", at(w / 2.), at(h / 2.), at(w * 0.3), at(h * 0.3)))),
                    _ => self.doc.crear_codigo("mi-efecto", PLANTILLA).map(|f| {
                        self.codigo = Some(f.clone());
                        tabla(&format!("nombre = \"Mi efecto\"\ntipo = \"efecto\"\narchivo = \"{f}\""))
                    }),
                };
                match made {
                    Ok(t) => t,
                    Err(e) => return self.error = Some(e),
                }
            }
        };
        self.doc.ya();
        self.elegida = Some(self.doc.agregar(table));
        self.doc.ya();
    }

    fn archivo_base(&mut self, name: &str, svg: &str) -> Result<String, String> {
        if !self.doc.dir.join(name).exists() {
            std::fs::write(self.doc.dir.join(name), svg).map_err(|e| format!("{name}: {e}"))?;
            self.doc.trajo(name);
        }
        Ok(name.into())
    }

    fn salir(&mut self, ctx: &egui::Context, t: Tema, out: &mut Salida) {
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(22);
        let modal = egui::Modal::new(egui::Id::unique("salir")).frame(frame).show(ctx, |ui| {
            ui.set_width(400.);
            ui.label(fuerte("¿Guardar los cambios?", 18.));
            t.nota(ui, "Si sales sin guardar, lo que cambiaste se pierde.");
            ui.add_space(10.);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let save = ui.add(t.principal("Guardar".into())).clicked();
                let stay = ui.button("Seguir editando").clicked();
                (save, stay, ui.button(RichText::new("No guardar").color(t.error)).clicked())
            })
            .inner
        });
        let (save, stay, lose) = modal.inner;
        if save && self.guardar(false, out) || lose {
            out.cerrar = true;
        }
        if save || stay || lose || modal.should_close() {
            self.ventana = Ventana::Ninguna;
        }
        if stay || modal.should_close() {
            self.cerrar_todo = false;
        }
    }
}

const PERSONAJE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400"><ellipse cx="200" cy="372" rx="110" ry="14" fill="#000" opacity=".25"/><path d="M200 60c80 0 120 70 120 160s-40 150-120 150S80 310 80 220 120 60 200 60z" fill="#8fd6c4"/><circle cx="160" cy="190" r="16" fill="#24433c"/><circle cx="240" cy="190" r="16" fill="#24433c"/><path d="M165 245c20 22 50 22 70 0" stroke="#24433c" stroke-width="10" fill="none" stroke-linecap="round"/></svg>"##;
const DESTELLO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><path d="M32 2c3 20 10 27 30 30-20 3-27 10-30 30-3-20-10-27-30-30 20-3 27-10 30-30z" fill="#fff"/></svg>"##;

fn clave(p: &Pieza) -> String {
    format!("pieza-{}", p.dir.file_name().unwrap_or_default().to_string_lossy())
}

fn esquina(b: Rect, [x, y]: [usize; 2]) -> Pos2 {
    pos2(if x == 0 { b.left() } else { b.right() }, if y == 0 { b.top() } else { b.bottom() })
}

fn cubre([x, y, w, h]: [f32; 4], size: [f32; 2]) -> bool {
    x <= 1. && y <= 1. && x + w >= size[0] - 1. && y + h >= size[1] - 1.
}

/// Una foto grande cubre todo el fondo sin deformarse; una imagen chica queda al centro con su tamaño.
fn encajar([w, h]: [f32; 2], [cw, ch]: [f32; 2]) -> [f32; 4] {
    let big = w >= cw * 0.7 && h >= ch * 0.7;
    let k = if big { (cw / w).max(ch / h) } else { (cw * 0.6 / w).min(ch * 0.6 / h).min(1.) };
    [(cw - w * k) / 2., (ch - h * k) / 2., w * k, h * k]
}

/// Si el centro o un borde quedan cerca de los del lienzo, los iguala y dice dónde dibujar la guía.
fn pegar(b: [f32; 4], size: [f32; 2], near: f32) -> ([f32; 4], [Option<f32>; 2]) {
    let (mut to, mut guides) = (b, [None; 2]);
    for a in 0..2 {
        let (len, full) = (b[a + 2], size[a]);
        for (own, target) in [(len / 2., full / 2.), (0., 0.), (len, full)] {
            if guides[a].is_none() && (b[a] + own - target).abs() < near {
                (to[a], guides[a]) = (target - own, Some(target));
            }
        }
    }
    (to, guides)
}

fn agrandar(b: [f32; 4], corner: [usize; 2], by: [f32; 2], fixed: bool) -> [f32; 4] {
    let mut size = [0, 1].map(|a| (b[a + 2] + if corner[a] == 1 { by[a] } else { -by[a] }).max(8.));
    if fixed && b[2] > 0. && b[3] > 0. {
        let k = (size[0] / b[2]).max(size[1] / b[3]);
        size = [b[2] * k, b[3] * k];
    }
    // La esquina contraria se queda quieta.
    let at = [0, 1].map(|a| if corner[a] == 1 { b[a] } else { b[a] + b[a + 2] - size[a] });
    [at[0], at[1], size[0], size[1]]
}

/// Tarjetas en columnas parejas.
fn rejilla(ui: &mut Ui, n: usize, mut add: impl FnMut(&mut Ui, usize, f32)) {
    let gap = 12.;
    let columns = ((ui.available_width() + gap) / (190. + gap)).floor().max(1.) as usize;
    let width = (ui.available_width() + gap) / columns as f32 - gap;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        for row in (0..n).collect::<Vec<_>>().chunks(columns) {
            ui.horizontal(|ui| row.iter().for_each(|&i| add(ui, i, width)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documento::tests::Casa;

    #[test]
    fn mover_se_pega_y_agrandar_deja_quieta_la_otra_esquina() {
        let size = [1000., 500.];
        assert_eq!(pegar([452., 300., 100., 50.], size, 5.), ([450., 300., 100., 50.], [Some(500.), None]), "al centro");
        assert_eq!(pegar([3., 448., 100., 50.], size, 5.), ([0., 450., 100., 50.], [Some(0.), Some(500.)]), "a los bordes");
        assert_eq!(pegar([20., 20., 100., 50.], size, 5.), ([20., 20., 100., 50.], [None; 2]));
        let b = [100., 100., 200., 100.];
        assert_eq!(agrandar(b, [1, 1], [50., 10.], false), [100., 100., 250., 110.]);
        assert_eq!(agrandar(b, [0, 0], [50., 10.], false), [150., 110., 150., 90.]);
        assert_eq!(agrandar(b, [0, 0], [-200., 0.], true), [-100., 0., 400., 200.], "parejo");
        assert_eq!(agrandar(b, [1, 1], [-900., -900.], false), [100., 100., 8., 8.], "nunca se voltea");
        assert_eq!(encajar([2000., 1000.], size), [0., 0., 1000., 500.]);
        assert_eq!(encajar([100., 100.], size), [450., 200., 100., 100.]);
    }

    #[test]
    fn mientras_se_elige_un_archivo_no_se_tocan_las_capas() {
        let _casa = Casa::nueva();
        let ctx = egui::Context::default();
        let t = crate::tema::aplicar(&ctx);
        let mut e = Editor::new(Documento::nuevo().unwrap());
        let mut vista = Vista::default();
        let count = e.doc.capas().len();
        for (busy, left) in [(true, count), (false, count - 1)] {
            (e.ocupado, e.elegida) = (busy, Some(0));
            let events = vec![egui::Event::Key { key: Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }];
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1280., 800.))), events, ..Default::default() };
            ctx.run_ui(input, |ui| drop(e.pintar(ui, t, &mut vista))).textures_delta.clear();
            assert_eq!(e.doc.capas().len(), left);
        }
        e.doc.descartar();
    }
}
