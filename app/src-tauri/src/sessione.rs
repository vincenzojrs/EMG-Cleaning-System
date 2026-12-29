//! La cartella di sessione (formato persistente, versione 1). Gli originali si aprono in sola lettura.

use crate::annotazioni::sostituisci;
use crate::contrazioni::Regola;
use crate::logger::{self, leggi, FileLogger};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub(crate) const ANNOTAZIONI: &str = "start_unix_ns,type,end_unix_ns,value,quality,segment\n";
const DECISIONI: &str = "{\"versione\":1,\"decisioni\":[]}\n";

/// Un file scelto: dove sta e com'era al momento della scelta.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Originale {
    #[serde(skip)]
    pub percorso: PathBuf,
    pub nome: String,
    pub byte: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origine {
    Ntp,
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
                Some(Origine::Ntp) => "ntp",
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

const ROVINATA: &str = "sessione.json è rovinato o incompleto.";

/// I tratti della prova di massima stretta, intervalli semiaperti in ms; oppure perché il
/// campo c'è ma non si capisce.
pub type Prova = Result<Vec<(i64, i64)>, &'static str>;

const PROVA: &str = "prova_massimo";
const PROVA_ILLEGGIBILE: &str =
    "Il campo prova_massimo di sessione.json non si legge: non lo sovrascrivo.";
const REGOLA: &str = "regola_contrazioni";
const REGOLA_ILLEGGIBILE: &str = "Il campo regola_contrazioni di sessione.json non si legge: valgono i valori predefiniti e non lo sovrascrivo.";
const REGOLA_NON_SCRITTA: &str =
    "Non riesco a scrivere sessione.json: controlla spazio e permessi, poi riprova.";
const CAMBIATA: &str = "sessione.json è cambiato sul disco dopo l'apertura: non lo sovrascrivo. Chiudi la sessione e riaprila.";
const PROVA_NON_SCRITTA: &str = "Non riesco a scrivere sessione.json. I tratti scelti restano a schermo: controlla spazio e permessi, poi riprova.";

/// Lo scarto con l'orologio del PAP, in ns, da sommare ai tempi esportati; oppure perché il
/// campo c'è ma non si capisce.
pub type Scarto = Result<i64, &'static str>;

const SCARTO: &str = "scarto_pap_ns";
pub const SCARTO_MASSIMO_S: i64 = 86_400;
const SCARTO_ILLEGGIBILE: &str = "Il campo scarto_pap_ns di sessione.json non si legge: non lo sovrascrivo e non posso esportare.";
const SCARTO_NON_SCRITTO: &str =
    "Non riesco a scrivere sessione.json: controlla spazio e permessi, poi riprova.";

fn scarto(json: &serde_json::Value) -> Scarto {
    let Some(campo) = json.get(SCARTO) else {
        return Ok(0);
    };
    campo
        .as_str()
        .and_then(|ns| ns.parse::<i64>().ok())
        .filter(|ns| ns.unsigned_abs() <= SCARTO_MASSIMO_S as u64 * 1_000_000_000)
        // Lo shift è a secondi interi: il resto non si potrebbe mostrare.
        .filter(|ns| ns % 1_000_000_000 == 0)
        .ok_or(SCARTO_ILLEGGIBILE)
}

fn prova(json: &serde_json::Value) -> Prova {
    let Some(campo) = json.get(PROVA) else {
        return Ok(Vec::new());
    };
    let ms = |ns: &serde_json::Value| Some(ns.as_str()?.parse::<i64>().ok()? / 1_000_000);
    campo
        .as_array()
        .and_then(|tratti| {
            tratti
                .iter()
                .map(|t| Some((ms(&t["inizio_unix_ns"])?, ms(&t["fine_unix_ns"])?)))
                .collect()
        })
        .ok_or(PROVA_ILLEGGIBILE)
}

/// La regola di questa notte: senza il campo valgono i valori predefiniti.
pub type RegolaLetta = Result<Regola, &'static str>;

fn regola(json: &serde_json::Value) -> RegolaLetta {
    let Some(campo) = json.get(REGOLA) else {
        return Ok(Regola::default());
    };
    Regola::deserialize(campo)
        .ok()
        .filter(|r| r.controlla().is_ok())
        .ok_or(REGOLA_ILLEGGIBILE)
}

/// I limiti del pad: soglia sopra il riposo e durata minima.
pub const SOGLIE_MV: std::ops::RangeInclusive<i16> = 5..=200;
pub const DURATE_MS: std::ops::RangeInclusive<i64> = 50..=5000;

/// Dove sta il pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Regolazione {
    pub soglia_mv: i16,
    pub durata_ms: i64,
}

