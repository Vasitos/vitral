//! Aspecto: toma los colores y la letra de Plasma, y define los controles propios.
use eframe::egui::{self, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, Role, pos2, vec2};
use std::{env, fs, path::PathBuf, sync::Arc};

#[derive(Clone, Copy)]
pub struct Tema {
    pub barra: Color32,
    pub fondo: Color32,
    pub tarjeta: Color32,
    pub borde: Color32,
    pub texto: Color32,
    pub tenue: Color32,
    pub acento: Color32,
    /// El acento, ajustado para que se lea como texto.
    pub acento_texto: Color32,
    pub sobre_acento: Color32,
    pub error: Color32,
}

/// Mezcla `a` con `b`: 0 deja `a`, 1 deja `b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t)
}

fn contraste(a: Color32, b: Color32) -> f32 {
    let light = |c: Color32| {
        let [r, g, b, _] = egui::Rgba::from(c).to_array();
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

/// Acerca `c` a `texto` lo justo para que se lea sobre `sobre` (4.5:1).
fn legible(c: Color32, texto: Color32, sobre: Color32) -> Color32 {
    (0..=10).map(|i| mix(c, texto, i as f32 / 10.)).find(|m| contraste(*m, sobre) >= 4.5).unwrap_or(texto)
}

struct Kde(String);

impl Kde {
    fn get(&self, section: &str, key: &str) -> Option<&str> {
        let mut lines = self.0.lines().skip_while(|l| *l != format!("[{section}]")).skip(1).take_while(|l| !l.starts_with('['));
        lines.find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
    }

    fn color(&self, section: &str, key: &str, default: u32) -> Color32 {
        let read = |s: &str| {
            if let Some(hex) = s.strip_prefix('#') {
                return u32::from_str_radix(hex.get(hex.len().checked_sub(6)?..)?, 16).ok();
            }
            let v: Vec<u32> = s.split(',').take(3).map(|n| n.trim().parse::<u8>().map(u32::from)).collect::<Result<_, _>>().ok()?;
            (v.len() == 3).then(|| v[0] << 16 | v[1] << 8 | v[2])
        };
        let n = self.get(&format!("Colors:{section}"), key).and_then(read).unwrap_or(default);
        Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
    }
}

pub fn aplicar(ctx: &egui::Context) -> Tema {
    let home = env::var_os("XDG_CONFIG_HOME").map_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config"), PathBuf::from);
    let kde = Kde(fs::read_to_string(home.join("kdeglobals")).unwrap_or_default());
    let barra = kde.color("Window", "BackgroundNormal", 0x1d1d23);
    let fondo = kde.color("View", "BackgroundNormal", 0x131318);
    let texto = kde.color("View", "ForegroundNormal", 0xe4e1e9);
    let acento = kde.color("Selection", "BackgroundNormal", 0xbabffc);
    let t = Tema {
        barra,
        fondo,
        texto,
        tarjeta: mix(barra, texto, 0.04),
        borde: mix(barra, texto, 0.16),
        tenue: mix(texto, fondo, 0.28),
        acento,
        // El caso más difícil: sobre la opción elegida, teñida con el acento.
        acento_texto: legible(acento, texto, mix(barra, acento, 0.18)),
        sobre_acento: kde.color("Selection", "ForegroundNormal", 0x252b61),
        error: kde.color("View", "ForegroundNegative", 0xffb4ab),
    };
    fuentes(ctx, &env::var("VITRAL_LETRA").ok().or(kde.get("General", "font").and_then(|f| f.split(',').next()).map(Into::into)).unwrap_or("sans-serif".to_string()));

    let dark = fondo.intensity() < 0.5;
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    let still = kde.get("KDE", "AnimationDurationFactor").and_then(|f| f.parse::<f32>().ok()) == Some(0.);
    ctx.all_styles_mut(|s| {
        s.animation_time = if still { 0. } else { 0.14 };
        s.spacing.item_spacing = vec2(8., 8.);
        s.spacing.button_padding = vec2(14., 9.);
        s.spacing.interact_size.y = 36.;
        s.spacing.slider_width = 260.;
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(15.));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(15.));
        s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(13.));
        let v = &mut s.visuals;
        v.dark_mode = dark;
        v.override_text_color = Some(texto);
        v.panel_fill = fondo;
        v.window_fill = barra;
        v.window_stroke = Stroke::new(1., t.borde);
        v.window_corner_radius = CornerRadius::same(12);
        v.selection.bg_fill = t.acento;
        v.selection.stroke = Stroke::new(1., t.sobre_acento);
        v.slider_trailing_fill = true;
        v.handle_shape = egui::style::HandleShape::Circle;
        v.extreme_bg_color = mix(barra, texto, 0.12);
        v.interact_cursor = Some(CursorIcon::PointingHand);
        for (w, tint, line) in [
            (&mut v.widgets.noninteractive, 0.04, t.borde),
            (&mut v.widgets.inactive, 0.10, t.borde),
            (&mut v.widgets.hovered, 0.16, t.tenue),
            // egui pinta así lo que tiene el foco del teclado.
            (&mut v.widgets.active, 0.22, t.acento),
            (&mut v.widgets.open, 0.16, t.borde),
        ] {
            w.bg_fill = mix(barra, texto, tint);
            w.weak_bg_fill = w.bg_fill;
            w.bg_stroke = Stroke::new(1., line);
            w.fg_stroke = Stroke::new(1.5, texto);
            w.corner_radius = CornerRadius::same(8);
            w.expansion = 0.;
        }
    });
    t
}

