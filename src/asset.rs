//! Images: PNG, SVG, `.tpz` (animations compressed as BC3, premultiplied alpha) and `.strip` (PNG with frames in a row).
use crate::video::{self, Video};
use resvg::usvg;
use std::{fs, path::Path, sync::{Arc, LazyLock, Mutex, PoisonError}};

pub const MAGIC: &[u8; 4] = b"TPZ1";
/// The most an opened image can take: 8K. A file of a few bytes can ask for a huge one.
/// shortcut: photos embedded in an SVG are not counted; for `.vitral` files the memory limit in `install` takes care of it.
const LIMIT: u64 = 7680 * 4320 * 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pixels {
    Rgba,
    Bc3,
    /// Brightness and two colors at half the size, one after the other: how videos come. In small ones the colors mean
    /// something else (BT.601, not BT.709), and in `full` ones the brightness does.
    Yuv { full: bool, small: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub tex: u16,
    pub ms: u16,
}

#[derive(Clone, Debug)]
pub struct Asset {
    /// Size of the original canvas; `crop` is the stored part (x, y, width, height).
    pub canvas: [u32; 2],
    pub crop: [u32; 4],
    pub frames: Vec<Frame>,
    pub layers: u32,
    pub pixels: Pixels,
    pub data: Vec<u8>,
    /// Where new frames come from. The editor keeps it while the wallpaper changes.
    pub video: Option<Arc<Mutex<Video>>>,
}

impl Asset {
    pub fn rgba(w: u32, h: u32, data: Vec<u8>) -> Self {
        let frames = vec![Frame { tex: 0, ms: 1000 }];
        Asset { canvas: [w, h], crop: [0, 0, w, h], frames, layers: 1, pixels: Pixels::Rgba, data, video: None }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let err = |e: std::io::Error| format!("{}: {e}", path.display());
        if video::kind(path).is_some() {
            fs::metadata(path).map_err(err)?;
            return Video::open(path).map(Self::playing).map_err(|e| format!("{}: {e}", path.display()));
        }
        if fs::metadata(path).map_err(err)?.len() > LIMIT {
            return Err(tr!("{0}: too big", path.display()));
        }
        let bytes = fs::read(path).map_err(err)?;
        match path.extension().and_then(|e| e.to_str()) {
            Some("tpz") => Self::decode(bytes),
            Some("png") => png(&bytes).map(|p| Self::rgba(p.width(), p.height(), p.take())),
            Some("strip" | "tira") => Self::strip(&bytes),
            Some("svg") => {
                // Someone else's wallpaper must not read other files on the computer.
                let image_href = usvg::ImageHrefResolver { resolve_string: Box::new(|_, _, _| None), ..Default::default() };
                render_svg(&bytes, &usvg::Resolvers { image_href, ..Default::default() })
            }
            _ => Err(tr!("unsupported format (use png, svg, tpz, strip, mp4 or webm)").into()),
        }
        .map_err(|e| format!("{}: {e}", path.display()))
    }

    fn playing(v: Video) -> Self {
        let image = Self::rgba(v.size[0], v.size[1], v.black());
        Asset { layers: 3, pixels: Pixels::Yuv { full: v.full, small: v.size[1] < 720 }, video: Some(Arc::new(Mutex::new(v))), ..image }
    }

    /// Takes the video's frame for this moment. Tells whether there is a new one.
    pub fn play(&mut self, now: f32, wait: bool) -> bool {
        let new = self.video.as_ref().and_then(|v| v.lock().unwrap_or_else(PoisonError::into_inner).frame(now, wait));
        let is_new = new.is_some();
        if let Some(new) = new {
            self.drop_data();
            self.data = new;
        }
        is_new
    }

    /// What it takes, even if `data` is no longer here.
    pub fn bytes(&self) -> usize {
        let pixels = self.crop[2] as usize * self.crop[3] as usize;
        match self.pixels {
            Pixels::Rgba => pixels * 4 * self.layers as usize,
            Pixels::Bc3 => pixels * self.layers as usize,
            Pixels::Yuv { .. } => pixels * 3 / 2,
        }
    }

    /// It is already on the graphics card.
    pub fn drop_data(&mut self) {
        let data = std::mem::take(&mut self.data);
        if let Some(v) = self.video.as_ref().filter(|_| !data.is_empty()) {
            v.lock().unwrap_or_else(PoisonError::into_inner).give_back(data);
        }
    }

    /// A PNG with square frames side by side, for pixel art.
    fn strip(bytes: &[u8]) -> Result<Self, String> {
        let p = png(bytes)?;
        let (w, h) = (p.width() as usize, p.height() as usize);
        if w % h != 0 || w / h > 2048 {
            return Err(tr!("the frames of a strip must be as wide as they are tall").into());
        }
        let n = w / h;
        let row = |f: usize, y: usize| &p.data()[(y * w + f * h) * 4..][..h * 4];
        let data = (0..n).flat_map(|f| (0..h).flat_map(move |y| row(f, y))).copied().collect();
        let frames = (0..n as u16).map(|tex| Frame { tex, ms: 100 }).collect();
        Ok(Asset { frames, layers: n as u32, ..Self::rgba(h as u32, h as u32, data) })
    }

    /// The frame shown after `secs` seconds; past the end it stays on the last one.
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

    /// Seconds one loop takes.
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

    fn decode(mut b: Vec<u8>) -> Result<Self, String> {
        let bad = || tr!("damaged .tpz file").to_string();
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
        let canvas = [u(0)?, u(1)?];
        // The same memory, without the header: some measure 20 MB.
        b.drain(..36 + n * 4);
        let data = b;
        let expected = crop[2] as usize * crop[3] as usize * layers as usize;
        if data.len() != expected || frames.iter().any(|f| f.tex as u32 >= layers) {
            return Err(bad());
        }
        Ok(Asset { canvas, crop, frames, layers, pixels: Pixels::Bc3, data, video: None })
    }
}

fn fits(w: u32, h: u32) -> Result<(), String> {
    if w as u64 * h as u64 * 4 <= LIMIT { Ok(()) } else { Err(tr!("the image is too big: {0}x{1}", w, h)) }
}

fn png(bytes: &[u8]) -> Result<resvg::tiny_skia::Pixmap, String> {
    // The size always comes first: check it before reserving memory.
    if let Some([w, h]) = bytes.get(16..24).map(|b| [0, 4].map(|i| u32::from_be_bytes(b[i..i + 4].try_into().unwrap()))) {
        fits(w, h)?;
    }
    resvg::tiny_skia::Pixmap::decode_png(bytes).map_err(|e| e.to_string())
}

pub fn render_svg(bytes: &[u8], resolvers: &resvg::usvg::Resolvers) -> Result<Asset, String> {
    let tree = resvg::usvg::Tree::from_data(bytes, &Default::default(), resolvers).map_err(|e| e.to_string())?;
    let size = tree.size().to_int_size();
    fits(size.width(), size.height())?;
    let mut pix = resvg::tiny_skia::Pixmap::new(size.width(), size.height()).ok_or(tr!("empty svg"))?;
    resvg::render(&tree, Default::default(), &mut pix.as_mut());
    Ok(Asset::rgba(size.width(), size.height(), pix.data().to_vec()))
}

/// System fonts: looked up only once, and only if there is something to write.
pub static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(usvg::FontdbResolver::system);

/// Here `sans-serif` means Arial, which many Linux systems lack: the ones they do have come next.
pub const SANS: &str = "sans-serif, Noto Sans, DejaVu Sans, Liberation Sans";

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// White text cropped to its size, to be tinted when drawn. `edge` is the thickness of the dark outline, relative to the size.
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
    // A very long text does not fit in a graphics card image.
    render_svg(svg(w.ceil().clamp(1., 8192.)).as_bytes(), &resolvers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_are_cut_into_frames() {
        let mut p = resvg::tiny_skia::Pixmap::new(6, 2).unwrap();
        // Each 2x2 frame with its own shade.
        p.pixels_mut().iter_mut().enumerate().for_each(|(i, c)| *c = resvg::tiny_skia::PremultipliedColorU8::from_rgba((i % 6 / 2) as u8 * 50, 0, 0, 255).unwrap());
        let a = Asset::strip(&p.encode_png().unwrap()).unwrap();
        assert_eq!((a.canvas, a.layers, a.frames.len()), ([2, 2], 3, 3));
        assert!(a.data.chunks(16).enumerate().all(|(f, px)| px.chunks(4).all(|c| c[0] == f as u8 * 50)));
        let odd = resvg::tiny_skia::Pixmap::new(5, 2).unwrap().encode_png().unwrap();
        assert!(Asset::strip(&odd).is_err());
    }

    #[test]
    fn rejects_huge_images_and_outside_files() {
        let dir = std::env::temp_dir().join(format!("vitral-images-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let load = |name: &str, data: &[u8]| {
            fs::write(dir.join(name), data).unwrap();
            Asset::load(&dir.join(name))
        };
        let small = resvg::tiny_skia::Pixmap::new(2, 2).unwrap().encode_png().unwrap();
        let mut huge = small.clone();
        huge[16..24].copy_from_slice(&[0, 0, 0x75, 0x30, 0, 0, 0x75, 0x30]);
        let svg = |size: u32, inside: &str| format!("<svg xmlns='http://www.w3.org/2000/svg' width='{size}' height='{size}'>{inside}</svg>");
        for (name, data) in [("a.png", huge.clone()), ("a.strip", huge), ("a.svg", svg(60000, "<rect width='9' height='9'/>").into_bytes())] {
            assert!(load(name, &data).unwrap_err().contains("too big"), "{name}");
        }
        fs::write(dir.join("other.svg"), svg(4, "<rect width='4' height='4'/>")).unwrap();
        let other = svg(4, &format!("<image href='{}' width='4' height='4'/>", dir.join("other.svg").display()));
        assert!(load("b.svg", other.as_bytes()).unwrap().data.iter().all(|v| *v == 0), "no other file is read");
        assert!(render_svg(other.as_bytes(), &Default::default()).unwrap().data.iter().any(|v| *v > 0), "the desktop icons do need it");
        assert!(load("c.png", &small).is_ok());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn tpz_round_trip_and_broken_files() {
        let a = Asset {
            canvas: [16, 16],
            crop: [4, 4, 8, 4],
            frames: vec![Frame { tex: 1, ms: 40 }, Frame { tex: 0, ms: 80 }],
            layers: 2,
            pixels: Pixels::Bc3,
            data: (0..64).collect(),
            video: None,
        };
        let bytes = a.encode();
        let b = Asset::decode(bytes.clone()).unwrap();
        assert_eq!((b.crop, &b.frames, &b.data, b.bytes()), (a.crop, &a.frames, &a.data, a.data.len()));
        for cut in [0, 3, 20, 40, bytes.len() - 1] {
            assert!(Asset::decode(bytes[..cut].to_vec()).is_err());
        }
        let mut wrong = bytes.clone();
        wrong[36] = 9; // a frame pointing to a texture that does not exist
        assert!(Asset::decode(wrong).is_err());
    }
}
