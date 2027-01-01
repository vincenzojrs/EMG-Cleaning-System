//! I file scelti prima di diventare sessioni. Ogni metodo restituisce lo stato completo, già in
//! italiano: la pagina disegna e basta. I file si aprono soltanto in lettura.

use crate::consultazione::Aperta;
use crate::logger::{durata_ms, leggi, proponi, ricomponi, FileLogger};
use crate::sessione::{self, impronta, Esito, Origine};
use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{Timestamp, ZonedDateTime};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

const MESI: [&str; 12] = [
    "gennaio",
    "febbraio",
    "marzo",
    "aprile",
    "maggio",
    "giugno",
    "luglio",
    "agosto",
    "settembre",
    "ottobre",
    "novembre",
    "dicembre",
];

/// Voce scelta nel menu "Sta in".
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Destinazione {
    /// Indice della registrazione, da zero.
    In(usize),
    Nuova,
    Fuori,
}

/// Quale delle due ore quando l'orologio torna indietro.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quale {
    Prima,
    Seconda,
}

#[derive(Debug, Serialize)]
pub struct Stato {
    /// `vuoto`, `proposta` o `fatto`.
    pub fase: &'static str,
    pub errore: Option<String>,
    /// L'ora scritta esiste due volte: serve sapere quale.
    pub chiedi_quale: bool,
    /// Ore scritte a mano che non valgono più: resta finché non si ricontrollano.
    pub ore_perse: Option<String>,
    pub riassunto: String,
    pub rifiutati: Vec<String>,
    pub registrazioni: Vec<Registrazione>,
    pub esclusi: Vec<Riga>,
    /// Perché "Crea sessioni" è fermo.
    pub blocco: Option<String>,
    pub conclusione: String,
    pub fatte: Vec<Fatta>,
    /// Dopo "Crea sessioni": la cartella da aprire. La apre chi ha la consultazione.
    #[serde(skip)]
    pub da_aprire: Option<String>,
    /// La sessione aperta: la riempie la consultazione.
    pub aperta: Option<Aperta>,
    /// La cartella di lavoro ricordata: la riempie chi la conosce.
    pub cartella: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Registrazione {
    pub titolo: String,
    pub accensioni: Vec<Accensione>,
}

#[derive(Debug, Serialize)]
pub struct Accensione {
    /// Il primo file: identifica l'accensione quando si scrive l'ora.
    pub id: String,
    pub inizio: String,
    pub ora_modificabile: bool,
    pub ha_ora: bool,
    /// Per compilare i campi quando si corregge: `AAAA-MM-GG` e `hh:mm:ss`, vuoti senza ora.
    pub data: String,
    pub ora: String,
    pub note: Vec<String>,
    pub avvisi: Vec<String>,
    pub file: Vec<Riga>,
}

#[derive(Debug, Serialize)]
pub struct Riga {
    pub nome: String,
    pub durata: String,
    pub inizio: String,
    pub fine: String,
    pub campioni: String,
    pub marcatori: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fatta {
    pub sessione: String,
    pub cartella: String,
    pub file: String,
    pub stato: String,
    pub ora_a_mano: bool,
}

struct Scelto {
    log: FileLogger,
    percorso: PathBuf,
    byte: u64,
    sha256: String,
}

pub struct Importazione {
    fuso: TimeZone,
    adesso: fn() -> Timestamp,
    file: Vec<Scelto>,
    registrazioni: Vec<Vec<usize>>,
    esclusi: Vec<usize>,
    rifiutati: Vec<String>,
    /// Ore scritte a mano, per i file dell'accensione: cambiati quelli, non valgono più.
    ore: HashMap<Vec<String>, i64>,
    /// File la cui ora a mano è caduta e non è ancora stata ricontrollata.
    perse: BTreeSet<String>,
    fatte: Vec<Fatta>,
}

/// Un'accensione ricomposta con la sua ora.
struct Ricomposta {
    logger: crate::logger::Accensione,
    /// Perché l'ora ricevuta dal logger non si propone.
    scartata: Option<&'static str>,
    inizio_ms: Option<i64>,
    origine: Option<Origine>,
}

impl Ricomposta {
    /// Come si chiama l'ora ricevuta dal logger.
    fn fonte(&self) -> &'static str {
        if self.logger.da_internet {
            "L'ora da internet"
        } else {
            "L'ora del Mac"
        }
    }

