//! Il pacchetto per Sleep Guardian: uno ZIP nel formato di scambio dei sensori (ADR 0004).

use crate::difetti::Punto;
use crate::sessione::impronta;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const PERIODO_MS: i64 = 10;
/// Un campione in ritardo di oltre tanto su `inizio + i * 10 ms` apre un tratto.
const RITARDO_MS: i64 = 15;
/// Di quanto, al massimo, l'ora esportata di un campione può andare avanti sulla vera.
const SPOSTAMENTO_MS: i64 = 1000;
/// Tra un passo dell'avanzamento e il successivo si può annullare.
const BLOCCO: usize = 64 * 1024;
const SPAZIO: &str =
    "Lo spazio sul disco non basta. Libera spazio o scegli un'altra cartella, poi riprova.";
const NON_SCRITTO: &str =
    "Non riesco a scrivere il pacchetto: controlla il disco e la cartella, poi riprova.";
pub(crate) const SOVRAPPOSTI: &str = "Due accensioni si sovrappongono nel tempo: controlla le ore delle accensioni. Non posso esportare.";
const FITTI: &str = "I campioni sono più fitti di 100 al secondo: nel file l'orario si sposterebbe di oltre 1 secondo. Non ho esportato nulla.";

/// Che cosa aggiungere al segnale originale.
#[derive(Debug, Clone, Copy)]
pub struct Scelte {
    pub eventi: bool,
    /// La media mobile come secondo canale, con la sua ampiezza in secondi.
    pub media: Option<u32>,
}

/// Ciò che della notte aperta finisce nel pacchetto.
pub(crate) struct Contenuto<'a> {
    pub id: &'a str,
    pub fuso: &'a str,
    /// Vuoto se il sensore non ha un nome.
    pub sensore: &'a str,
    pub punti: &'a [Punto],
    /// Sommato a tutti i tempi.
    pub scarto_ns: i64,
    pub eventi: Option<Vec<Evento>>,
    /// Secondi e, per ogni punto, la media: assente nei difetti.
    pub media: Option<(u32, Vec<Option<f64>>)>,
}

/// Una riga di `events.csv`, con i tempi della registrazione; senza `fine_ns` è un istante.
pub(crate) struct Evento {
    pub inizio_ns: i64,
    pub tipo: &'static str,
    pub fine_ns: Option<i64>,
    pub valore: String,
}

/// Le esportazioni da annullare, per numero: l'annullamento vale anche se arriva prima che
/// la sua cominci, e non tocca le altre.
#[derive(Debug, Default)]
pub struct Annullamenti(Mutex<HashSet<u64>>);

impl Annullamenti {
    pub fn annulla(&self, numero: u64) {
        let mut numeri = self.0.lock().unwrap_or_else(|e| e.into_inner());
        numeri.insert(numero);
    }

    pub fn annullata(&self, numero: u64) -> bool {
        let numeri = self.0.lock().unwrap_or_else(|e| e.into_inner());
        numeri.contains(&numero)
    }
}

/// Il pacchetto pronto in memoria: si scrive senza tenere ferma la notte.
#[derive(Debug)]
pub struct Pacchetto {
    /// Il nome senza `.zip`.
    nome: String,
    file: Vec<(String, Vec<u8>)>,
}

/// Un file di un canale: i punti `[primo, dopo)`, a 100 Hz dall'ora `inizio_ms`.
struct Tratto {
    primo: usize,
    dopo: usize,
    inizio_ms: i64,
}

/// Un tratto nuovo a ogni buco e a ogni ritardo, mai per un anticipo: il formato non ammette
/// che cominci prima dell'ultimo campione nominale del precedente.
fn tratti(punti: &[Punto]) -> Result<Vec<Tratto>, &'static str> {
    let mut tratti: Vec<Tratto> = Vec::new();
    for (i, p) in punti.iter().enumerate() {
        let atteso = |t: &Tratto| t.inizio_ms + (i - t.primo) as i64 * PERIODO_MS;
        let continua = tratti
            .last()
            .is_some_and(|t| p.tratto == punti[t.primo].tratto && p.ms - atteso(t) <= RITARDO_MS);
        if !continua {
            // `atteso` meno un periodo è l'ultimo campione nominale del precedente.
            let fine = tratti.last().map(|t| atteso(t) - PERIODO_MS);
            tratti.push(Tratto {
                primo: i,
                dopo: i,
                inizio_ms: fine.map_or(p.ms, |fine| p.ms.max(fine)),
            });
        }
        if let Some(t) = tratti.last_mut() {
            if atteso(t) - p.ms > SPOSTAMENTO_MS {
                return Err(FITTI);
            }
            t.dopo = i + 1;
        }
    }
    Ok(tratti)
}