fn fuentes(ctx: &egui::Context, family: &str) {
    let mut fonts = FontDefinitions::default();
    let base = fonts.families[&FontFamily::Proportional].clone();
    for (name, weight) in [("normal", 430.), ("fuerte", 640.)] {
        let mut order = base.clone();
        if let Some(bytes) = crate::sistema::letra(family, name == "fuerte") {
            let mut data = FontData::from_owned(bytes);
            if data.variation_axes().iter().any(|a| a.tag.to_string() == "wght") {
                data.tweak.coords.push(b"wght", weight);
            }
            fonts.font_data.insert(name.into(), Arc::new(data));
            order.insert(0, name.into());
        }
        let key = if name == "normal" { FontFamily::Proportional } else { FontFamily::Name(name.into()) };
        fonts.families.insert(key, order);
    }
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    let icons = fonts.families[&FontFamily::Proportional].iter().find(|n| n.starts_with("phosphor")).cloned();
    fonts.families.get_mut(&FontFamily::Name("fuerte".into())).unwrap().extend(icons);
    ctx.set_fonts(fonts);
}

pub fn fuerte(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, FontFamily::Name("fuerte".into())))
}

impl Tema {
    pub fn nota(&self, ui: &mut Ui, text: impl Into<String>) {
        ui.label(RichText::new(text).size(13.5).color(self.tenue));
    }

    pub fn foco(&self, ui: &Ui, r: &Response, rect: Rect, radius: u8) {
        if r.has_focus() {
            ui.painter().rect_stroke(rect.expand(2.), CornerRadius::same(radius + 2), Stroke::new(2., self.acento), StrokeKind::Outside);
        }
    }

