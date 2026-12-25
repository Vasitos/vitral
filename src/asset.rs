//! Imágenes: PNG, SVG, `.tpz` (animaciones comprimidas en BC3, alfa premultiplicado) y `.tira` (PNG con cuadros en fila).
use resvg::usvg;
use std::{fs, path::Path, sync::LazyLock};

pub const MAGIC: &[u8; 4] = b"TPZ1";
/// Lo más que ocupa una imagen ya abierta: 8K. Un archivo de pocos bytes puede pedir una enorme.
/// shortcut: no cuenta las fotos incrustadas en un SVG; de los `.vitral` se encarga el tope de memoria de `agregar`.
const TOPE: u64 = 7680 * 4320 * 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub tex: u16,
    pub ms: u16,
}

#[derive(Clone, Debug)]
pub struct Asset {
    /// Tamaño del lienzo original; `crop` es la parte guardada (x, y, ancho, alto).
    pub canvas: [u32; 2],
    pub crop: [u32; 4],
    pub frames: Vec<Frame>,
    pub layers: u32,
    pub bc3: bool,
    pub data: Vec<u8>,
}

impl Asset {
    pub fn rgba(w: u32, h: u32, data: Vec<u8>) -> Self {
        let frames = vec![Frame { tex: 0, ms: 1000 }];
        Asset { canvas: [w, h], crop: [0, 0, w, h], frames, layers: 1, bc3: false, data }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let err = |e: std::io::Error| format!("{}: {e}", path.display());
        if fs::metadata(path).map_err(err)?.len() > TOPE {
            return Err(format!("{}: pesa demasiado", path.display()));
        }
        let bytes = fs::read(path).map_err(err)?;
        match path.extension().and_then(|e| e.to_str()) {
            Some("tpz") => Self::decode(&bytes),
            Some("png") => png(&bytes).map(|p| Self::rgba(p.width(), p.height(), p.take())),
            Some("tira") => Self::strip(&bytes),
            Some("svg") => {
                // Un fondo ajeno no puede leer otros archivos del equipo.
                let image_href = usvg::ImageHrefResolver { resolve_string: Box::new(|_, _, _| None), ..Default::default() };
                render_svg(&bytes, &usvg::Resolvers { image_href, ..Default::default() })
            }
            _ => Err("formato no soportado (usa png, svg, tpz o tira)".into()),
        }
        .map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Un PNG con cuadros cuadrados uno al lado del otro, para pixel art.
    fn strip(bytes: &[u8]) -> Result<Self, String> {
        let p = png(bytes)?;
        let (w, h) = (p.width() as usize, p.height() as usize);
        if w % h != 0 || w / h > 2048 {
            return Err("una tira lleva cuadros tan anchos como altos".into());
        }
        let n = w / h;
        let row = |f: usize, y: usize| &p.data()[(y * w + f * h) * 4..][..h * 4];
        let data = (0..n).flat_map(|f| (0..h).flat_map(move |y| row(f, y))).copied().collect();
        let frames = (0..n as u16).map(|tex| Frame { tex, ms: 100 }).collect();
        Ok(Asset { frames, layers: n as u32, ..Self::rgba(h as u32, h as u32, data) })
    }

    /// El cuadro que toca a los `secs` segundos; al terminar sigue en el último.
    pub fn at(&self, secs: f32) -> u16 {
        let mut left = secs * 1000.;
        for f in &self.frames {
            left -= f.ms as f32;
            if left < 0. {
                return f.tex;
            }
        }
        self.frames.last().unwrap().tex
    }

    /// Segundos que dura una vuelta.
    pub fn length(&self) -> f32 {
        self.frames.iter().map(|f| f.ms as f32).sum::<f32>() / 1000.
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        let head = [self.canvas[0], self.canvas[1], self.crop[0], self.crop[1], self.crop[2], self.crop[3]];
        for v in head.into_iter().chain([self.frames.len() as u32, self.layers]) {
            out.extend(v.to_le_bytes());
        }
        for f in &self.frames {
            out.extend(f.tex.to_le_bytes());
            out.extend(f.ms.to_le_bytes());
        }
        out.extend(&self.data);
        out
    }

    fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "archivo .tpz dañado".to_string();
        if b.get(..4) != Some(MAGIC) {
            return Err(bad());
        }
        let u = |i: usize| b.get(4 + i * 4..8 + i * 4).map(|s| u32::from_le_bytes(s.try_into().unwrap())).ok_or_else(bad);
        let crop = [u(2)?, u(3)?, u(4)?, u(5)?];
        let (n, layers) = (u(6)? as usize, u(7)?);
        if n == 0 || n > 4096 || layers == 0 || layers > 2048 || crop[2..].iter().any(|&v| v == 0 || v > 8192 || v % 4 != 0) {
            return Err(bad());
        }
        let table = b.get(36..36 + n * 4).ok_or_else(bad)?;
        let u16le = |s: &[u8]| u16::from_le_bytes([s[0], s[1]]);
        let frames: Vec<_> = table.chunks(4).map(|c| Frame { tex: u16le(c), ms: u16le(&c[2..]).max(1) }).collect();
        let data = b[36 + n * 4..].to_vec();
        let expected = crop[2] as usize * crop[3] as usize * layers as usize;
        if data.len() != expected || frames.iter().any(|f| f.tex as u32 >= layers) {
            return Err(bad());
        }
        Ok(Asset { canvas: [u(0)?, u(1)?], crop, frames, layers, bc3: true, data })
    }
}

