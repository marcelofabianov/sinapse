//! Prints the open AI sessions as JSON, without opening the window.
//! Usage: cargo run --example sessoes

use std::thread;
use std::time::Instant;

use sinapse_lib::metrics::{Collector, SAMPLE_INTERVAL};
use sinapse_lib::sessions::SessionReader;

const TICKS: u32 = 5;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut collector = Collector::new()?;
    let mut reader = SessionReader::default();
    let mut sessions = Vec::new();
    for _ in 0..TICKS {
        if collector.sample().processes_updated {
            let started = Instant::now();
            sessions = reader.poll(&collector.process_samples());
            eprintln!("leitura: {} ms", started.elapsed().as_millis());
        }
        thread::sleep(SAMPLE_INTERVAL);
    }
    println!("{}", serde_json::to_string(&sessions)?);
    Ok(())
}