impl Default for Regolazione {
    fn default() -> Self {
        Self {
            soglia_mv: 40,
            durata_ms: 250,
        }
    }
}

impl Regolazione {
    pub fn valida(&self) -> bool {
        SOGLIE_MV.contains(&self.soglia_mv) && DURATE_MS.contains(&self.durata_ms)
    }
}

/// Il pad di una notte e i tratti cancellati, intervalli semiaperti in ms.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Salvata {
    pub regolazione: Regolazione,
    pub cancellati: Vec<(i64, i64)>,
}

/// `None` in una notte mai regolata; oppure perché il campo c'è ma non si capisce.
pub type AttivitaLetta = Result<Option<Salvata>, &'static str>;

const ATTIVITA: &str = "attivita";
const ATTIVITA_ILLEGGIBILE: &str =
    "Il campo attivita di sessione.json non si legge: non lo sovrascrivo.";
const ATTIVITA_NON_SCRITTA: &str =
    "Non riesco a scrivere sessione.json: controlla spazio e permessi, poi riprova.";

/// `soglia_mv` e `durata_ms`, se stanno nei limiti del pad.
pub(crate) fn regolazione(campo: &serde_json::Value) -> Option<Regolazione> {
    let letta = Regolazione {
        soglia_mv: i16::try_from(campo["soglia_mv"].as_i64()?).ok()?,
        durata_ms: campo["durata_ms"].as_i64()?,
    };
    letta.valida().then_some(letta)
}

fn salvata(campo: &serde_json::Value) -> Option<Salvata> {
    let ms = |ns: &serde_json::Value| Some(ns.as_str()?.parse::<i64>().ok()? / 1_000_000);
    let cancellati = campo["cancellati"]
        .as_array()?
        .iter()
        .map(|t| {
            let tratto = (ms(&t["inizio_unix_ns"])?, ms(&t["fine_unix_ns"])?);
            (tratto.1 > tratto.0).then_some(tratto)
        })
        .collect::<Option<_>>()?;
    Some(Salvata {
        regolazione: regolazione(campo)?,
        cancellati,
    })
}

fn attivita(json: &serde_json::Value) -> AttivitaLetta {
    let Some(campo) = json.get(ATTIVITA) else {
        return Ok(None);
    };
    salvata(campo).map(Some).ok_or(ATTIVITA_ILLEGGIBILE)
}

/// Riscrive solo `attivita`.
pub fn scrivi_attivita(dir: &Path, letto: &str, nuova: &Salvata) -> Result<String, String> {
    let cancellati: Vec<_> = nuova
        .cancellati
        .iter()
        .map(|&(da, a)| serde_json::json!({"inizio_unix_ns": ns(da), "fine_unix_ns": ns(a)}))
        .collect();
    let valore = serde_json::json!({
        "soglia_mv": nuova.regolazione.soglia_mv,
        "durata_ms": nuova.regolazione.durata_ms,
        "cancellati": cancellati,
    });
    let leggibile = |json: &serde_json::Value| attivita(json).map(drop);
    let campo = (ATTIVITA, Some(valore));
    scrivi_campo(dir, letto, campo, leggibile, ATTIVITA_NON_SCRITTA)
}

