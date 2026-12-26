//! `vitral add`: turns an image, a GIF or a video into an installed wallpaper.
use crate::{
    asset::Asset,
    share,
    config::wallpapers,
    import::{self, Cut},
    video,
    platform::{Os, Processes},
};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits};
use std::{fs, path::Path};

/// The same amount the engine may use: if it is not enough for this process, the wallpaper never gets installed.
pub const MEMORY: u64 = 512 << 20;

pub fn run(file: &Path) -> Result<String, String> {
    if file.extension().is_some_and(|e| e.eq_ignore_ascii_case(share::EXTENSION)) {
        Os::limit_memory(MEMORY)?;
        return share::open(file);
    }
    let title = file.file_stem().ok_or(tr!("that file has no name"))?.to_string_lossy().into_owned();
    let id = free_name(&wallpapers(), &slug(&title), "");
    // It is built in a hidden folder: if something fails, no half-made wallpaper is left behind.
    let temp = wallpapers().join(format!(".{id}"));
    fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let done = build(file, &temp, &title).and_then(|_| fs::rename(&temp, wallpapers().join(&id)).map_err(|e| e.to_string()));
    if done.is_err() {
        let _ = fs::remove_dir_all(&temp);
    }
    done.map(|_| id)
}

/// Prepares an image or animation for use in a wallpaper and puts it in `dir`. Returns the name it ended up with.
pub fn bring(file: &Path, dir: &Path, cut: Cut) -> Result<String, String> {
    let kind = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let to = match kind.as_str() {
        "gif" => "tpz",
        "svg" | "tpz" | "strip" | "tira" => &kind,
        // It holds any kind of video.
        _ if video::KINDS.iter().any(|k| k.0 == kind) => "mkv",
        _ => "png",
    };
    let name = free_name(dir, &slug(&file.file_stem().unwrap_or_default().to_string_lossy()), &format!(".{to}"));
    let out = dir.join(&name);
    let done = match kind.as_str() {
        "gif" => import::run(file, &out, cut).map(drop),
        "svg" | "tpz" | "strip" | "tira" => fs::copy(file, &out).map(drop).map_err(|e| e.to_string()),
        _ if video::kind(&out).is_some() => video::bring(file, &out),
        _ => convert(file, &out),
    };
    // Make sure it can really be drawn, not just copied.
    done.and_then(|_| Asset::load(&out)).map(|_| name).inspect_err(|_| drop(fs::remove_file(&out)))
}

/// Stores it as PNG at a reasonable size. Only the pixels go through: camera data tells where the photo was taken.
fn convert(file: &Path, out: &Path) -> Result<(), String> {
    let open = || -> image::ImageResult<DynamicImage> {
        let mut reader = ImageReader::open(file)?.with_guessed_format()?;
        let mut limits = Limits::default();
        limits.max_alloc = Some(MEMORY);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        let turn = decoder.orientation()?;
        let mut img = DynamicImage::from_decoder(decoder)?;
        img.apply_orientation(turn);
        Ok(img)
    };
    let img = open().map_err(|_| tr!("could not read that image; try PNG, JPG, WebP, SVG or GIF"))?;
    let img = if img.width() > 3840 || img.height() > 2160 { img.resize(3840, 2160, image::imageops::FilterType::CatmullRom) } else { img };
    DynamicImage::from(img.into_rgba8()).save_with_format(out, image::ImageFormat::Png).map_err(|e| e.to_string())
}

fn build(file: &Path, dir: &Path, title: &str) -> Result<(), String> {
    let name = bring(file, dir, Cut::Nothing)?;
    let [w, h] = Asset::load(&dir.join(&name))?.canvas;
    let text = format!(
        "name = {}\nsize = [{w}, {h}]\n\n[[layer]]\ntype = \"image\"\nfile = \"{name}\"\n\n# A soft glow that pulses with the bass.\n[[layer]]\nname = \"{}\"\ntype = \"light\"\ncenter = [{}, {}]\nradius = [{w}, {h}]\ncolor = [1.0, 1.0, 1.0]\nstrength = 0.14\nreact = \"bass\"\n",
        toml::Value::from(title), tr!("Glow with the bass"), w / 2, h / 2
    );
    fs::write(dir.join("wallpaper.toml"), text).map_err(|e| e.to_string())
}

/// The first name that does not exist in `dir`: `base`, `base-2`, `base-3`...
pub fn free_name(dir: &Path, base: &str, end: &str) -> String {
    (1..).map(|n| if n == 1 { format!("{base}{end}") } else { format!("{base}-{n}{end}") }).find(|n| !dir.join(n).exists()).unwrap()
}

pub fn slug(name: &str) -> String {
    let plain = |c: char| "áaàaâaãaäaéeèeêeëeíiîiïióoôoõoöoúuùuûuüuñnçc".chars().collect::<Vec<_>>().chunks(2).find(|p| p[0] == c).map_or(c, |p| p[1]);
    let dashed: String = name.to_lowercase().chars().map(plain).map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let clean: Vec<_> = dashed.split('-').filter(|s| !s.is_empty()).collect();
    if clean.is_empty() { "wallpaper".into() } else { clean.join("-") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_arrive_upright_and_without_camera_data() {
        let dir = std::env::temp_dir().join(format!("vitral-photo-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut jpg = Vec::new();
        DynamicImage::new_rgb8(60, 30).write_to(&mut std::io::Cursor::new(&mut jpg), image::ImageFormat::Jpeg).unwrap();
        // Exif: the camera model, and that the photo is on its side.
        let mut exif = b"\xff\xe1\0\x36Exif\0\0II*\0\x08\0\0\0\x02\0".to_vec();
        exif.extend(b"\x0f\x01\x02\0\x08\0\0\0\x26\0\0\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0SECRETO\0");
        jpg.splice(2..2, exif);
        fs::write(dir.join("a.jpg"), jpg).unwrap();
        let name = bring(&dir.join("a.jpg"), &dir, Cut::Nothing).unwrap();
        assert_eq!(Asset::load(&dir.join(&name)).unwrap().canvas, [30., 60.].map(|v| v as _));
        assert!(!fs::read(dir.join(&name)).unwrap().windows(7).any(|w| w == b"SECRETO"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn safe_folder_names() {
        assert_eq!(slug("Mi Fondo (1)"), "mi-fondo-1");
        assert_eq!(slug("Traído, mi versión Ñ"), "traido-mi-version-n");
        assert_eq!(slug("Façade, coração, schön"), "facade-coracao-schon");
        assert_eq!(slug("../../etc"), "etc");
        assert_eq!(slug("夜"), "wallpaper");
    }
}