/// I tratti dell'originale spezzati dove la media non c'è, con gli stessi orari.
fn con_media(tratti: &[Tratto], medie: &[Option<f64>]) -> Vec<Tratto> {
    let mut spezzati = Vec::new();
    for t in tratti {
        let mut primo = t.primo;
        for corsa in medie[t.primo..t.dopo].split(Option::is_none) {
            if !corsa.is_empty() {
                spezzati.push(Tratto {
                    primo,
                    dopo: primo + corsa.len(),
                    inizio_ms: t.inizio_ms + (primo - t.primo) as i64 * PERIODO_MS,
                });
            }
            // Dopo ogni corsa c'è il campione senza media che l'ha chiusa.
            primo += corsa.len() + 1;
        }
    }
    spezzati
}

fn ns(ms: i64, scarto_ns: i64) -> String {
    (i128::from(ms) * 1_000_000 + i128::from(scarto_ns)).to_string()
}

/// Un canale regolare a 100 Hz: aggiunge i suoi file e restituisce la voce del manifest.
fn canale(
    file: &mut Vec<(String, Vec<u8>)>,
    [id, nome, unita, dtype]: [&str; 4],
    scarto_ns: i64,
    tratti: &[Tratto],
    byte: impl Fn(usize) -> Vec<u8>,
) -> Value {
    let voci: Vec<Value> = tratti
        .iter()
        .enumerate()
        .map(|(n, t)| {
            let percorso = format!("{id}_{:03}.bin", n + 1);
            let dati: Vec<u8> = (t.primo..t.dopo).flat_map(&byte).collect();
            let voce = json!({
                "path": percorso,
                "sha256": impronta(&dati),
                "start_unix_ns": ns(t.inizio_ms, scarto_ns),
                "count": t.dopo - t.primo,
            });
            file.push((percorso, dati));
            voce
        })
        .collect();
    json!({
        "id": id, "name": nome, "unit": unita, "kind": "regular", "dtype": dtype,
        "rate": {"num": 100, "den": 1}, "files": voci,
    })
}

/// Il lettore di Sleep Guardian divide a ogni virgola e toglie le virgolette: la virgola
/// diventa `;`, le virgolette apici, gli a capo spazi e il carattere di sostituzione `?`.
fn campo(valore: &str) -> String {
    valore
        .chars()
        .map(|c| match c {
            ',' => ';',
            '"' => '\'',
            '\u{fffd}' => '?',
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') => ' ',
            c => c,
        })
        .collect()
}

fn csv(eventi: &[Evento], scarto_ns: i64) -> String {
    let mut righe: Vec<&Evento> = eventi.iter().collect();
    righe.sort_by_key(|e| e.inizio_ns);
    let mut testo = String::from("start_unix_ns,type,end_unix_ns,value\n");
    for e in righe {
        let spostato = |ns: i64| i128::from(ns) + i128::from(scarto_ns);
        let inizio = spostato(e.inizio_ns);
        let fine = e
            .fine_ns
            .map_or(String::new(), |ns| spostato(ns).to_string());
        let valore = campo(&e.valore);
        testo += &format!("{inizio},{},{fine},{valore}\n", e.tipo);
    }
    testo
}

pub(crate) fn pacchetto(c: Contenuto, nome: String) -> Result<Pacchetto, String> {
    let tratti = tratti(c.punti)?;
    let mut file = Vec::new();
    let nome_canale = match c.sensore {
        "" => "EMG massetere",
        sensore => sensore,
    };
    let originale = canale(
        &mut file,
        ["originale", nome_canale, "mV", "int16"],
        c.scarto_ns,
        &tratti,
        |i| c.punti[i].mv.to_le_bytes().into(),
    );
    let mut canali = vec![originale];
    if let Some((secondi, medie)) = &c.media {
        let spezzati = con_media(&tratti, medie);
        // Un canale senza file non è ammesso: con tutta la notte difettosa non c'è.
        if !spezzati.is_empty() {
            canali.push(canale(
                &mut file,
                [
                    "media",
                    &format!("{nome_canale} - media {secondi} s"),
                    "mV",
                    "float32",
                ],
                c.scarto_ns,
                &spezzati,
                |i| (medie[i].unwrap_or(f64::NAN) as f32).to_le_bytes().into(),
            ));
        }
    }
    let mut manifest = json!({
        "format": "sleep-guardian-sensor",
        "version": 1,
        "id": c.id,
        "source": {"name": "EMGPAP", "version": env!("CARGO_PKG_VERSION")},
        "time_zone": c.fuso,
        "applied_shift_ns": c.scarto_ns.to_string(),
        "channels": canali,
    });
    if let Some(eventi) = &c.eventi {
        let dati = csv(eventi, c.scarto_ns).into_bytes();
        manifest["events"] =
            json!({"path": "events.csv", "sha256": impronta(&dati), "rows": eventi.len()});
        file.push(("events.csv".into(), dati));
    }
    file.insert(
        0,
        ("manifest.json".into(), format!("{manifest:#}\n").into()),
    );
    Ok(Pacchetto { nome, file })
}