/// Riscrive un solo campo (senza valore lo toglie), se sul disco c'è ancora `letto` e il
/// campo di prima si capisce. Gli altri restano, in ordine alfabetico.
fn scrivi_campo(
    dir: &Path,
    letto: &str,
    (campo, valore): (&str, Option<serde_json::Value>),
    leggibile: impl Fn(&serde_json::Value) -> Result<(), &'static str>,
    non_scritto: &str,
) -> Result<String, String> {
    let file = dir.join("sessione.json");
    if fs::read(&file).map_err(|_| non_scritto)? != letto.as_bytes() {
        return Err(CAMBIATA.into());
    }
    let mut json: serde_json::Value = serde_json::from_str(letto).map_err(|_| ROVINATA)?;
    leggibile(&json)?;
    let campi = json.as_object_mut().ok_or(ROVINATA)?;
    match valore {
        Some(valore) => campi.insert(campo.into(), valore),
        None => campi.remove(campo),
    };
    let testo = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())? + "\n";
    sostituisci(&file, testo.as_bytes()).map_err(|_| non_scritto)?;
    Ok(testo)
}

/// Riscrive solo `prova_massimo`. Restituisce il testo scritto.
pub fn scrivi_prova(dir: &Path, letto: &str, tratti: &[(i64, i64)]) -> Result<String, String> {
    let valore = (!tratti.is_empty()).then(|| {
        tratti
            .iter()
            .map(|&(da, a)| serde_json::json!({"inizio_unix_ns": ns(da), "fine_unix_ns": ns(a)}))
            .collect()
    });
    let leggibile = |json: &serde_json::Value| prova(json).map(drop);
    scrivi_campo(dir, letto, (PROVA, valore), leggibile, PROVA_NON_SCRITTA)
}

/// Riscrive solo `regola_contrazioni`; i valori predefiniti non si scrivono.
pub fn scrivi_regola(dir: &Path, letto: &str, nuova: &Regola) -> Result<String, String> {
    nuova.controlla()?;
    let valore = (*nuova != Regola::default())
        .then(|| serde_json::to_value(nuova))
        .transpose()
        .map_err(|e| e.to_string())?;
    let leggibile = |json: &serde_json::Value| regola(json).map(drop);
    scrivi_campo(dir, letto, (REGOLA, valore), leggibile, REGOLA_NON_SCRITTA)
}

/// Riscrive solo `scarto_pap_ns`; lo scarto zero non si scrive.
pub fn scrivi_scarto(dir: &Path, letto: &str, secondi: i64) -> Result<String, String> {
    if secondi.unsigned_abs() > SCARTO_MASSIMO_S as u64 {
        return Err("Lo shift è al massimo di 24 ore.".into());
    }
    let valore = (secondi != 0).then(|| (secondi * 1_000_000_000).to_string().into());
    let leggibile = |json: &serde_json::Value| scarto(json).map(drop);
    scrivi_campo(dir, letto, (SCARTO, valore), leggibile, SCARTO_NON_SCRITTO)
}

#[derive(Deserialize)]
struct Scritta {
    app: String,
    fuso: String,
    originali: Vec<Originale>,
    accensioni: Vec<ScrittaAccensione>,
}

#[derive(Deserialize)]
struct ScrittaAccensione {
    file: Vec<String>,
    causa: Option<u32>,
    inizio_unix_ns: Option<String>,
    origine_ora: Option<Origine>,
}

/// Il nome di una voce e non un percorso.
fn semplice(nome: &str) -> bool {
    Path::new(nome).file_name() == Some(nome.as_ref())
}

