//! Videos, decoded by the system's `ffmpeg` in a process of its own. It gives frames through a pipe: when nobody takes them,
//! because the wallpaper is covered or paused, it waits without using the processor.
use crate::config::Config;
use std::{
    io::{BufRead, BufReader, ErrorKind, Read},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, Sender, channel, sync_channel},
    thread,
};

/// The files it opens, and as what: `ffmpeg` never guesses, because some formats can name other files.
pub const KINDS: [(&str, &str); 4] = [("mp4", "mov"), ("mov", "mov"), ("webm", "matroska"), ("mkv", "matroska")];
/// A bigger one is made smaller while decoding.
const WIDTH: u32 = 3840;
const LIGHT_WIDTH: u32 = 2560;

#[derive(Debug)]
pub struct Video {
    ffmpeg: Child,
    frames: Receiver<Vec<u8>>,
    /// The ones already shown go back, to be filled again.
    used: Sender<Vec<u8>>,
    pub size: [u32; 2],
    /// Its brightness goes from 0 to 255, as phones record, and not from 16 to 235.
    pub full: bool,
    /// Seconds each frame lasts, and when the next one is due.
    every: f32,
    due: f32,
}

pub fn kind(path: &Path) -> Option<&'static str> {
    let end = path.extension()?.to_str()?;
    KINDS.iter().find(|k| k.0.eq_ignore_ascii_case(end)).map(|k| k.1)
}

/// Bytes in a frame: brightness for every pixel, and two colors for every four.
fn bytes([w, h]: [u32; 2]) -> usize {
    w as usize * h as usize * 3 / 2
}

/// Size, frames per second and whether the brightness is full, from `YUV4MPEG2 W1920 H1080 F30:1 …`
fn header(line: &str) -> Option<([u32; 2], f32, bool)> {
    let mut words = line.split_whitespace();
    let mut get = |c: char| words.by_ref().find_map(|w| w.strip_prefix(c));
    let size = [get('W')?.parse().ok()?, get('H')?.parse().ok()?];
    let (a, b) = get('F')?.split_once(':')?;
    let fps = a.parse::<f32>().ok()? / b.parse::<f32>().ok()?;
    let good = size.iter().all(|v| (2..=8192).contains(v) && v % 2 == 0) && (0.1..=1000.).contains(&fps);
    good.then_some((size, fps, line.contains("XCOLORRANGE=FULL")))
}

fn unreadable() -> &'static str {
    tr!("ffmpeg could not read that video")
}

fn missing(e: std::io::Error) -> String {
    if e.kind() == ErrorKind::NotFound { tr!("videos need ffmpeg: install it and try again").into() } else { format!("ffmpeg: {e}") }
}

/// Copies a video to use it in a wallpaper: without sound and without what the camera wrote, which tells where it was. One
/// that is too heavy to play all day is made lighter, if this `ffmpeg` knows how.
pub fn bring(file: &Path, out: &Path) -> Result<(), String> {
    let v = Video::start(file, 1000)?;
    let heavy = v.size[0] > LIGHT_WIDTH || v.every < 1. / 31.;
    drop(v);
    let shape = format!("fps='min(source_fps,30)',scale='trunc(min(iw,{LIGHT_WIDTH})/2)*2':-2,format=yuv420p");
    let save = |how: &[&str]| -> Result<(), String> {
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-nostdin", "-v", "quiet", "-y", "-protocol_whitelist", "file,pipe", "-threads", "4", "-f", kind(file).unwrap_or("mov"), "-i"]);
        cmd.arg(format!("file:{}", file.display())).args(["-map", "0:v:0", "-map_metadata", "-1", "-map_chapters", "-1"]).args(how).arg(format!("file:{}", out.display()));
        let done = crate::no_console(&mut cmd).status().map_err(missing)?;
        if done.success() { Ok(()) } else { Err(unreadable().into()) }
    };
    let lighter = || save(&["-vf", &shape, "-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-threads", "4"]);
    if heavy && lighter().is_ok() { Ok(()) } else { save(&["-c", "copy"]) }
}

impl Video {
    pub fn open(path: &Path) -> Result<Self, String> {
        Self::start(path, Config::load().unwrap_or_default().fps)
    }

