//! Scrive una notte sintetica del logger in una cartella, senza sovrascrivere.
//! Uso: cargo run --example genera_notte -- <cartella>

#[path = "../tests/sintetico/mod.rs"]
mod sintetico;

use std::io::Write;
use std::path::PathBuf;

fn main() -> std::io::Result<()> {
    let Some(cartella) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("Uso: cargo run --example genera_notte -- <cartella>");
        std::process::exit(1);
    };
    std::fs::create_dir_all(&cartella)?;
    for (nome, testo) in sintetico::notte(1) {
        let percorso = cartella.join(nome);
        std::fs::File::create_new(&percorso)?.write_all(testo.as_bytes())?;
        println!("{}", percorso.display());
    }
    Ok(())
}