/// `sessione.json` letto, ancora senza le accensioni unite.
fn leggi_json(dir: &Path) -> Result<Letta, String> {
    let testo = fs::read_to_string(dir.join("sessione.json")).map_err(|_| ROVINATA)?;
    let json: serde_json::Value = serde_json::from_str(&testo).map_err(|_| ROVINATA)?;
    if json["versione"].as_u64().is_some_and(|v| v > 1) {
        return Err("Creata da una versione più recente di EMGPAP: aggiorna l'app.".into());
    }
    if json["versione"] != 1 {
        return Err(ROVINATA.into());
    }
    let (prova, regola, scarto) = (prova(&json), regola(&json), scarto(&json));
    let attivita = attivita(&json);
    let scritta: Scritta = serde_json::from_value(json).map_err(|_| ROVINATA)?;
    let accensioni = scritta
        .accensioni
        .into_iter()
        .map(|a| {
            let inizio_ms = match a.inizio_unix_ns {
                None => None,
                Some(ns) => Some(
                    ns.parse::<i128>()
                        .ok()
                        .and_then(|ns| i64::try_from(ns / 1_000_000).ok())
                        .filter(|&ms| Timestamp::from_millisecond(ms).is_ok())
                        .ok_or(ROVINATA)?,
                ),
            };
            Ok(Accensione {
                file: a.file,
                causa: a.causa,
                inizio_ms,
                origine: a.origine_ora,
            })
        })
        .collect::<Result<Vec<_>, &str>>()?;
    let sessione = Sessione {
        app: scritta.app,
        fuso: scritta.fuso,
        originali: scritta.originali,
        accensioni,
    };
    // I nomi vengono da un file: nessuno deve poter indicare un percorso.
    let elencato = |f: &String| sessione.originali.iter().any(|o| o.nome == *f);
    let valida = sessione.inizio_ms().is_some()
        && sessione.originali.iter().all(|o| semplice(&o.nome))
        && sessione
            .accensioni
            .iter()
            .all(|a| !a.file.is_empty() && a.file.iter().all(elencato));
    if valida {
        Ok(Letta {
            sessione,
            unite: Vec::new(),
            prova,
            regola,
            scarto,
            attivita,
            testo,
        })
    } else {
        Err(ROVINATA.into())
    }
}

/// L'unione è quella scritta in `accensioni.file`: non si ricalcola.
fn unisci(sessione: &Sessione, file: &[FileLogger]) -> Vec<logger::Accensione> {
    sessione
        .accensioni
        .iter()
        .map(|a| {
            let gruppo: Vec<&FileLogger> = a
                .file
                .iter()
                .filter_map(|nome| file.iter().find(|f| f.nome == *nome))
                .collect();
            logger::unisci(&gruppo)
        })
        .collect()
}

/// Fine dell'ultimo campione tra le accensioni che hanno un'ora.
pub fn fine_ms(sessione: &Sessione, unite: &[logger::Accensione]) -> Option<i64> {
    sessione
        .accensioni
        .iter()
        .zip(unite)
        .filter_map(|(a, u)| Some(a.inizio_ms? + logger::durata_ms(&u.campioni)))
        .max()
}

const ESTREMI: u64 = 64 * 1024;

/// Il primo e l'ultimo pezzo di un originale, a righe intere: bastano per la durata.
/// shortcut: più di 64 KB di righe illeggibili in testa o in coda falsano la durata in elenco.
fn estremi(percorso: &Path) -> io::Result<Vec<u8>> {
    let mut file = File::open(percorso)?;
    let mut byte = Vec::new();
    if file.metadata()?.len() <= 2 * ESTREMI {
        file.read_to_end(&mut byte)?;
        return Ok(byte);
    }
    (&mut file).take(ESTREMI).read_to_end(&mut byte)?;
    byte.truncate(byte.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1));
    file.seek(SeekFrom::End(-(ESTREMI as i64)))?;
    let mut coda = Vec::new();
    file.read_to_end(&mut coda)?;
    let intera = coda
        .iter()
        .position(|&b| b == b'\n')
        .map_or(coda.len(), |i| i + 1);
    byte.extend_from_slice(&coda[intera..]);
    Ok(byte)
}

