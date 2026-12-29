//! Prints the collected metrics as JSON lines, without opening the window.
//! Usage: cargo run --example coleta -- [samples]

use std::thread;

use sinapse_lib::metrics::{Collector, SAMPLE_INTERVAL};

const DEFAULT_SAMPLES: usize = 8;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let samples = match std::env::args().nth(1) {
        Some(value) => value.parse()?,
        None => DEFAULT_SAMPLES,
    };
    let mut collector = Collector::new()?;
    for _ in 0..samples {
        thread::sleep(SAMPLE_INTERVAL);
        println!("{}", serde_json::to_string(&collector.sample())?);
    }
    Ok(())
}
