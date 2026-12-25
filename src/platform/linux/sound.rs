//! What the computer is playing, through PipeWire's `pw-record`.
use crate::audio::{Ear, HOP, RATE};
use rustix::process::{Signal, set_parent_process_death_signal};
use std::{
    io::Read,
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
};

pub fn capture(ear: &Ear) -> Result<(), String> {
    // node.passive lets the sound card sleep when nobody else is using it.
    let props = "{ stream.capture.sink=true node.passive=true node.name=vitral media.name=vitral }";
    let mut record = Command::new("pw-record");
    // Do not keep recording if vitral dies suddenly.
    unsafe { record.pre_exec(|| Ok(set_parent_process_death_signal(Some(Signal::TERM))?)) };
    let mut child = record
        .args(["-P", props, "--raw", "--format=f32", &format!("--rate={RATE}"), "--channels=1", "--latency=20ms", "-"])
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