fn cabe(w: u32, h: u32) -> Result<(), String> {
    if w as u64 * h as u64 * 4 <= TOPE { Ok(()) } else { Err(format!("la imagen es demasiado grande: {w}x{h}")) }
}

fn png(bytes: &[u8]) -> Result<resvg::tiny_skia::Pixmap, String> {
    // Las medidas van siempre al principio: se miran antes de reservar memoria.
    if let Some([w, h]) = bytes.get(16..24).map(|b| [0, 4].map(|i| u32::from_be_bytes(b[i..i + 4].try_into().unwrap()))) {
        cabe(w, h)?;
    }
    resvg::tiny_skia::Pixmap::decode_png(bytes).map_err(|e| e.to_string())
}

pub fn render_svg(bytes: &[u8], resolvers: &resvg::usvg::Resolvers) -> Result<Asset, String> {
    let tree = resvg::usvg::Tree::from_data(bytes, &Default::default(), resolvers).map_err(|e| e.to_string())?;
    let size = tree.size().to_int_size();
    cabe(size.width(), size.height())?;
    let mut pix = resvg::tiny_skia::Pixmap::new(size.width(), size.height()).ok_or("svg vacío")?;
    resvg::render(&tree, Default::default(), &mut pix.as_mut());
    Ok(Asset::rgba(size.width(), size.height(), pix.data().to_vec()))
}

/// Las letras del sistema: se buscan una sola vez, y solo si hay algo que escribir.
pub static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(usvg::FontdbResolver::system);