    /// Dal primo campione alla fine dell'ultimo.
    fn durata_ms(&self) -> i64 {
        durata_ms(&self.logger.campioni)
    }
}

pub(crate) fn durata(ms: i64) -> String {
    let s = ms / 1000;
    match (s / 3600, s / 60 % 60) {
        (0, 0) => format!("{s} s"),
        (0, m) => format!("{m} min"),
        (h, m) => format!("{h} h {m:02} min"),
    }
}

/// Con il punto ogni tre cifre.
fn migliaia(n: usize) -> String {
    let cifre = n.to_string();
    let mut testo = String::new();
    for (i, c) in cifre.chars().enumerate() {
        if i > 0 && (cifre.len() - i) % 3 == 0 {
            testo.push('.');
        }
        testo.push(c);
    }
    testo
}

fn quanti(n: usize, uno: &str, tanti: &str) -> String {
    format!("{n} {}", if n == 1 { uno } else { tanti })
}

fn mese(giorno: &ZonedDateTime) -> &'static str {
    MESI[giorno.month() as usize - 1]
}

/// Dalle 18:00 alle 04:59 è una notte, con la data della sera; altrimenti il giorno.
pub(crate) fn titolo(inizio: &ZonedDateTime) -> String {
    let giorno = |g: &ZonedDateTime| format!("{} {} {}", g.day(), mese(g), g.year());
    let sera = match inizio.hour() {
        18.. => Some(inizio.clone()),
        0..5 => inizio.yesterday().ok(),
        _ => None,
    };
    let Some((sera, mattina)) = sera.and_then(|s| {
        let mattina = s.tomorrow().ok()?;
        Some((s, mattina))
    }) else {
        return giorno(inizio);
    };
    let articolo = |g: &ZonedDateTime| {
        if matches!(g.day(), 8 | 11) {
            "l'"
        } else {
            "il "
        }
    };
    let mut primo = sera.day().to_string();
    if sera.month() != mattina.month() {
        primo = format!("{primo} {}", mese(&sera));
    }
    if sera.year() != mattina.year() {
        primo = format!("{primo} {}", sera.year());
    }
    format!(
        "Notte tra {}{primo} e {}{}",
        articolo(&sera),
        articolo(&mattina),
        giorno(&mattina)
    )
}

impl Importazione {
    /// Fuso e orologio arrivano da fuori: i test non dipendono dal computer.
    pub fn new(fuso: TimeZone, adesso: fn() -> Timestamp) -> Self {
        Self {
            fuso,
            adesso,
            file: Vec::new(),
            registrazioni: Vec::new(),
            esclusi: Vec::new(),
            rifiutati: Vec::new(),
            ore: HashMap::new(),
            perse: BTreeSet::new(),
            fatte: Vec::new(),
        }
    }

    pub fn scegli(&mut self, percorsi: &[PathBuf]) -> Stato {
        let nomi: Vec<String> = percorsi
            .iter()
            .map(|p| p.file_name().unwrap_or_default().to_string_lossy().into())
            .collect();
        // Il disco del Mac non distingue maiuscole e minuscole: le copie si scontrerebbero.
        let mut visti = std::collections::HashSet::new();
        if let Some(doppio) = nomi.iter().find(|n| !visti.insert(n.to_lowercase())) {
            return self.con_errore(format!(
                "Due file scelti si chiamano {doppio}: scegli di nuovo i file."
            ));
        }
        let (mut file, mut rifiutati) = (Vec::new(), Vec::new());
        for (percorso, nome) in percorsi.iter().zip(nomi) {
            match scelto(percorso, &nome) {
                Ok(f) => file.push(f),
                Err(motivo) => rifiutati.push(motivo),
            }
        }
        file.sort_by_key(|f| (f.log.nome.len(), f.log.nome.clone()));
        // `proponi` vuole i file in una fetta: si prestano e si riprendono.
        let (log, resto): (Vec<_>, Vec<_>) = file
            .into_iter()
            .map(|f| (f.log, (f.percorso, f.byte, f.sha256)))
            .unzip();
        self.registrazioni = proponi(&log);
        self.file = log
            .into_iter()
            .zip(resto)
            .map(|(log, (percorso, byte, sha256))| Scelto {
                log,
                percorso,
                byte,
                sha256,
            })
            .collect();
        self.esclusi.clear();
        self.rifiutati = rifiutati;
        self.ore.clear();
        self.perse.clear();
        self.fatte.clear();
        self.ordina();
        self.stato()
    }

