//! Prints the usage limits of Claude and Codex, without the window.
//! Usage: cargo run --example limites [-- atualizar]

use std::path::PathBuf;

use sinapse_lib::quotas::{QuotaReader, refresh_codex};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME não definido")?);
    let mut reader = QuotaReader::new(&home);
    let started = std::time::Instant::now();
    println!("{}", serde_json::to_string(&reader.poll())?);
    eprintln!("leitura: {} ms", started.elapsed().as_millis());
    if std::env::args().nth(1).as_deref() == Some("atualizar") {
        reader.refreshed(refresh_codex(&home)?);
        println!("{}", serde_json::to_string(&reader.poll())?);
        eprintln!("com a consulta: {} ms", started.elapsed().as_millis());
    }
    Ok(())
}
