//! La cartella di lavoro, in `preferenze.json` nella cartella di configurazione.

use crate::annotazioni;
use serde_json::{Map, Value};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const FILE: &str = "preferenze.json";

/// Ciò che è salvato; un file illeggibile vale vuoto.
fn preferenze(config: &Path) -> Map<String, Value> {
    fs::read_to_string(config.join(FILE))
        .ok()
        .and_then(|testo| serde_json::from_str(&testo).ok())
        .unwrap_or_default()
}

/// Scrive una voce senza perdere le altre.
fn salva(config: &Path, campo: &str, valore: Value) -> io::Result<()> {
    let mut preferenze = preferenze(config);
    preferenze.insert(campo.into(), valore);
    fs::create_dir_all(config)?;
    let testo = Value::from(preferenze).to_string();
    annotazioni::sostituisci(&config.join(FILE), testo.as_bytes())
}

/// La cartella salvata, solo se esiste ancora.
pub fn ricordata(config: &Path) -> Option<PathBuf> {
    let cartella = PathBuf::from(preferenze(config).get("cartella")?.as_str()?);
    cartella.is_dir().then_some(cartella)
}

pub fn ricorda(config: &Path, cartella: &Path) -> io::Result<()> {
    let cartella = cartella
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "percorso non UTF-8"))?;
    salva(config, "cartella", cartella.into())
}