    pub fn sposta(&mut self, file: &str, destinazione: Destinazione) -> Stato {
        let trovato = self.file.iter().position(|f| f.log.nome == file);
        let valida = !matches!(destinazione, Destinazione::In(r) if r >= self.registrazioni.len());
        let Some(i) = trovato.filter(|_| valida) else {
            return self.con_errore("Spostamento non possibile: la proposta è cambiata.".into());
        };
        for gruppo in &mut self.registrazioni {
            gruppo.retain(|&j| j != i);
        }
        self.esclusi.retain(|&j| j != i);
        match destinazione {
            Destinazione::In(r) => self.registrazioni[r].push(i),
            Destinazione::Nuova => self.registrazioni.push(vec![i]),
            Destinazione::Fuori => self.esclusi.push(i),
        }
        self.ordina();
        if !self.ore.is_empty() {
            let attuali: Vec<Vec<String>> = self
                .ricomposte()
                .into_iter()
                .flatten()
                .map(|a| a.logger.file)
                .collect();
            self.ore.retain(|file, _| {
                let resta = attuali.contains(file);
                if !resta {
                    self.perse.extend(file.iter().cloned());
                }
                resta
            });
        }
        self.stato()
    }

    pub fn imposta_ora(
        &mut self,
        accensione: &str,
        data: &str,
        ora: &str,
        quale: Option<Quale>,
    ) -> Stato {
        let trovata = self
            .ricomposte()
            .into_iter()
            .flatten()
            .find(|a| a.logger.file[0] == accensione && !a.logger.campioni.is_empty());
        let Some(trovata) = trovata else {
            return self.con_errore("L'ora non si può scrivere: la proposta è cambiata.".into());
        };
        if data.is_empty() || ora.is_empty() {
            return self.con_errore("Scrivi data e ora di inizio.".into());
        }
        let Ok(scritta) = format!("{data}T{ora}").parse::<DateTime>() else {
            return self.con_errore("Data o ora non valide.".into());
        };
        if scritta.year() < 2000 {
            return self
                .con_errore("La data è troppo lontana nel passato: controlla l'anno.".into());
        }
        let possibili = self.fuso.to_ambiguous_timestamp(scritta);
        let istante = match (possibili.offset(), quale) {
            (AmbiguousOffset::Gap { .. }, _) => {
                return self.con_errore(
                    "Quest'ora non esiste: quella notte l'orologio è andato avanti per l'ora \
                     legale."
                        .into(),
                )
            }
            (AmbiguousOffset::Fold { .. }, None) => {
                return Stato {
                    chiedi_quale: true,
                    ..self.con_errore(
                        "Quella notte quest'ora c'è stata due volte, per il cambio dell'ora \
                         legale. Scegli quale."
                            .into(),
                    )
                }
            }
            (AmbiguousOffset::Fold { .. }, Some(Quale::Seconda)) => possibili.later(),
            _ => possibili.earlier(),
        };
        let Ok(istante) = istante else {
            return self.con_errore("Data o ora non valide.".into());
        };
        // Confermare l'ora ricevuta così com'è non la fa diventare "a mano". Si confrontano gli
        // istanti al secondo: nell'ora doppia lo stesso testo ne indica due.
        if trovata.origine.is_some_and(|o| o != Origine::Mano)
            && trovata.inizio_ms.map(|ms| ms.div_euclid(1000)) == Some(istante.as_second())
        {
            self.controllata(&trovata.logger.file);
            return self.stato();
        }
        if istante > (self.adesso)() {
            return self
                .con_errore("Quest'ora non è ancora arrivata: controlla data e ora.".into());
        }
        let inizio_ms = istante.as_millisecond();
        if self.non_credibile(inizio_ms, trovata.durata_ms()).is_some() {
            return self.con_errore(
                "Con quest'ora la registrazione finirebbe dopo adesso: controlla data e ora."
                    .into(),
            );
        }
        self.controllata(&trovata.logger.file);
        self.ore.insert(trovata.logger.file, inizio_ms);
        self.stato()
    }

    /// L'ora di un'accensione è stata controllata: l'avviso sull'ora persa non serve più.
    fn controllata(&mut self, file: &[String]) {
        self.perse.retain(|f| !file.contains(f));
    }