    pub fn tarjeta<R>(&self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        let frame = egui::Frame::new().fill(self.tarjeta).stroke(Stroke::new(1., self.borde)).corner_radius(12).inner_margin(egui::Margin::symmetric(18, 14));
        frame
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                // En columnas egui estira el texto para llenar el renglón.
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), add).inner
            })
            .inner
    }

    pub fn principal(&self, text: String) -> egui::Button<'static> {
        egui::Button::new(fuerte(text, 15.).color(self.sobre_acento)).fill(self.acento).stroke(Stroke::NONE).min_size(vec2(0., 40.))
    }

    /// Un renglón de una lista desplegable.
    pub fn renglon(&self, ui: &mut Ui, on: bool, text: &str) -> bool {
        let color = if on { self.sobre_acento } else { self.texto };
        ui.selectable_label(on, RichText::new(text).color(color)).clicked()
    }

    /// Un botón que es solo un icono: su nombre sale al pasar el ratón y lo dice el lector de pantalla.
    pub fn icono(&self, ui: &mut Ui, icon: &str, name: &str, on: bool) -> bool {
        let button = egui::Button::new(RichText::new(icon).size(18.)).frame_when_inactive(false).min_size(vec2(32., 32.));
        let r = ui.scope(|ui| {
            ui.spacing_mut().button_padding = vec2(6., 5.);
            ui.add_enabled(on, button)
        }).inner;
        r.widget_info(|| WidgetInfo::labeled(Role::Button, on, name));
        r.on_hover_text(name).clicked()
    }

    fn interruptor(&self, ui: &Ui, r: &Response, on: bool, rect: Rect) {
        let t = ui.ctx().animate_bool_responsive(r.id, on);
        let off = mix(self.tarjeta, self.texto, if r.hovered() { 0.26 } else { 0.18 });
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(12), mix(off, self.acento, t));
        p.rect_stroke(rect, CornerRadius::same(12), Stroke::new(1., mix(self.tenue, self.acento, t)), StrokeKind::Inside);
        let knob = pos2(egui::lerp(rect.left() + 12. ..=rect.right() - 12., t), rect.center().y);
        p.circle_filled(knob, 7.5, mix(self.texto, self.sobre_acento, t));
        self.foco(ui, r, rect, 12);
    }

    /// Fila con título, explicación e interruptor. Toda la fila responde al clic.
    pub fn fila(&self, ui: &mut Ui, title: &str, note: &str, on: &mut bool) -> bool {
        let width = ui.available_width();
        let text = |t: egui::WidgetText| t.into_galley(ui, Some(egui::TextWrapMode::Wrap), width - 72., egui::TextStyle::Body);
        let title_g = text(RichText::new(title).into());
        let note_g = (!note.is_empty()).then(|| text(RichText::new(note).size(13.5).color(self.tenue).into()));
        let text_h = title_g.size().y + note_g.as_ref().map_or(0., |g| g.size().y + 3.);
        let (rect, mut r) = ui.allocate_exact_size(vec2(width, (text_h + 12.).max(44.)), Sense::click());
        if r.clicked() {
            *on = !*on;
            r.mark_changed();
        }
        r.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), *on, title));
        let top = rect.center().y - text_h / 2.;
        let after = top + title_g.size().y + 3.;
        ui.painter().galley(pos2(rect.left(), top), title_g, self.texto);
        if let Some(g) = note_g {
            ui.painter().galley(pos2(rect.left(), after), g, self.tenue);
        }
        let at = Rect::from_center_size(pos2(rect.right() - 23., rect.center().y), vec2(44., 24.));
        self.interruptor(ui, &r, *on, at);
        r.clicked()
    }

    /// Un porcentaje con su nombre encima, para que nunca se pisen.
    pub fn porcentaje(&self, ui: &mut Ui, title: &str, note: &str, value: &mut u32, min: u32) -> bool {
        ui.add_space(4.);
        let label = ui.horizontal_wrapped(|ui| {
            let label = ui.label(title);
            self.nota(ui, note);
            label
        });
        ui.scope(|ui| {
            // Lo que deja libre la casilla del número.
            ui.spacing_mut().slider_width = (ui.available_width() - 80.).max(80.);
            let slider = egui::Slider::new(value, min..=100).step_by(5.).suffix("\u{a0}%");
            ui.add(slider).labelled_by(label.inner.id).changed()
        })
        .inner
    }

    /// Una de varias opciones, con título y detalle.
    pub fn opcion(&self, ui: &mut Ui, size: Vec2, on: bool, title: &str, note: &str) -> bool {
        let (rect, r) = ui.allocate_exact_size(size, Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), on, format!("{title}: {note}")));
        let fill = mix(self.tarjeta, if on { self.acento } else { self.texto }, if on { 0.16 } else if r.hovered() { 0.10 } else { 0.05 });
        ui.painter().rect(rect, CornerRadius::same(10), fill, Stroke::new(if on { 2. } else { 1. }, if on { self.acento } else { self.borde }), StrokeKind::Inside);
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(14., 11.))).layout(egui::Layout::top_down(egui::Align::Min)));
        inner.style_mut().interaction.selectable_labels = false;
        inner.spacing_mut().item_spacing.y = 3.;
        inner.spacing_mut().interact_size.y = 20.;
        inner.horizontal(|ui| {
            ui.label(fuerte(title, 15.));
            if on {
                ui.label(RichText::new(egui_phosphor::regular::CHECK_CIRCLE).size(17.).color(self.acento_texto));
            }
        });
        self.nota(&mut inner, note);
        self.foco(ui, &r, rect, 10);
        r.clicked()
    }

    /// Algo que se puede agregar: icono, nombre y una explicación corta.
    pub fn opcion_icono(&self, ui: &mut Ui, size: Vec2, icon: &str, title: &str, note: &str) -> bool {
        let (rect, r) = ui.allocate_exact_size(size, Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{title}: {note}")));
        let hot = r.hovered() || r.has_focus();
        let text = |t: RichText, wrap| egui::WidgetText::from(t).into_galley(ui, Some(wrap), size.x - 58., egui::TextStyle::Body);
        let title = text(fuerte(title, 14.), egui::TextWrapMode::Truncate);
        let note = text(RichText::new(note).size(12.5).color(self.tenue), egui::TextWrapMode::Wrap);
        let p = ui.painter();
        p.rect(rect, CornerRadius::same(10), mix(self.tarjeta, self.texto, if hot { 0.1 } else { 0.04 }), Stroke::new(1., if hot { self.tenue } else { self.borde }), StrokeKind::Inside);
        p.text(rect.left_center() + vec2(14., 0.), egui::Align2::LEFT_CENTER, icon, FontId::proportional(22.), self.acento_texto);
        let top = rect.center().y - (title.size().y + 2. + note.size().y) / 2.;
        let below = top + title.size().y + 2.;
        p.galley(pos2(rect.left() + 48., top), title, self.texto);
        p.galley(pos2(rect.left() + 48., below), note, self.tenue);
        self.foco(ui, &r, rect, 10);
        r.clicked()
    }

    pub fn nav(&self, ui: &mut Ui, on: bool, icon: &str, title: &str) -> bool {
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::Tab, ui.is_enabled(), on, title));
        let p = ui.painter();
        if on || r.hovered() {
            p.rect_filled(rect, CornerRadius::same(10), if on { mix(self.barra, self.acento, 0.18) } else { mix(self.barra, self.texto, 0.07) });
        }
        let color = if on { self.acento_texto } else { self.texto };
        p.text(rect.left_center() + vec2(14., 0.), egui::Align2::LEFT_CENTER, icon, FontId::proportional(20.), color);
        let family = if on { FontFamily::Name("fuerte".into()) } else { FontFamily::Proportional };
        p.text(rect.left_center() + vec2(46., 0.), egui::Align2::LEFT_CENTER, title, FontId::new(15., family), color);
        self.foco(ui, &r, rect, 10);
        r.clicked()
    }

    /// Un valor frente a su tope.
    pub fn medidor(&self, ui: &mut Ui, title: &str, value: &str, limit: &str, part: f32) {
        self.nota(ui, title);
        ui.label(fuerte(value, 26.));
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 6.), Sense::hover());
        r.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, format!("{title}: {value}, {limit}")));
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(3), mix(self.tarjeta, self.texto, 0.16));
        let fill = Rect::from_min_size(rect.min, vec2(rect.width() * part.clamp(0., 1.), 6.));
        p.rect_filled(fill, CornerRadius::same(3), if part > 0.85 { self.error } else { self.acento });
        self.nota(ui, limit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_acento_se_lee_en_claro_y_oscuro() {
        let (dark, light, blue) = (Color32::from_rgb(20, 20, 24), Color32::from_rgb(239, 240, 241), Color32::from_rgb(61, 174, 233));
        assert_eq!(legible(blue, Color32::WHITE, dark), blue);
        let fixed = legible(blue, dark, light);
        assert!(contraste(blue, light) < 4.5 && contraste(fixed, light) >= 4.5 && fixed != dark);
        assert!((contraste(Color32::WHITE, Color32::BLACK) - 21.).abs() < 0.1);
    }

    #[test]
    fn lee_los_colores_de_plasma() {
        let kde = Kde("[Colors:View]\nBackgroundNormal=#131318\nForegroundNormal=228,225,233\nX=roto\n[General]\nfont=Noto Sans,11".into());
        assert_eq!(kde.color("View", "BackgroundNormal", 0), Color32::from_rgb(0x13, 0x13, 0x18));
        assert_eq!(kde.color("View", "ForegroundNormal", 0), Color32::from_rgb(228, 225, 233));
        assert_eq!(kde.color("View", "X", 0xff0000), Color32::RED);
        assert_eq!(kde.color("Window", "BackgroundNormal", 0xff0000), Color32::RED);
        assert_eq!(kde.get("General", "font"), Some("Noto Sans,11"));
    }
}