/// Scrive lo ZIP in un file nuovo; `false` se `avanza` ha annullato.
fn archivio(
    temporaneo: &Path,
    file: &[(String, Vec<u8>)],
    avanza: &mut dyn FnMut(u8) -> bool,
) -> io::Result<bool> {
    let totale: usize = file.iter().map(|f| f.1.len()).sum();
    let mut fatti = 0;
    let mut zip = ZipWriter::new(BufWriter::new(File::create_new(temporaneo)?));
    for (nome, dati) in file {
        zip.start_file(nome.as_str(), SimpleFileOptions::default())?;
        for blocco in dati.chunks(BLOCCO) {
            zip.write_all(blocco)?;
            fatti += blocco.len();
            // Il 100 arriva solo con il pacchetto al suo posto.
            if !avanza((fatti * 100 / totale.max(1)).min(99) as u8) {
                return Ok(false);
            }
        }
    }
    zip.finish()?.into_inner()?.sync_all()?;
    Ok(avanza(99))
}

/// Il nome che prende il pacchetto numero `n` con quel nome di base.
fn percorso(cartella: &Path, nome: &str, n: u32) -> PathBuf {
    match n {
        1 => cartella.join(format!("{nome}.zip")),
        n => cartella.join(format!("{nome}_{n}.zip")),
    }
}

/// Il nome che il file avrebbe adesso in `cartella`.
pub(crate) fn nome_libero(cartella: &Path, nome: &str) -> String {
    let mut n = 1;
    while percorso(cartella, nome, n).symlink_metadata().is_ok() {
        n += 1;
    }
    let file = percorso(cartella, nome, n);
    file.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into()
}

/// Dà a `temporaneo` il primo nome libero, senza mai sovrascrivere.
fn pubblica(temporaneo: &Path, cartella: &Path, nome: &str) -> io::Result<PathBuf> {
    let mut n = 1;
    loop {
        let finale = percorso(cartella, nome, n);
        let esito = match fs::hard_link(temporaneo, &finale) {
            // Dischi senza collegamenti fisici (exFAT, rete).
            // shortcut: tra il controllo e la rinomina un altro programma potrebbe creare
            // lo stesso nome; servirebbe una chiamata diversa per ogni sistema.
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => match finale.symlink_metadata() {
                Ok(_) => Err(io::ErrorKind::AlreadyExists.into()),
                Err(_) => fs::rename(temporaneo, &finale),
            },
            esito => esito,
        };
        match esito {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => n += 1,
            esito => return esito.map(|()| finale),
        }
    }
}

fn motivo(e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::StorageFull => SPAZIO.into(),
        _ => NON_SCRITTO.into(),
    }
}

impl Pacchetto {
    /// Scrive lo ZIP in `cartella`, in un file temporaneo che prende il nome solo alla fine.
    /// `avanza` riceve la percentuale; `false` annulla, e il risultato è `None`.
    pub fn scrivi(
        &self,
        cartella: &Path,
        avanza: &mut dyn FnMut(u8) -> bool,
    ) -> Result<Option<PathBuf>, String> {
        static ULTIMO: AtomicU64 = AtomicU64::new(0);
        fs::create_dir_all(cartella).map_err(motivo)?;
        let n = ULTIMO.fetch_add(1, Ordering::Relaxed);
        let temporaneo = cartella.join(format!(".{}.{}-{n}.tmp", self.nome, std::process::id()));
        let esito = archivio(&temporaneo, &self.file, avanza).and_then(|continua| {
            continua
                .then(|| pubblica(&temporaneo, cartella, &self.nome))
                .transpose()
        });
        let _ = fs::remove_file(&temporaneo);
        let finale = esito.map_err(motivo)?;
        if finale.is_some() {
            avanza(100);
        }
        Ok(finale)
    }
}
