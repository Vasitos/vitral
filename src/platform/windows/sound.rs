//! What the computer is playing: on Windows, recording from a sound output gives what is playing on it.
use crate::audio::{Ear, Reducer};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{sync::{Arc, mpsc}, time::Duration};

pub fn capture(ear: &Arc<Ear>) -> Result<(), String> {
    let find = || cpal::default_host().default_output_device().ok_or(tr!("there is no sound output").to_string());
    let id = |d: &cpal::Device| d.id().map(|i| i.to_string()).unwrap_or_default();
    let device = find()?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let channels = config.channels().max(1) as usize;
    let mut reducer = Reducer::new(config.sample_rate() as f32);
    let (tx, broken) = mpsc::channel();
    let to = ear.clone();
    let hear = move |data: &[f32], _: &cpal::InputCallbackInfo| {
        data.chunks_exact(channels).filter_map(|f| reducer.push(f)).for_each(|hop| to.push(&hop));
    };
    let fail = move |e: cpal::Error| drop(tx.send(e.to_string()));
    let stream = device.build_input_stream(config.config(), hear, fail, None).map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    while !ear.stopped() {
        if let Ok(e) = broken.recv_timeout(Duration::from_secs(2)) {
            return Err(e);
        }
        // The output changed, for example when plugging in headphones.
        if find().is_ok_and(|now| id(&now) != id(&device)) {
            return Ok(());
        }
    }
    Ok(())
}