    /// `fps` is how many frames per second it gives, at most.
    fn start(path: &Path, fps: u32) -> Result<Self, String> {
        let bad = || unreadable().to_string();
        let as_what = kind(path).ok_or_else(bad)?;
        // The graphics card turns it into colors: here that would cost several times more than decoding.
        let shape = format!("fps='min(source_fps,{fps})',scale='trunc(min(iw,{WIDTH})/2)*2':-2,format=yuv420p");
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-nostdin", "-v", "quiet", "-protocol_whitelist", "file,pipe", "-threads", "2", "-filter_threads", "1", "-stream_loop", "-1", "-f", as_what, "-i"]);
        cmd.arg(format!("file:{}", path.display())).args(["-map", "0:v:0", "-vf", &shape, "-f", "yuv4mpegpipe", "-strict", "-1", "-"]);
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut ffmpeg = crate::no_console(&mut cmd).spawn().map_err(missing)?;
        let mut out = BufReader::new(ffmpeg.stdout.take().ok_or_else(bad)?);
        let (give, frames) = sync_channel(1);
        let (used, empty) = channel::<Vec<u8>>();
        let mut line = Vec::new();
        let read = out.by_ref().take(300).read_until(b'\n', &mut line);
        let Some((size, fps, full)) = read.ok().and_then(|_| header(&String::from_utf8_lossy(&line))) else {
            let _ = ffmpeg.kill();
            let _ = ffmpeg.wait();
            return Err(bad());
        };
        thread::spawn(move || {
            loop {
                let mut frame = empty.try_recv().unwrap_or_default();
                frame.resize(bytes(size), 0);
                line.clear();
                // It ends when `ffmpeg` does, or when the video is no longer needed.
                if out.by_ref().take(300).read_until(b'\n', &mut line).is_err() || !line.starts_with(b"FRAME") || out.read_exact(&mut frame).is_err() || give.send(frame).is_err() {
                    break;
                }
            }
        });
        Ok(Video { ffmpeg, frames, used, size, full, every: 1. / fps, due: 0. })
    }

    /// What is shown until the first frame arrives: black.
    pub fn black(&self) -> Vec<u8> {
        let light = self.size[0] as usize * self.size[1] as usize;
        let mut all = vec![128; bytes(self.size)];
        all[..light].fill(16);
        all
    }

    /// The frame for this moment, if it is not the one already given. With `wait` it is never late, as snapshots need.
    pub fn frame(&mut self, now: f32, wait: bool) -> Option<Vec<u8>> {
        // After a pause it goes on from where it was.
        if (now - self.due).abs() > 0.5 {
            self.due = now;
        }
        let mut last = None;
        while self.due <= now {
            let new = if wait { self.frames.recv().ok() } else { self.frames.try_recv().ok() };
            let Some(new) = new else { break };
            self.due += self.every;
            if let Some(skipped) = last.replace(new) {
                self.give_back(skipped);
            }
        }
        last
    }

    pub fn give_back(&self, frame: Vec<u8>) {
        let _ = self.used.send(frame);
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        let _ = self.ffmpeg.kill();
        let _ = self.ffmpeg.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reads_the_header() {
        assert_eq!(header("YUV4MPEG2 W1920 H1080 F30000:1001 Ip A1:1 C420mpeg2 XYSCSS=420MPEG2\n").map(|h| h.0), Some([1920, 1080]));
        for bad in ["", "YUV4MPEG2 W1920", "YUV4MPEG2 W0 H0 F30:1", "YUV4MPEG2 W99999 H2 F30:1", "YUV4MPEG2 W3 H2 F30:1", "YUV4MPEG2 W2 H2 F30:0"] {
            assert_eq!(header(bad), None, "{bad}");
        }
    }

    /// Where there is no `ffmpeg` it only checks that it says so.
    #[test]
    fn plays_in_a_loop_and_rejects_what_is_not_a_video() {
        let dir = std::env::temp_dir().join(format!("vitral-video-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.mkv");
        // Two seconds: the first one white and the other black.
        let made = Command::new("ffmpeg").args(["-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "color=white:s=64x32:r=10:d=1,tpad=stop_duration=1:color=black", "-c:v", "ffv1"]).arg(&file).status();
        if made.is_err() {
            fs::write(&file, "").unwrap();
            assert!(Video::open(&file).unwrap_err().contains("need ffmpeg"));
        } else {
            let mut v = Video::open(&file).unwrap();
            assert_eq!((v.size, v.black().len()), ([64, 32], 64 * 32 * 3 / 2));
            let mut light = Vec::new();
            for i in 0..45 {
                if let Some(f) = v.frame(i as f32 / 10. + 0.01, true) {
                    light.push(f[0] > 128);
                    v.give_back(f);
                }
            }
            assert!(light[2] && !light[15] && light[25] && !light[35], "{light:?}");
            let big = Command::new("ffmpeg").args(["-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "color=white:s=2600x32:r=60:d=0.2", "-metadata", "location=+4.6-74.1/", "-c:v", "ffv1"]).arg(dir.join("big.mkv")).status();
            assert!(big.unwrap().success());
            bring(&dir.join("big.mkv"), &dir.join("small.mkv")).unwrap();
            let v = Video::start(&dir.join("small.mkv"), 1000).unwrap();
            assert!(v.size == [2600, 32] || (v.size[0], v.every) == (2560, 1. / 30.), "{:?}", v.size);
            assert!(!fs::read(dir.join("small.mkv")).unwrap().windows(9).any(|w| w == b"+4.6-74.1"));
            fs::write(dir.join("b.mp4"), "#EXTM3U\n/etc/passwd\n").unwrap();
            assert!(Video::open(&dir.join("b.mp4")).unwrap_err().contains("could not read"));
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
