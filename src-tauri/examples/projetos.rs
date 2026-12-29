//! Prints the worktrees of the projects with an open session, without the window.
//! Usage: cargo run --example projetos

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use sinapse_lib::git::GitReader;
use sinapse_lib::metrics::Collector;
use sinapse_lib::sessions::SessionReader;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut collector = Collector::new()?;
    collector.sample();
    let sessions = SessionReader::default().poll(&collector.process_samples());
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
    let started = Instant::now();
    let projects = GitReader::default().read(&sessions, now);
    eprintln!("leitura: {} ms", started.elapsed().as_millis());
    println!("{}", serde_json::to_string(&projects)?);
    Ok(())
}
