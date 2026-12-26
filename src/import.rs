//! `vitral import`: turns a GIF into `.tpz`, optionally removing its light background.
use crate::asset::{Asset, Frame};
use gif::{ColorOutput, DecodeOptions, DisposalMethod};
use std::{fs, path::Path};

/// How light a pixel connected to the edge must be to count as background.
const BG: u8 = 225;
/// Limit for one animation on the graphics card.
const MAX_BYTES: usize = 128_000_000;
/// White areas smaller than this are highlights, not holes.
const MIN_HOLE: usize = 60;

/// What to remove: nothing, the outer background, or also the white holes enclosed by the drawing.
#[derive(Clone, Copy, PartialEq)]
pub enum Cut {
    Nothing,
    Outside,
    Holes,
}

pub fn run(input: &Path, output: &Path, cut: Cut) -> Result<String, String> {
    let mut table: Vec<Frame> = Vec::new();
    let mut unique: Vec<Vec<u8>> = Vec::new();
    let (w, h) = decode(input, |w, h, px, ms| {
        let mut px = px.to_vec();
        if cut != Cut::Nothing {
            remove_background(&mut px, w, h, cut == Cut::Holes);
            // If the drawing goes out at the top it would look cut off: the previous frame lasts longer instead.
            if let (Some(last), true) = (table.last().copied(), px[..w * 4].chunks(4).any(|p| p[3] > 128)) {
                table.push(Frame { ms, ..last });
                return Ok(());
            }
        }
        premultiply(&mut px);
        let tex = unique.iter().position(|u| same(u, &px)).unwrap_or_else(|| {
            unique.push(px);
            unique.len() - 1
        });
        table.push(Frame { tex: tex as u16, ms });
        if unique.len() * w * h > MAX_BYTES {
            return Err(tr!("the animation is too heavy: it would take more than {0} MB of video memory. Use a shorter or smaller GIF", MAX_BYTES / 1_000_000));
        }
        Ok(())
    })?;
    let crop = bounds(&unique, w, h).ok_or(tr!("the animation came out empty"))?;
    let [cx, cy, cw, ch] = crop.map(|v| v as usize);
    let mut data = Vec::with_capacity(cw * ch * unique.len());
    for px in &unique {
        let mut cut = vec![0; cw * ch * 4];
        // The crop is rounded to blocks of 4; whatever exceeds the canvas stays transparent.
        for y in 0..ch.min(h - cy) {
            let n = cw.min(w - cx) * 4;
            let src = ((cy + y) * w + cx) * 4;
            cut[y * cw * 4..y * cw * 4 + n].copy_from_slice(&px[src..src + n]);
        }
        let start = data.len();
        data.resize(start + cw * ch, 0);
        texpresso::Format::Bc3.compress(&cut, cw, ch, Default::default(), &mut data[start..]);
    }
    let asset = Asset { canvas: [w as u32, h as u32], crop, frames: table, layers: unique.len() as u32, pixels: crate::asset::Pixels::Bc3, data, video: None };
    fs::write(output, asset.encode()).map_err(|e| format!("{}: {e}", output.display()))?;
    Ok(format!("{}: {} frames, {} distinct, {cw}x{ch}, {:.1} MB", output.display(), asset.frames.len(), asset.layers, asset.data.len() as f32 / 1e6))
}

/// Hands over each composed frame, one at a time so memory does not fill up.
/// A folder of SVG files, in name order: one frame each.
fn decode_folder(path: &Path, mut each: impl FnMut(usize, usize, &[u8], u16) -> Result<(), String>) -> Result<(usize, usize), String> {
    let err = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut files: Vec<_> = fs::read_dir(path).map_err(err)?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "svg")).collect();
    files.sort();
    let mut size = None;
    for file in files {
        let frame = Asset::load(&file)?;
        let [w, h] = frame.canvas.map(|v| v as usize);
        if *size.get_or_insert((w, h)) != (w, h) {
            return Err(tr!("{0}: every frame must be the same size", file.display()));
        }
        let mut px = frame.data;
        for p in px.chunks_exact_mut(4).filter(|p| p[3] > 0) {
            let a = p[3] as u32;
            p[..3].iter_mut().for_each(|c| *c = (*c as u32 * 255 / a).min(255) as u8);
        }
        each(w, h, &px, 40)?;
    }
    size.ok_or(tr!("{0}: there is no .svg", path.display()))
}