/// La fine di una sessione senza leggere tutte le notti.
fn fine_dagli_estremi(dir: &Path, sessione: &Sessione) -> Option<i64> {
    let file: Vec<FileLogger> = sessione
        .originali
        .iter()
        .map(|o| {
            let byte = estremi(&dir.join("originali").join(&o.nome)).ok()?;
            leggi(&o.nome, &mut byte.as_slice()).ok()
        })
        .collect::<Option<_>>()?;
    fine_ms(sessione, &unisci(sessione, &file))
}

/// Una cartella dell'elenco.
#[derive(Debug)]
pub struct Voce {
    pub nome: String,
    /// La sessione, o perché non si può leggere.
    pub sessione: Result<Sessione, String>,
    /// Fine dell'ultimo campione; assente se gli originali non si leggono.
    pub fine_ms: Option<i64>,
    pub prova: Prova,
}

/// Nascoste (anche le temporanee) ed estranee non sono sessioni.
fn e_sessione(dir: &Path, nome: &str) -> bool {
    !nome.starts_with('.')
        && dir.is_dir()
        && (nome.starts_with("EMGPAP-") || dir.join("sessione.json").is_file())
}

/// Le sessioni di una cartella di lavoro. Si legge soltanto.
pub fn elenco(cartella: &Path) -> Result<Vec<Voce>, String> {
    let errore = |e: io::Error| format!("La cartella di lavoro non si legge ({e}).");
    let voci = match fs::read_dir(cartella) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        voci => voci.map_err(errore)?,
    };
    let mut elenco = Vec::new();
    for voce in voci {
        let voce = voce.map_err(errore)?;
        let (dir, Ok(nome)) = (voce.path(), voce.file_name().into_string()) else {
            continue;
        };
        if !e_sessione(&dir, &nome) {
            continue;
        }
        let (sessione, prova) = match leggi_json(&dir) {
            Ok(letta) => (Ok(letta.sessione), letta.prova),
            Err(e) => (Err(e), Ok(Vec::new())),
        };
        let fine_ms = sessione
            .as_ref()
            .ok()
            .and_then(|s| fine_dagli_estremi(&dir, s));
        elenco.push(Voce {
            nome,
            sessione,
            fine_ms,
            prova,
        });
    }
    Ok(elenco)
}

/// Una sessione aperta: le accensioni unite stanno nell'ordine di `sessione.accensioni`.
#[derive(Debug)]
pub struct Letta {
    pub sessione: Sessione,
    pub unite: Vec<logger::Accensione>,
    pub prova: Prova,
    pub regola: RegolaLetta,
    pub scarto: Scarto,
    pub attivita: AttivitaLetta,
    /// `sessione.json` com'è stato letto.
    pub testo: String,
}

/// Apre in sola lettura, solo se ogni originale ha ancora la sua impronta.
pub fn apri(cartella: &Path, nome: &str) -> Result<Letta, String> {
    let dir = cartella.join(nome);
    if !semplice(nome) || !e_sessione(&dir, nome) {
        return Err("Questa sessione non è nella cartella di lavoro.".into());
    }
    let mut letta = leggi_json(&dir)?;
    let mut file = Vec::new();
    for o in &letta.sessione.originali {
        let byte = fs::read(dir.join("originali").join(&o.nome)).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                format!(
                    "{} manca dalla cartella della sessione: non si apre.",
                    o.nome
                )
            } else {
                format!("{}: lettura non riuscita ({e}).", o.nome)
            }
        })?;
        if impronta(&byte) != o.sha256 {
            return Err(format!(
                "{} è diverso da quello copiato quando è nata la sessione: non si apre.",
                o.nome
            ));
        }
        file.push(leggi(&o.nome, &mut byte.as_slice())?);
    }
    letta.unite = unisci(&letta.sessione, &file);
    Ok(letta)
}