    /// Le ore cadute da ricontrollare. Un file in "Non importare" non si nomina.
    fn ore_perse(&self) -> Option<String> {
        let esclusi: Vec<&String> = self
            .esclusi
            .iter()
            .map(|&i| &self.file[i].log.nome)
            .collect();
        let nomi: Vec<&str> = self
            .perse
            .iter()
            .filter(|f| !esclusi.contains(f))
            .map(String::as_str)
            .collect();
        (!nomi.is_empty()).then(|| {
            format!(
                "L'ora scritta a mano per {} non vale più, perché i file di quell'accensione \
                 sono cambiati: controlla l'ora.",
                nomi.join(", ")
            )
        })
    }

    /// Gli stessi limiti per l'ora ricevuta dal logger e per quella scritta a mano.
    fn non_credibile(&self, inizio_ms: i64, durata_ms: i64) -> Option<&'static str> {
        match self.locale(inizio_ms) {
            Some(z) if z.year() < 2000 => Some("è precedente al 2000"),
            Some(_) if inizio_ms + durata_ms <= (self.adesso)().as_millisecond() => None,
            _ => Some("finirebbe nel futuro"),
        }
    }

    /// Una cartella per registrazione. Al primo errore ci si ferma: quelle complete restano.
    pub fn crea(&mut self, cartella: &Path) -> Stato {
        let ricomposte = self.ricomposte();
        if let Some(motivo) = self.blocco(&ricomposte) {
            return self.con_errore(motivo);
        }
        let (mut fatte, mut da_aprire, mut riuscite) = (Vec::new(), None, Vec::new());
        for (n, (gruppo, accensioni)) in self.registrazioni.iter().zip(&ricomposte).enumerate() {
            let sessione = self.sessione(gruppo, accensioni);
            // `blocco` garantisce che almeno un'accensione abbia l'ora.
            let inizio = sessione.inizio_ms().and_then(|ms| self.locale(ms));
            let nome_sessione = inizio.as_ref().map_or_else(String::new, titolo);
            let esito =
                sessione::crea(cartella, &sessione).and_then(|esito| Ok((esito, sessione.nome()?)));
            let (esito, nome) = match esito {
                Ok(riuscita) => riuscita,
                Err(mut errore) => {
                    if !riuscite.is_empty() {
                        errore += &format!(" Sessioni già create: {}.", riuscite.join(", "));
                    }
                    return self.con_errore(errore);
                }
            };
            let creata = matches!(esito, Esito::Creata | Esito::GiaPresente);
            let apri = n == 0 && creata;
            let stato = match &esito {
                Esito::Creata if apri => "Aperta",
                Esito::Creata => "Salvata",
                Esito::GiaPresente if apri => "Aperta, c'era già",
                Esito::GiaPresente => "C'era già",
                Esito::GiaPresenteDiversa => {
                    "Non creata: c'è già una cartella con lo stesso nome e dati diversi, non \
                     modificata"
                }
                Esito::GiaPresenteAlterata(file) => &format!(
                    "Non creata: c'è già una cartella con questo nome, ma {file} al suo interno \
                     manca o è diverso dall'originale. Non è stata modificata: controllala"
                ),
            };
            if creata {
                riuscite.push(nome_sessione.clone());
            }
            if apri {
                da_aprire = Some(nome.clone());
            }
            fatte.push(Fatta {
                sessione: nome_sessione,
                cartella: nome,
                // Senza cartella non è stato copiato nulla.
                file: sessione
                    .originali
                    .iter()
                    .filter(|_| creata)
                    .map(|o| o.nome.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                stato: stato.into(),
                ora_a_mano: accensioni.iter().any(|a| a.origine == Some(Origine::Mano)),
            });
        }
        self.file.clear();
        self.registrazioni.clear();
        self.esclusi.clear();
        self.rifiutati.clear();
        self.ore.clear();
        self.perse.clear();
        self.fatte = fatte;
        Stato {
            da_aprire,
            ..self.stato()
        }
    }

    fn sessione(&self, gruppo: &[usize], accensioni: &[Ricomposta]) -> sessione::Sessione {
        sessione::Sessione {
            app: env!("CARGO_PKG_VERSION").into(),
            fuso: self.fuso.iana_name().unwrap_or("Etc/Unknown").into(),
            originali: gruppo
                .iter()
                .map(|&i| &self.file[i])
                .map(|f| sessione::Originale {
                    percorso: f.percorso.clone(),
                    nome: f.log.nome.clone(),
                    byte: f.byte,
                    sha256: f.sha256.clone(),
                })
                .collect(),
            accensioni: accensioni
                .iter()
                .map(|a| sessione::Accensione {
                    file: a.logger.file.clone(),
                    causa: a.logger.causa,
                    inizio_ms: a.inizio_ms,
                    origine: a.origine,
                })
                .collect(),
        }
    }

    pub fn chiudi_sessione(&mut self) -> Stato {
        self.fatte.clear();
        self.stato()
    }

    /// Toglie le registrazioni rimaste vuote e tiene i file in ordine di nome.
    fn ordina(&mut self) {
        self.registrazioni.retain(|g| !g.is_empty());
        for gruppo in &mut self.registrazioni {
            gruppo.sort_unstable();
        }
        self.esclusi.sort_unstable();
    }

    fn con_errore(&self, errore: String) -> Stato {
        Stato {
            errore: Some(errore),
            ..self.stato()
        }
    }

    /// Le accensioni di ogni registrazione, in ordine di inizio.
    fn ricomposte(&self) -> Vec<Vec<Ricomposta>> {
        let log = |gruppo: &[usize]| -> Vec<&FileLogger> {
            gruppo.iter().map(|&i| &self.file[i].log).collect()
        };
        // La copia incompleta di un file può stare in un'altra registrazione: gli avvisi si
        // cercano anche su tutti i file insieme.
        let mut tutti: Vec<usize> = self.registrazioni.concat();
        tutti.sort_unstable();
        let insieme: Vec<(Vec<String>, Vec<String>)> = ricomponi(&log(&tutti))
            .into_iter()
            .map(|a| (a.file, a.avvisi))
            .collect();
        self.registrazioni
            .iter()
            .map(|gruppo| {
                let mut accensioni: Vec<Ricomposta> = ricomponi(&log(gruppo))
                    .into_iter()
                    .map(|mut a| {
                        for (file, avvisi) in &insieme {
                            if *file == a.file {
                                for avviso in avvisi {
                                    if !a.avvisi.contains(avviso) {
                                        a.avvisi.push(avviso.clone());
                                    }
                                }
                            }
                        }
                        self.con_ora(a)
                    })
                    .collect();
                // Senza ora in fondo, nell'ordine dei nomi.
                accensioni.sort_by_key(|a| (a.inizio_ms.is_none(), a.inizio_ms));
                accensioni
            })
            .collect()
    }

    fn con_ora(&self, logger: crate::logger::Accensione) -> Ricomposta {
        let mut scartata = None;
        let (inizio_ms, origine) = match self.ore.get(&logger.file) {
            Some(&ms) => (Some(ms), Some(Origine::Mano)),
            None => {
                let mut ricevuta = logger.inizio_ms.filter(|_| !logger.campioni.is_empty());
                if let Some(ms) = ricevuta {
                    scartata = self.non_credibile(ms, durata_ms(&logger.campioni));
                    ricevuta = ricevuta.filter(|_| scartata.is_none());
                }
                let fonte = if logger.da_internet {
                    Origine::Ntp
                } else {
                    Origine::Mac
                };
                (ricevuta, ricevuta.map(|_| fonte))
            }
        };
        Ricomposta {
            inizio_ms,
            origine,
            logger,
            scartata,
        }
    }

    fn locale(&self, ms: i64) -> Option<ZonedDateTime> {
        Some(
            Timestamp::from_millisecond(ms)
                .ok()?
                .to_zoned_datetime(self.fuso.clone()),
        )
    }

    fn orario(&self, ms: Option<i64>) -> String {
        ms.and_then(|ms| self.locale(ms))
            .map_or("-".into(), |z| z.strftime("%H:%M:%S").to_string())
    }

    fn riga(&self, i: usize, accensione: Option<&Ricomposta>) -> Riga {
        let log = &self.file[i].log;
        let lunga = durata_ms(&log.campioni);
        // L'ora di un file si conta dal primo campione della sua accensione.
        let inizio = accensione.and_then(|a| {
            let primo = a.logger.campioni.first()?.tempo_ms;
            let mio = log.campioni.first()?.tempo_ms;
            Some(a.inizio_ms? + i64::from(mio) - i64::from(primo))
        });
        Riga {
            nome: log.nome.clone(),
            durata: durata(lunga),
            inizio: self.orario(inizio),
            fine: self.orario(inizio.map(|ms| ms + lunga)),
            campioni: migliaia(log.campioni.len()),
            marcatori: log.eventi.iter().filter(|e| e.tipo == "marcatore").count(),
        }
    }

    fn accensione(&self, a: &Ricomposta, prima: bool) -> Accensione {
        let logger = &a.logger;
        let inizio = match (a.inizio_ms.and_then(|ms| self.locale(ms)), a.origine) {
            (Some(z), origine) => format!(
                "Inizio: {} - {}.",
                z.strftime("%d/%m/%Y %H:%M:%S"),
                match origine {
                    Some(Origine::Mano) => "ora inserita a mano",
                    Some(Origine::Ntp) => "ora presa da internet",
                    _ => "ora presa dall'ora del Mac",
                }
            ),
            _ if logger.campioni.is_empty() => "Nessun campione: non ha un'ora.".into(),
            _ => "Inizio: ora sconosciuta.".into(),
        };
        let mut note = Vec::new();
        if !prima && logger.causa != Some(1) {
            note.push(
                "L'apparecchio è ripartito durante la notte: la proponiamo nella stessa \
                 registrazione."
                    .into(),
            );
        }
        if let Some(ms) = logger
            .scostamento_ms
            .filter(|_| a.origine.is_some_and(|o| o != Origine::Mano))
        {
            note.push(format!(
                "{} è stata ricevuta più volte. Usiamo la prima; l'ultima differisce di {} \
                 secondi.",
                a.fonte(),
                format!("{:.1}", ms.unsigned_abs() as f64 / 1000.0).replace('.', ",")
            ));
        }
        if logger.doppioni_identici > 0 {
            note.push(format!(
                "I file si sovrappongono: {} campioni doppi e identici vengono tolti \
                 automaticamente. Restano {} campioni.",
                migliaia(logger.doppioni_identici),
                migliaia(logger.campioni.len())
            ));
        }
        Accensione {
            id: logger.file[0].clone(),
            inizio,
            ora_modificabile: !logger.campioni.is_empty(),
            ha_ora: a.inizio_ms.is_some(),
            data: a
                .inizio_ms
                .and_then(|ms| self.locale(ms))
                .map_or_else(String::new, |z| z.strftime("%Y-%m-%d").to_string()),
            ora: a
                .inizio_ms
                .and_then(|ms| self.locale(ms))
                .map_or_else(String::new, |z| z.strftime("%H:%M:%S").to_string()),
            note,
            avvisi: logger
                .avvisi
                .iter()
                .cloned()
                .chain(a.scartata.map(|motivo| {
                    format!("{} non è credibile ({motivo}): scrivila tu.", a.fonte())
                }))
                .collect(),
            file: logger
                .file
                .iter()
                .filter_map(|nome| self.file.iter().position(|f| f.log.nome == *nome))
                .map(|i| self.riga(i, Some(a)))
                .collect(),
        }
    }

    /// Il primo motivo per cui non si possono creare le sessioni.
    fn blocco(&self, registrazioni: &[Vec<Ricomposta>]) -> Option<String> {
        if registrazioni.is_empty() {
            return Some("Non c'è nessun file da importare.".into());
        }
        for (n, accensioni) in (1..).zip(registrazioni) {
            if accensioni.iter().all(|a| a.logger.campioni.is_empty()) {
                return Some(format!(
                    "La registrazione {n} non ha campioni: sposta i suoi file o scegli \
                     \"Non importare\"."
                ));
            }
            if let Some(a) = accensioni
                .iter()
                .find(|a| !a.logger.campioni.is_empty() && a.inizio_ms.is_none())
            {
                return Some(format!("Scrivi l'ora di inizio di {}.", a.logger.file[0]));
            }
            // In ordine di inizio: basta confrontare ognuna con la successiva.
            let con_ora: Vec<_> = accensioni
                .iter()
                .filter_map(|a| Some((a.inizio_ms?, a.durata_ms())))
                .collect();
            if con_ora.windows(2).any(|c| c[0].0 + c[0].1 > c[1].0) {
                return Some(format!(
                    "Nella registrazione {n} due accensioni si sovrappongono: correggi l'ora o \
                     sposta i file."
                ));
            }
        }
        None
    }

    pub fn stato(&self) -> Stato {
        let ricomposte = self.ricomposte();
        let scelti = self.file.len();
        let proposta = scelti > 0 || !self.rifiutati.is_empty();
        let registrazioni: Vec<Registrazione> = (1..)
            .zip(&ricomposte)
            .map(|(n, accensioni)| {
                let quando = accensioni
                    .iter()
                    .find_map(|a| a.inizio_ms)
                    .and_then(|ms| self.locale(ms))
                    .map_or("ora da scrivere".into(), |z| {
                        titolo(&z).replacen("Notte", "notte", 1)
                    });
                Registrazione {
                    titolo: format!("Registrazione {n} - {quando}"),
                    accensioni: accensioni
                        .iter()
                        .enumerate()
                        .map(|(k, a)| self.accensione(a, k == 0))
                        .collect(),
                }
            })
            .collect();
        Stato {
            fase: match (proposta, self.fatte.is_empty()) {
                (true, _) => "proposta",
                (false, false) => "fatto",
                _ => "vuoto",
            },
            errore: None,
            chiedi_quale: false,
            ore_perse: self.ore_perse(),
            fatte: self.fatte.clone(),
            riassunto: format!(
                "Abbiamo riunito i {} scelti in {}. È una proposta: decidi tu. Puoi spostare \
                 solo file interi.",
                quanti(scelti - self.esclusi.len(), "file", "file"),
                quanti(registrazioni.len(), "registrazione", "registrazioni")
            ),
            rifiutati: self.rifiutati.clone(),
            esclusi: self.esclusi.iter().map(|&i| self.riga(i, None)).collect(),
            blocco: self.blocco(&ricomposte),
            conclusione: match registrazioni.len() {
                1 => "Verrà creata 1 sessione e si aprirà. Prende il posto di quella \
                      eventualmente aperta."
                    .into(),
                n => format!(
                    "Verranno create {n} sessioni e si aprirà la prima. Prende il posto di \
                     quella eventualmente aperta."
                ),
            },
            registrazioni,
            da_aprire: None,
            aperta: None,
            cartella: None,
        }
    }
}