fn decode(path: &Path, mut each: impl FnMut(usize, usize, &[u8], u16) -> Result<(), String>) -> Result<(usize, usize), String> {
    if path.is_dir() {
        return decode_folder(path, each);
    }
    let err = |e: String| format!("{}: {e}", path.display());
    let file = fs::File::open(path).map_err(|e| err(e.to_string()))?;
    let mut opts = DecodeOptions::new();
    opts.set_color_output(ColorOutput::RGBA);
    let mut dec = opts.read_info(std::io::BufReader::new(file)).map_err(|e| err(e.to_string()))?;
    let (w, h) = (dec.width() as usize, dec.height() as usize);
    let mut canvas = vec![0u8; w * h * 4];
    if w * h > 8192 * 8192 {
        return Err(err(tr!("it is too big").into()));
    }
    while let Some(f) = dec.read_next_frame().map_err(|e| err(e.to_string()))? {
        let before = (f.dispose == DisposalMethod::Previous).then(|| canvas.clone());
        let (fx, fy, fw, fh) = (f.left as usize, f.top as usize, f.width as usize, f.height as usize);
        let inside = |i: usize| (fx + i % fw < w && fy + i / fw < h).then(|| ((fy + i / fw) * w + fx + i % fw) * 4);
        for (i, p) in f.buffer.chunks_exact(4).enumerate() {
            if let (Some(o), true) = (inside(i), p[3] > 0) {
                canvas[o..o + 4].copy_from_slice(p);
            }
        }
        each(w, h, &canvas, f.delay.saturating_mul(10).max(20))?;
        match f.dispose {
            DisposalMethod::Background => (0..fw * fh).filter_map(inside).for_each(|o| canvas[o..o + 4].fill(0)),
            DisposalMethod::Previous => canvas = before.unwrap(),
            _ => {}
        }
    }
    Ok((w, h))
}

fn light(p: &[u8]) -> u8 {
    p[0].min(p[1]).min(p[2])
}

/// Marks everything connected to `stack` that satisfies `ok` and returns what it marked.
fn flood(seen: &mut [bool], stack: &mut Vec<usize>, w: usize, h: usize, ok: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut found = Vec::new();
    while let Some(i) = stack.pop() {
        if seen[i] || !ok(i) {
            continue;
        }
        seen[i] = true;
        found.push(i);
        let (x, y) = (i % w, i / w);
        if x > 0 { stack.push(i - 1) }
        if x + 1 < w { stack.push(i + 1) }
        if y > 0 { stack.push(i - w) }
        if y + 1 < h { stack.push(i + w) }
    }
    found
}

/// Clears the light background connected to the sides and softens the edge of the drawing.
fn remove_background(px: &mut [u8], w: usize, h: usize, holes: bool) {
    let mut bg = vec![false; w * h];
    // Not from below: half-body characters touch that edge.
    let mut stack: Vec<usize> = (0..w).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).collect();
    flood(&mut bg, &mut stack, w, h, |i| light(&px[i * 4..]) >= BG);
    if holes {
        // A hole is the exact white of the background; light hair leans pink.
        let paper = |i: usize| light(&px[i * 4..]) >= 248 && px[i * 4..i * 4 + 3].iter().max().unwrap() - light(&px[i * 4..]) <= 3;
        let mut seen = bg.clone();
        for i in 0..w * h {
            if !seen[i] && paper(i) {
                let region = flood(&mut seen, &mut vec![i], w, h, paper);
                if region.len() >= MIN_HOLE {
                    region.into_iter().for_each(|j| bg[j] = true);
                }
            }
        }
    }
    let src = px.to_vec();
    for i in 0..w * h {
        if bg[i] {
            px[i * 4..i * 4 + 4].fill(0);
            continue;
        }
        let (x, y) = (i % w, i / w);
        let window = |r: usize| {
            let (xs, ys) = (x.saturating_sub(r)..=(x + r).min(w - 1), y.saturating_sub(r)..=(y + r).min(h - 1));
            ys.flat_map(move |yy| xs.clone().map(move |xx| yy * w + xx))
        };
        if !window(1).any(|j| bg[j]) {
            continue;
        }
        // Edge blended with white: recover the line's color and turn the white into transparency.
        let dark = window(2).filter(|&j| !bg[j]).min_by_key(|&j| light(&src[j * 4..])).unwrap();
        let (l, d) = (light(&src[i * 4..]) as f32, light(&src[dark * 4..]) as f32);
        if d < 200. {
            px[i * 4..i * 4 + 3].copy_from_slice(&src[dark * 4..dark * 4 + 3]);
            px[i * 4 + 3] = ((252. - l) / (252. - d) * 255.).clamp(0., 255.) as u8;
        }
    }
}

