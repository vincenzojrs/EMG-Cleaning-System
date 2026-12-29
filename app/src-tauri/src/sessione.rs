//! La cartella di sessione (formato persistente, versione 1). Gli originali si aprono in sola lettura.

use jiff::Timestamp;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const ANNOTAZIONI: &str = "start_unix_ns,type,end_unix_ns,value,quality,segment\n";
const DECISIONI: &str = "{\"versione\":1,\"decisioni\":[]}\n";

/// Un file scelto: dove sta e com'era al momento della scelta.
#[derive(Debug, Clone, Serialize)]
pub struct Originale {
    #[serde(skip)]
    pub percorso: PathBuf,
    pub nome: String,
    pub byte: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origine {
    Mac,
    Mano,
}

#[derive(Debug, Clone)]
pub struct Accensione {
    pub file: Vec<String>,
    pub causa: Option<u32>,
    /// Ora Unix del primo campione; assente solo senza campioni.
    pub inizio_ms: Option<i64>,
    pub origine: Option<Origine>,
}

#[derive(Debug, Clone)]
pub struct Sessione {
    pub app: String,
    pub fuso: String,
    pub originali: Vec<Originale>,
    pub accensioni: Vec<Accensione>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Esito {
    Creata,
    GiaPresente,
    /// C'è una cartella con lo stesso nome ma con un contenuto diverso: non si tocca.
    GiaPresenteDiversa,
    /// La sessione c'è già, ma questo originale nella cartella manca o è cambiato.
    GiaPresenteAlterata(String),
}

#[derive(Serialize)]
struct Json<'a> {
    versione: u32,
    app: &'a str,
    fuso: &'a str,
    inizio_unix_ns: String,
    originali: &'a [Originale],
    accensioni: Vec<JsonAccensione<'a>>,
}

#[derive(Serialize)]
struct JsonAccensione<'a> {
    file: &'a [String],
    causa: Option<u32>,
    inizio_unix_ns: Option<String>,
    origine_ora: Option<Origine>,
}

/// Nel JSON i nanosecondi sono testo: superano i numeri esatti di JavaScript.
fn ns(ms: i64) -> String {
    (i128::from(ms) * 1_000_000).to_string()
}

pub fn impronta(byte: &[u8]) -> String {
    Sha256::digest(byte)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl Sessione {
    pub fn inizio_ms(&self) -> Option<i64> {
        self.accensioni.iter().filter_map(|a| a.inizio_ms).min()
    }

    /// `EMGPAP-<inizio UTC>-<6 caratteri da impronte degli originali e ore delle accensioni>`.
    pub fn nome(&self) -> Result<String, String> {
        let inizio = self
            .inizio_ms()
            .and_then(|ms| Timestamp::from_millisecond(ms).ok())
            .ok_or("Manca l'ora di inizio della registrazione.")?;
        // In ordine alfabetico: il nome non dipende da come sono elencati i file.
        let mut impronte: Vec<&str> = self.originali.iter().map(|o| o.sha256.as_str()).collect();
        impronte.sort_unstable();
        let mut dati = impronte.concat();
        // In ordine di file, non di ora: una riga per accensione, anche senza ora.
        let mut accensioni: Vec<&Accensione> = self.accensioni.iter().collect();
        accensioni.sort_by(|a, b| a.file.cmp(&b.file));
        for a in accensioni {
            let origine = match a.origine {
                Some(Origine::Mac) => "mac",
                Some(Origine::Mano) => "mano",
                None => "null",
            };
            let ora = a.inizio_ms.map_or("null".into(), ns);
            dati += &format!("\n{ora},{origine}");
        }
        Ok(format!(
            "EMGPAP-{}-{}",
            inizio.strftime("%Y-%m-%dT%H-%M-%S%.3fZ"),
            &impronta(dati.as_bytes())[..6]
        ))
    }

    fn json(&self) -> Result<String, String> {
        let json = Json {
            versione: 1,
            app: &self.app,
            fuso: &self.fuso,
            inizio_unix_ns: ns(self.inizio_ms().ok_or("Manca l'ora di inizio.")?),
            originali: &self.originali,
            accensioni: self
                .accensioni
                .iter()
                .map(|a| JsonAccensione {
                    file: &a.file,
                    causa: a.causa,
                    inizio_unix_ns: a.inizio_ms.map(ns),
                    origine_ora: a.origine,
                })
                .collect(),
        };
        let testo = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
        Ok(testo + "\n")
    }
}

fn scrivi(percorso: &Path, contenuto: &[u8]) -> io::Result<()> {
    let mut file = File::create_new(percorso)?;
    file.write_all(contenuto)?;
    file.sync_all()
}

/// Ciò che dice se è la stessa sessione: il resto (fuso, versione, campi sconosciuti) no.
const CONFRONTATI: [(&str, &[&str]); 2] = [
    ("originali", &["nome", "byte", "sha256"]),
    (
        "accensioni",
        &["file", "causa", "inizio_unix_ns", "origine_ora"],
    ),
];

fn confrontati(testo: &str) -> Option<Vec<serde_json::Value>> {
    let json: serde_json::Value = serde_json::from_str(testo).ok()?;
    let mut valori = Vec::new();
    for (elenco, campi) in CONFRONTATI {
        for voce in json.get(elenco)?.as_array()? {
            valori.extend(campi.iter().map(|c| voce[*c].clone()));
        }
    }
    Some(valori)
}

/// Cosa c'è nella cartella che esiste già. Si legge soltanto.
fn gia_presente(finale: &Path, sessione: &Sessione, json: &str) -> Esito {
    let scritta = fs::read_to_string(finale.join("sessione.json")).ok();
    if scritta.and_then(|t| confrontati(&t)) != confrontati(json) {
        return Esito::GiaPresenteDiversa;
    }
    let alterato = sessione.originali.iter().find(|o| {
        !fs::read(finale.join("originali").join(&o.nome))
            .is_ok_and(|byte| impronta(&byte) == o.sha256)
    });
    match alterato {
        Some(o) => Esito::GiaPresenteAlterata(o.nome.clone()),
        None => Esito::GiaPresente,
    }
}

/// Una cartella nascosta nuova, accanto a quella finale.
fn temporanea(cartella: &Path, nome: &str) -> io::Result<PathBuf> {
    let mut n = 0;
    loop {
        let percorso = cartella.join(format!(".{nome}.{}-{n}.tmp", std::process::id()));
        match fs::create_dir(&percorso) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => n += 1,
            esito => return esito.map(|()| percorso),
        }
    }
}