/// shortcut: il file sta tutto in memoria, come i suoi campioni; una notte è sotto i 100 MB.
fn scelto(percorso: &Path, nome: &str) -> Result<Scelto, String> {
    let byte = fs::read(percorso).map_err(|e| format!("{nome}: lettura non riuscita ({e})."))?;
    Ok(Scelto {
        log: leggi(nome, &mut byte.as_slice())?,
        percorso: percorso.into(),
        byte: byte.len() as u64,
        sha256: impronta(&byte),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alle(anno: i16, mese: i8, giorno: i8, ora: i8, minuto: i8) -> String {
        let quando = jiff::civil::date(anno, mese, giorno).at(ora, minuto, 0, 0);
        titolo(&quando.in_tz("UTC").unwrap())
    }

    #[test]
    fn il_titolo_e_la_notte_dalle_18_alle_4_59_e_il_giorno_negli_altri_orari() {
        assert_eq!(alle(2026, 1, 15, 17, 59), "15 gennaio 2026");
        assert_eq!(
            alle(2026, 1, 15, 18, 0),
            "Notte tra il 15 e il 16 gennaio 2026"
        );
        assert_eq!(
            alle(2026, 1, 16, 4, 59),
            "Notte tra il 15 e il 16 gennaio 2026"
        );
        assert_eq!(alle(2026, 1, 16, 5, 0), "16 gennaio 2026");
    }

    #[test]
    fn il_titolo_scrive_mese_anno_e_articolo() {
        assert_eq!(
            alle(2026, 1, 31, 23, 0),
            "Notte tra il 31 gennaio e il 1 febbraio 2026"
        );
        assert_eq!(
            alle(2027, 1, 1, 1, 0),
            "Notte tra il 31 dicembre 2026 e il 1 gennaio 2027"
        );
        assert_eq!(alle(2026, 3, 8, 22, 0), "Notte tra l'8 e il 9 marzo 2026");
        assert_eq!(alle(2026, 3, 7, 22, 0), "Notte tra il 7 e l'8 marzo 2026");
        assert_eq!(
            alle(2026, 3, 11, 22, 0),
            "Notte tra l'11 e il 12 marzo 2026"
        );
    }
}
