//! La cartella di lavoro, in `preferenze.json` nella cartella di configurazione.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const FILE: &str = "preferenze.json";

/// La cartella salvata, solo se esiste ancora. Un file illeggibile vale come nessuna scelta.
pub fn ricordata(config: &Path) -> Option<PathBuf> {
    let testo = fs::read_to_string(config.join(FILE)).ok()?;
    let json: serde_json::Value = serde_json::from_str(&testo).ok()?;
    let cartella = PathBuf::from(json.get("cartella")?.as_str()?);
    cartella.is_dir().then_some(cartella)
}

pub fn ricorda(config: &Path, cartella: &Path) -> io::Result<()> {
    let cartella = cartella
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "percorso non UTF-8"))?;
    fs::create_dir_all(config)?;
    let json = serde_json::json!({ "cartella": cartella });
    fs::write(config.join(FILE), json.to_string())
}