/// Copia un originale e rilegge la copia: entrambe le impronte devono essere quelle della scelta.
fn copia(o: &Originale, dir: &Path) -> Result<(), String> {
    let errore = |e: io::Error| format!("{}: copia non riuscita ({e}).", o.nome);
    let byte = fs::read(&o.percorso).map_err(errore)?;
    if impronta(&byte) != o.sha256 {
        return Err(format!(
            "{} è cambiato dopo la scelta: scegli di nuovo i file.",
            o.nome
        ));
    }
    let copia = dir.join(&o.nome);
    scrivi(&copia, &byte).map_err(errore)?;
    if impronta(&fs::read(&copia).map_err(errore)?) != o.sha256 {
        return Err(format!(
            "{}: la copia non è identica all'originale.",
            o.nome
        ));
    }
    Ok(())
}

/// Su Windows una cartella non si apre come file: lì non si sincronizza.
fn sincronizza(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

fn riempi(dir: &Path, sessione: &Sessione, json: &str) -> Result<(), String> {
    let errore = |e: io::Error| format!("Scrittura non riuscita ({e}).");
    let originali = dir.join("originali");
    fs::create_dir(&originali).map_err(errore)?;
    for o in &sessione.originali {
        copia(o, &originali)?;
    }
    for (file, testo) in [
        ("sessione.json", json),
        ("annotations.csv", ANNOTAZIONI),
        ("decisioni.json", DECISIONI),
    ] {
        scrivi(&dir.join(file), testo.as_bytes()).map_err(errore)?;
    }
    sincronizza(&originali).map_err(errore)?;
    sincronizza(dir).map_err(errore)
}

/// Tutto o niente: si scrive in una cartella temporanea e poi si rinomina.
pub fn crea(cartella: &Path, sessione: &Sessione) -> Result<Esito, String> {
    let nome = sessione.nome()?;
    let json = sessione.json()?;
    let finale = cartella.join(&nome);
    if finale.exists() {
        return Ok(gia_presente(&finale, sessione, &json));
    }
    let errore = |e: io::Error| format!("Scrittura non riuscita ({e}).");
    let provvisoria = temporanea(cartella, &nome).map_err(errore)?;
    let esito = riempi(&provvisoria, sessione, &json).and_then(|()| {
        if finale.exists() {
            return Ok(gia_presente(&finale, sessione, &json));
        }
        fs::rename(&provvisoria, &finale).map_err(errore)?;
        sincronizza(cartella).map_err(errore)?;
        Ok(Esito::Creata)
    });
    // Si toglie solo la temporanea creata qui; dopo la rinomina non c'è più.
    if provvisoria.exists() {
        let _ = fs::remove_dir_all(&provvisoria);
    }
    esito
}
