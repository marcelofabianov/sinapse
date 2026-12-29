//! Asks GitHub about the open projects inside the current folder, without the window.
//! Usage: cargo run --example github -- <account>

use sinapse_lib::git::GitReader;
use sinapse_lib::github::{Binding, accounts, read, requests};
use sinapse_lib::metrics::Collector;
use sinapse_lib::sessions::SessionReader;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let account = std::env::args().nth(1).ok_or("informe a conta do gh")?;
    eprintln!("contas: {}", accounts().map_or(0, |list| list.len()));
    let mut collector = Collector::new()?;
    collector.sample();
    let sessions = SessionReader::default().poll(&collector.process_samples());
    let projects = GitReader::default().read(&sessions, 0);
    let folder = std::env::current_dir()?;
    let started = std::time::Instant::now();
    let report = read(&requests(&projects, &[Binding { folder, account }]), 0);
    eprintln!("consulta: {} ms", started.elapsed().as_millis());
    println!("{}", serde_json::to_string(&report)?);
    Ok(())
}