/// Aquí `sans-serif` es Arial, que muchos Linux no traen: detrás van las que sí.
pub const SANS: &str = "sans-serif, Noto Sans, DejaVu Sans, Liberation Sans";

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Texto blanco recortado a su medida, para teñirlo al dibujar. `edge` es el grosor del borde oscuro, según el tamaño.
pub fn text_image(text: &str, font: &str, size: f32, weight: u32, edge: f32) -> Result<Asset, String> {
    let resolvers = usvg::Resolvers { font: &*FONTS, ..Default::default() };
    let (pad, h) = (size * 0.2, size * 1.5);
    let svg = |w: f32| {
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><text x="{pad}" y="{}" font-family="{}, {SANS}" font-weight="{weight}" font-size="{size}" fill="#fff" stroke="#2a2140" stroke-width="{}" stroke-linejoin="round" paint-order="stroke">{}</text></svg>"##,
            size * 1.1,
            escape(font),
            size * edge,
            escape(text)
        )
    };
    let tree = usvg::Tree::from_data(svg(9.).as_bytes(), &Default::default(), &resolvers).map_err(|e| e.to_string())?;
    let w = tree.root().abs_stroke_bounding_box().map_or(1., |b| b.right()) + pad;
    // Un texto larguísimo no cabe en una imagen de la tarjeta gráfica.
    render_svg(svg(w.ceil().clamp(1., 8192.)).as_bytes(), &resolvers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_tira_se_corta_en_cuadros() {
        let mut p = resvg::tiny_skia::Pixmap::new(6, 2).unwrap();
        // Cada cuadro de 2x2 con su propio tono.
        p.pixels_mut().iter_mut().enumerate().for_each(|(i, c)| *c = resvg::tiny_skia::PremultipliedColorU8::from_rgba((i % 6 / 2) as u8 * 50, 0, 0, 255).unwrap());
        let a = Asset::strip(&p.encode_png().unwrap()).unwrap();
        assert_eq!((a.canvas, a.layers, a.frames.len()), ([2, 2], 3, 3));
        assert!(a.data.chunks(16).enumerate().all(|(f, px)| px.chunks(4).all(|c| c[0] == f as u8 * 50)));
        let odd = resvg::tiny_skia::Pixmap::new(5, 2).unwrap().encode_png().unwrap();
        assert!(Asset::strip(&odd).is_err());
    }

    #[test]
    fn no_abre_imagenes_gigantes_ni_archivos_ajenos() {
        let dir = std::env::temp_dir().join(format!("vitral-imagenes-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let load = |name: &str, data: &[u8]| {
            fs::write(dir.join(name), data).unwrap();
            Asset::load(&dir.join(name))
        };
        let small = resvg::tiny_skia::Pixmap::new(2, 2).unwrap().encode_png().unwrap();
        let mut huge = small.clone();
        huge[16..24].copy_from_slice(&[0, 0, 0x75, 0x30, 0, 0, 0x75, 0x30]);
        let svg = |size: u32, inside: &str| format!("<svg xmlns='http://www.w3.org/2000/svg' width='{size}' height='{size}'>{inside}</svg>");
        for (name, data) in [("a.png", huge.clone()), ("a.tira", huge), ("a.svg", svg(60000, "<rect width='9' height='9'/>").into_bytes())] {
            assert!(load(name, &data).unwrap_err().contains("demasiado grande"), "{name}");
        }
        fs::write(dir.join("otra.svg"), svg(4, "<rect width='4' height='4'/>")).unwrap();
        let other = svg(4, &format!("<image href='{}' width='4' height='4'/>", dir.join("otra.svg").display()));
        assert!(load("b.svg", other.as_bytes()).unwrap().data.iter().all(|v| *v == 0), "no se lee otro archivo");
        assert!(render_svg(other.as_bytes(), &Default::default()).unwrap().data.iter().any(|v| *v > 0), "los iconos del escritorio sí lo necesitan");
        assert!(load("c.png", &small).is_ok());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn tpz_ida_y_vuelta_y_archivos_danados() {
        let a = Asset {
            canvas: [16, 16],
            crop: [4, 4, 8, 4],
            frames: vec![Frame { tex: 1, ms: 40 }, Frame { tex: 0, ms: 80 }],
            layers: 2,
            bc3: true,
            data: (0..64).collect(),
        };
        let bytes = a.encode();
        let b = Asset::decode(&bytes).unwrap();
        assert_eq!((b.crop, &b.frames, &b.data), (a.crop, &a.frames, &a.data));
        for cut in [0, 3, 20, 40, bytes.len() - 1] {
            assert!(Asset::decode(&bytes[..cut]).is_err());
        }
        let mut wrong = bytes.clone();
        wrong[36] = 9; // cuadro que apunta a una textura inexistente
        assert!(Asset::decode(&wrong).is_err());
    }
}