fn premultiply(px: &mut [u8]) {
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u16;
        p[..3].iter_mut().for_each(|c| *c = (*c as u16 * a / 255) as u8);
    }
}

/// Equal except for the GIF's own noise.
fn same(a: &[u8], b: &[u8]) -> bool {
    let limit = a.len() / 4 / 10_000;
    let differs = |(p, q): &(&[u8], &[u8])| p.iter().zip(*q).any(|(x, y)| x.abs_diff(*y) > 24);
    a.chunks_exact(4).zip(b.chunks_exact(4)).filter(differs).nth(limit).is_none()
}

fn bounds(frames: &[Vec<u8>], w: usize, h: usize) -> Option<[u32; 4]> {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for px in frames {
        for (i, _) in px.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 8) {
            (x0, x1) = (x0.min(i % w), x1.max(i % w + 1));
            (y0, y1) = (y0.min(i / w), y1.max(i / w + 1));
        }
    }
    let up = |v: usize| v.div_ceil(4) as u32 * 4;
    (x1 > x0).then(|| [x0 as u32, y0 as u32, up(x1 - x0), up(y1 - y0)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_the_outer_background() {
        // White canvas with a black frame and a white center that must stay.
        let (w, h) = (9, 9);
        let mut px = vec![255u8; w * h * 4];
        for y in 2..7 {
            for x in 2..7 {
                if x == 2 || x == 6 || y == 2 || y == 6 {
                    px[(y * w + x) * 4..][..3].fill(0);
                }
            }
        }
        remove_background(&mut px, w, h, true);
        assert_eq!(px[3], 0);
        assert_eq!(px[(4 * w + 4) * 4..][..4], [255; 4]);
        assert_eq!(px[(2 * w + 2) * 4 + 3], 255);
        assert_eq!(bounds(&[px], w, h), Some([2, 2, 8, 8]));
    }

    #[test]
    fn animates_a_folder_of_svg() {
        let dir = std::env::temp_dir().join(format!("vitral-frames-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for (i, color) in ["#f00", "#00f"].iter().enumerate() {
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="8" height="8" fill="{color}" opacity=".5"/></svg>"#);
            fs::write(dir.join(format!("{i}.svg")), svg).unwrap();
        }
        let mut seen = Vec::new();
        let size = decode(&dir, |_, _, px, _| {
            seen.push([px[0], px[2], px[3]]);
            Ok(())
        });
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(size, Ok((16, 16)));
        assert!(seen[0][0] >= 253 && seen[1][1] >= 253 && seen[0][2].abs_diff(128) < 2, "{seen:?}");
    }

    #[test]
    fn big_holes_are_cleared_only_on_request() {
        let (w, h) = (16, 16);
        let mut frame = vec![255u8; w * h * 4];
        for i in 0..w * h {
            let (x, y) = (i % w, i / w);
            if (x == 2 || x == 13 || y == 2 || y == 13) && (2..14).contains(&x) && (2..14).contains(&y) {
                frame[i * 4..i * 4 + 3].fill(0);
            }
        }
        for (holes, alpha) in [(false, 255), (true, 0)] {
            let mut px = frame.clone();
            remove_background(&mut px, w, h, holes);
            assert_eq!(px[(8 * w + 8) * 4 + 3], alpha);
        }
    }
}
