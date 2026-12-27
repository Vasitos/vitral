//! What the computer is playing, through PipeWire's `pw-record`.
use crate::audio::{Ear, HOP, RATE};
use std::{
    io::Read,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
};

pub fn capture(ear: &Ear) -> Result<(), String> {
    // node.passive lets the sound card sleep when nobody else is using it.
    let props = "{ stream.capture.sink=true node.passive=true node.name=vitral media.name=vitral }";
    // PipeWire rounds down to a power of two, for every program at once: with 20 ms the whole system would work in blocks of
    // 512 samples, and with 22 in blocks of 1024.
    // If vitral dies suddenly, it ends by itself on finding nobody to write to.
    let mut child = Command::new("pw-record")
        .args(["-P", props, "--raw", "--format=f32", &format!("--rate={RATE}"), "--channels=1", "--latency=22ms", "-"])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("pw-record: {e}"))?;
    let mut out = child.stdout.take().unwrap();
    let child = Arc::new(Mutex::new(child));
    let other = child.clone();
    ear.on_stop(move || drop(other.lock().unwrap().kill()));
    let mut buf = [0u8; HOP * 4];
    while out.read_exact(&mut buf).is_ok() {
        let mut hop = [0f32; HOP];
        for (s, b) in hop.iter_mut().zip(buf.chunks_exact(4)) {
            *s = f32::from_le_bytes(b.try_into().unwrap());
        }
        ear.push(&hop);
    }
    let mut child = child.lock().unwrap();
    let _ = child.kill();
    Err(format!("pw-record exited ({:?}), trying again in 5 s", child.wait()))
}
