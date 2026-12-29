//! Le annotazioni di una sessione, in `annotations.csv`. Le righe non toccate si riscrivono
//! com'erano; il file si riscrive solo se sul disco è ancora quello letto.
//! Scrittura atomica e gestione delle note adattate da PolarPAP (commit `486d3e4`).

use crate::csv;
use crate::sessione::ANNOTAZIONI;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const GUASTO: &str =
    "annotations.csv non si può leggere: le note non si modificano e il file resta com'è.";
const CAMBIATO: &str = "annotations.csv è cambiato sul disco dopo l'apertura: non lo sovrascrivo. Chiudi la sessione e riaprila.";
const NON_SCRITTA: &str = "Non riesco a scrivere annotations.csv. La nota resta nel modulo: controlla spazio e permessi, poi riprova.";
const NON_RIMOSSA: &str = "Non riesco a scrivere annotations.csv: la nota non è stata rimossa. Controlla spazio e permessi, poi riprova.";
const SPARITA: &str = "Questa nota non c'è più.";

/// Un identificativo per ogni riga, mai riusato finché l'app è aperta.
fn nuovo_id() -> u64 {
    static ULTIMO: AtomicU64 = AtomicU64::new(0);
    ULTIMO.fetch_add(1, Ordering::Relaxed) + 1
}

#[derive(Debug, Clone)]
pub struct Riga {
    pub id: u64,
    pub inizio_ns: i64,
    pub fine_ns: Option<i64>,
    pub testo: String,
    /// `type` e `quality` sono `manual`: solo queste si vedono e si modificano.
    pub manuale: bool,
    /// Com'era nel file, senza a capo.
    scritta: String,
}

#[derive(Debug)]
pub struct Annotazioni {
    file: PathBuf,
    /// Il file com'era all'apertura o dopo l'ultima scrittura; `None` se non c'è.
    letto: Option<Vec<u8>>,
    /// In ordine di inizio.
    righe: Vec<Riga>,
    guasto: bool,
}

pub(crate) fn su_disco(file: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(file) {
        Ok(contenuto) => Ok(Some(contenuto)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Le righe com'erano scritte, senza a capo: un a capo tra virgolette non le divide.
fn scritte(contenuto: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut tra_virgolette = false;
    let finisce = move |&byte: &u8| {
        tra_virgolette ^= byte == b'"';
        !tra_virgolette && matches!(byte, b'\n' | b'\r')
    };
    contenuto.split(finisce).filter(|riga| !riga.is_empty())
}

/// `None` se qualcosa non si capisce: riscrivendo si perderebbe.
fn righe(contenuto: &[u8]) -> Option<Vec<Riga>> {
    let mut campi = Vec::new();
    csv::read(&mut &*contenuto, "annotations.csv", &mut |riga| {
        campi.push(riga);
        Ok(())
    })
    .ok()?;
    let mut scritte = scritte(contenuto);
    if scritte.next()? != ANNOTAZIONI.trim_end().as_bytes() {
        return None;
    }
    let mut righe = campi
        .into_iter()
        .skip(1)
        .map(|c| {
            let [inizio, tipo, fine, testo, qualita, _] = <[String; 6]>::try_from(c).ok()?;
            Some(Riga {
                id: nuovo_id(),
                inizio_ns: inizio.parse().ok()?,
                fine_ns: match fine.as_str() {
                    "" => None,
                    ns => Some(ns.parse().ok()?),
                },
                testo,
                manuale: tipo == "manual" && qualita == "manual",
                scritta: String::from_utf8(scritte.next()?.into()).ok()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    righe.sort_by_key(|r| r.inizio_ns);
    Some(righe)
}

/// Un file temporaneo nella stessa cartella, poi il cambio di nome.
pub(crate) fn sostituisci(file: &Path, contenuto: &[u8]) -> io::Result<()> {
    let nome = file.file_name().unwrap_or_default().to_string_lossy();
    let provvisorio = file.with_file_name(format!(".{nome}.tmp"));
    let esito = File::create(&provvisorio)
        .and_then(|mut f| {
            f.write_all(contenuto)?;
            f.sync_all()
        })
        .and_then(|()| fs::rename(&provvisorio, file));
    if esito.is_err() {
        let _ = fs::remove_file(&provvisorio);
    }
    esito
}

impl Annotazioni {
    pub fn leggi(sessione: &Path) -> Self {
        let file = sessione.join("annotations.csv");
        let letto = su_disco(&file);
        let lette = match &letto {
            Ok(Some(contenuto)) => righe(contenuto),
            Ok(None) => Some(Vec::new()),
            Err(_) => None,
        };
        Self {
            file,
            letto: letto.unwrap_or_default(),
            guasto: lette.is_none(),
            righe: lette.unwrap_or_default(),
        }
    }

    /// Perché le note non si possono modificare.
    pub fn guasto(&self) -> Option<&'static str> {
        self.guasto.then_some(GUASTO)
    }

    pub fn manuali(&self) -> impl Iterator<Item = &Riga> {
        self.righe.iter().filter(|r| r.manuale)
    }

    fn posizione(&self, id: u64) -> Result<usize, String> {
        let trovata = self.righe.iter().position(|r| r.id == id && r.manuale);
        trovata.ok_or_else(|| SPARITA.into())
    }

    /// Prima il disco, poi la memoria: se non riesce non cambia nulla.
    fn scrivi(&mut self, righe: Vec<Riga>, non_riuscita: &str) -> Result<(), String> {
        if let Some(motivo) = self.guasto() {
            return Err(motivo.into());
        }
        if su_disco(&self.file).map_err(|_| non_riuscita)? != self.letto {
            return Err(CAMBIATO.into());
        }
        let mut contenuto = ANNOTAZIONI.to_string();
        for riga in &righe {
            contenuto += &riga.scritta;
            contenuto.push('\n');
        }
        sostituisci(&self.file, contenuto.as_bytes()).map_err(|_| non_riuscita)?;
        self.letto = Some(contenuto.into_bytes());
        self.righe = righe;
        Ok(())
    }

    /// Crea (`id` è `None`) o modifica una nota. Il testo è già controllato.
    pub fn salva(
        &mut self,
        id: Option<u64>,
        inizio_ns: i64,
        fine_ns: Option<i64>,
        testo: &str,
    ) -> Result<(), String> {
        let mut righe = self.righe.clone();
        let fine = fine_ns.map_or(String::new(), |ns| ns.to_string());
        let nuova = Riga {
            id: id.unwrap_or_else(nuovo_id),
            inizio_ns,
            fine_ns,
            testo: testo.into(),
            manuale: true,
            // Il testo è sempre tra virgolette; `segment` è vuoto.
            scritta: format!(
                "{inizio_ns},manual,{fine},\"{}\",manual,",
                testo.replace('"', "\"\"")
            ),
        };
        match id {
            Some(id) => {
                let posizione = self.posizione(id)?;
                righe[posizione] = nuova;
            }
            None => righe.push(nuova),
        }
        righe.sort_by_key(|r| r.inizio_ns);
        self.scrivi(righe, NON_SCRITTA)
    }

    /// La nota `id` com'è ora, se c'è.
    pub fn nota(&self, id: u64) -> Result<&Riga, String> {
        Ok(&self.righe[self.posizione(id)?])
    }

    pub fn rimuovi(&mut self, id: u64) -> Result<(), String> {
        let mut righe = self.righe.clone();
        righe.remove(self.posizione(id)?);
        self.scrivi(righe, NON_RIMOSSA)
    }
}
