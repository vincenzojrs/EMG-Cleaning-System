//! Le contrazioni proposte dalla regola e le decisioni prese, in `decisioni.json`.

use crate::annotazioni::{sostituisci, su_disco};
use crate::difetti::Punto;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const PERIODO_MS: i64 = 10;
/// La versione della regola scritta accanto a ogni decisione.
const REGOLA: u32 = 1;
const FILE: &str = "decisioni.json";
const ILLEGGIBILE: &str =
    "decisioni.json non si può leggere: le decisioni non si modificano e il file resta com'è.";
const PIU_RECENTE: &str =
    "decisioni.json viene da una versione più recente di EMGPAP: le decisioni non si modificano.";
const CAMBIATO: &str = "decisioni.json è cambiato sul disco dopo l'apertura: non lo sovrascrivo. Chiudi la sessione e riaprila.";
const NON_SCRITTO: &str =
    "Non riesco a scrivere decisioni.json: controlla spazio e permessi, poi riprova.";
const SPARITA: &str = "Questa contrazione non c'è più: ricontrolla la tabella.";
/// Un calo più breve non interrompe uno scatto o una stretta.
const CALO_MS: i64 = 100;

/// I valori modificabili; quelli predefiniti e le loro fonti sono nel README dell'app.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Regola {
    pub scatto_minimo_s: f64,
    pub scatto_massimo_s: f64,
    pub scatti_minimi: u32,
    pub stretta_oltre_s: f64,
    pub pausa_massima_s: f64,
    /// La soglia senza prova, in "volte il riposo".
    pub soglia_riposo: f64,
    /// La soglia con la prova, in % del massimo volontario.
    pub soglia_massimo: f64,
}

impl Default for Regola {
    fn default() -> Self {
        Self {
            scatto_minimo_s: 0.25,
            scatto_massimo_s: 2.0,
            scatti_minimi: 3,
            stretta_oltre_s: 2.0,
            pausa_massima_s: 3.0,
            soglia_riposo: 3.0,
            soglia_massimo: 10.0,
        }
    }
}

impl Regola {
    pub fn controlla(&self) -> Result<(), &'static str> {
        let positivi = [
            self.scatto_minimo_s,
            self.scatto_massimo_s,
            self.stretta_oltre_s,
            self.pausa_massima_s,
            self.soglia_riposo,
            self.soglia_massimo,
        ];
        if positivi.iter().any(|v| !v.is_finite() || *v <= 0.0) || self.scatti_minimi == 0 {
            Err("Tutti i valori devono essere numeri maggiori di zero.")
        } else if self.scatto_massimo_s < self.scatto_minimo_s {
            Err("La durata massima di uno scatto è più corta di quella minima.")
        } else {
            Ok(())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    Scatti,
    Stretta,
    Mista,
}

/// Intervallo semiaperto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Episodio {
    pub da_ms: i64,
    pub a_ms: i64,
    pub tipo: Tipo,
}

/// I tratti sopra soglia di un pezzo di segnale senza interruzioni, classificati e raggruppati.
fn episodi(attivi: &[(i64, i64)], regola: &Regola, trovati: &mut Vec<Episodio>) {
    let ms = |s: f64| (s * 1000.0).round() as i64;
    // Inizio, fine, scatti e strette dell'episodio in corso.
    let mut aperto: Option<(i64, i64, u32, u32)> = None;
    let mut chiudi = |(da_ms, a_ms, scatti, strette)| {
        let tipo = match (scatti, strette) {
            (0, 1..) => Tipo::Stretta,
            (1.., 1..) => Tipo::Mista,
            (n, 0) if n >= regola.scatti_minimi => Tipo::Scatti,
            _ => return,
        };
        trovati.push(Episodio { da_ms, a_ms, tipo });
    };
    for &(da, a) in attivi {
        let lungo = a - da;
        let stretta = lungo > ms(regola.stretta_oltre_s);
        let scatto =
            !stretta && (ms(regola.scatto_minimo_s)..=ms(regola.scatto_massimo_s)).contains(&lungo);
        if !stretta && !scatto {
            continue;
        }
        let (scatto, stretta) = (u32::from(scatto), u32::from(stretta));
        aperto = Some(match aperto {
            Some((inizio, fine, n, m)) if da - fine < ms(regola.pausa_massima_s) => {
                (inizio, a, n + scatto, m + stretta)
            }
            prima => {
                if let Some(episodio) = prima {
                    chiudi(episodio);
                }
                (da, a, scatto, stretta)
            }
        });
    }
    if let Some(episodio) = aperto {
        chiudi(episodio);
    }
}

/// Gli episodi in ordine di inizio. Sopra soglia vale `corretto / divisore > soglia`; un buco
/// (`tratto` che cambia) o un campione senza valore corretto chiude tutto.
pub fn proposte(
    punti: &[Punto],
    corretti: &[Option<i16>],
    divisore: f64,
    soglia: f64,
    regola: &Regola,
) -> Vec<Episodio> {
    let mut trovati = Vec::new();
    let mut attivi: Vec<(i64, i64)> = Vec::new();
    let mut tratto = 0;
    for (p, corretto) in punti.iter().zip(corretti) {
        if corretto.is_none() || p.tratto != tratto {
            episodi(&attivi, regola, &mut trovati);
            attivi.clear();
            tratto = p.tratto;
        }
        if corretto.is_some_and(|c| f64::from(c) / divisore > soglia) {
            let fine = p.ms + PERIODO_MS;
            match attivi.last_mut() {
                Some(ultimo) if p.ms - ultimo.1 < CALO_MS => ultimo.1 = fine,
                _ => attivi.push((p.ms, fine)),
            }
        }
    }
    episodi(&attivi, regola, &mut trovati);
    trovati
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Esito {
    Confermata,
    Scartata,
}

/// Una voce di `decisioni`, con i nanosecondi come testo.
#[derive(Serialize, Deserialize)]
struct Scritta {
    inizio_unix_ns: String,
    fine_unix_ns: String,
    tipo: Tipo,
    esito: Esito,
    regola: u32,
}

#[derive(Debug, Clone)]
struct Decisione {
    episodio: Episodio,
    esito: Esito,
    /// La voce com'è nel file: i campi sconosciuti restano.
    scritta: Value,
}

/// Una riga: una proposta (senza esito) o una decisione.
pub type Contrazione = (Episodio, Option<Esito>);

fn decisione(scritta: &Value) -> Option<Decisione> {
    let s = Scritta::deserialize(scritta).ok()?;
    let ms = |ns: &str| i64::try_from(ns.parse::<i128>().ok()? / 1_000_000).ok();
    let (da_ms, a_ms) = (ms(&s.inizio_unix_ns)?, ms(&s.fine_unix_ns)?);
    if a_ms <= da_ms {
        return None;
    }
    Some(Decisione {
        episodio: Episodio {
            da_ms,
            a_ms,
            tipo: s.tipo,
        },
        esito: s.esito,
        scritta: scritta.clone(),
    })
}

/// Il file intero e le sue decisioni, oppure perché non si usa.
fn capite(contenuto: &[u8]) -> Result<(Value, Vec<Decisione>), &'static str> {
    let json: Value = serde_json::from_slice(contenuto).map_err(|_| ILLEGGIBILE)?;
    if json["versione"].as_u64().is_some_and(|v| v > 1) {
        return Err(PIU_RECENTE);
    }
    let prese = json["decisioni"]
        .as_array()
        .filter(|_| json["versione"] == 1)
        .and_then(|voci| voci.iter().map(decisione).collect())
        .ok_or(ILLEGGIBILE)?;
    Ok((json, prese))
}

/// Le decisioni e le proposte che non ne toccano nessuna, in ordine di inizio.
fn unite(prese: &[Decisione], proposte: &[Episodio]) -> Vec<Contrazione> {
    let libera = |p: &&Episodio| {
        let tocca = |d: &Decisione| p.da_ms < d.episodio.a_ms && d.episodio.da_ms < p.a_ms;
        !prese.iter().any(tocca)
    };
    let decise = prese.iter().map(|d| (d.episodio, Some(d.esito)));
    let proposte = proposte.iter().filter(libera).map(|&p| (p, None));
    let mut tutte: Vec<Contrazione> = decise.chain(proposte).collect();
    tutte.sort_by_key(|(e, _)| (e.da_ms, e.a_ms));
    tutte
}

fn da_rivedere(tutte: &[Contrazione]) -> u64 {
    tutte.iter().filter(|(_, esito)| esito.is_none()).count() as u64
}

/// La colonna "Contrazioni" dell'elenco: si legge soltanto ciò che è stato ricordato.
pub fn riassunto(sessione: &Path) -> String {
    let decisioni = Decisioni::leggi(sessione);
    if decisioni.guasto.is_some() {
        return "-".into();
    }
    let confermata = |d: &&Decisione| d.esito == Esito::Confermata;
    match decisioni.json["da_rivedere"].as_u64() {
        None => "Da aprire".into(),
        Some(0) => match decisioni.prese.iter().filter(confermata).count() {
            1 => "1 confermata".into(),
            n => format!("{n} confermate"),
        },
        Some(n) => format!("{n} da rivedere"),
    }
}

/// Le decisioni di una sessione. Il file si riscrive solo se sul disco è ancora quello letto.
#[derive(Debug)]
pub struct Decisioni {
    file: PathBuf,
    /// `None` se il file non c'è.
    letto: Option<Vec<u8>>,
    json: Value,
    prese: Vec<Decisione>,
    guasto: Option<&'static str>,
}

impl Decisioni {
    pub fn leggi(sessione: &Path) -> Self {
        let file = sessione.join(FILE);
        let vuote = || (json!({"versione": 1, "decisioni": []}), Vec::new());
        let (letto, capite) = match su_disco(&file) {
            Ok(Some(contenuto)) => {
                let capite = capite(&contenuto);
                (Some(contenuto), capite)
            }
            Ok(None) => (None, Ok(vuote())),
            Err(_) => (None, Err(ILLEGGIBILE)),
        };
        let guasto = capite.as_ref().err().copied();
        let (json, prese) = capite.unwrap_or_else(|_| vuote());
        Self {
            file,
            letto,
            json,
            prese,
            guasto,
        }
    }

    /// Perché le decisioni non si possono modificare.
    pub fn guasto(&self) -> Option<&'static str> {
        self.guasto
    }

    pub fn contrazioni(&self, proposte: &[Episodio]) -> Vec<Contrazione> {
        unite(&self.prese, proposte)
    }

    /// Le proposte che non si vedono perché toccano una decisione, ma hanno almeno `minimo_ms`
    /// che nessuna decisione copre.
    pub fn nascoste(&self, proposte: &[Episodio], minimo_ms: i64) -> usize {
        let mut decise: Vec<(i64, i64)> = self
            .prese
            .iter()
            .map(|d| (d.episodio.da_ms, d.episodio.a_ms))
            .collect();
        decise.sort_unstable();
        proposte
            .iter()
            .filter(|p| {
                let (mut tocca, mut scoperto, mut fino) = (false, 0, p.da_ms);
                for &(da, a) in decise.iter().filter(|d| d.0 < p.a_ms && p.da_ms < d.1) {
                    tocca = true;
                    scoperto += (da - fino).max(0);
                    fino = fino.max(a);
                }
                tocca && scoperto + (p.a_ms - fino).max(0) >= minimo_ms
            })
            .count()
    }

    /// Prima il disco, poi la memoria.
    fn scrivi(&mut self, prese: Vec<Decisione>, proposte: &[Episodio]) -> Result<(), String> {
        if let Some(motivo) = self.guasto {
            return Err(motivo.into());
        }
        if su_disco(&self.file).map_err(|_| NON_SCRITTO)? != self.letto {
            return Err(CAMBIATO.into());
        }
        let mut json = self.json.clone();
        json["decisioni"] = prese.iter().map(|d| d.scritta.clone()).collect();
        json["da_rivedere"] = da_rivedere(&unite(&prese, proposte)).into();
        let contenuto = format!("{json}\n").into_bytes();
        sostituisci(&self.file, &contenuto).map_err(|_| NON_SCRITTO)?;
        (self.letto, self.json, self.prese) = (Some(contenuto), json, prese);
        Ok(())
    }

    /// Scrive quante sono da rivedere, per l'elenco, se è cambiato. È solo un promemoria:
    /// se non si scrive l'elenco resta indietro e le decisioni non ne risentono.
    pub fn ricorda(&mut self, proposte: &[Episodio]) {
        let adesso = da_rivedere(&self.contrazioni(proposte));
        if self.json["da_rivedere"].as_u64() != Some(adesso) {
            let _ = self.scrivi(self.prese.clone(), proposte);
        }
    }

    /// Conferma o scarta delle proposte; senza `esito` toglie le decisioni, che tornano da
    /// rivedere. Vale tutto o niente.
    pub fn decidi(
        &mut self,
        proposte: &[Episodio],
        intervalli: &[(i64, i64)],
        esito: Option<Esito>,
    ) -> Result<(), String> {
        let mut prese = self.prese.clone();
        let qui = |e: &Episodio, t: &(i64, i64)| (e.da_ms, e.a_ms) == *t;
        for intervallo in intervalli {
            let Some(esito) = esito else {
                let dove = prese.iter().position(|d| qui(&d.episodio, intervallo));
                prese.remove(dove.ok_or(SPARITA)?);
                continue;
            };
            let (episodio, _) = unite(&prese, proposte)
                .into_iter()
                .find(|(e, deciso)| deciso.is_none() && qui(e, intervallo))
                .ok_or(SPARITA)?;
            let ns = |ms: i64| (i128::from(ms) * 1_000_000).to_string();
            let scritta = Scritta {
                inizio_unix_ns: ns(episodio.da_ms),
                fine_unix_ns: ns(episodio.a_ms),
                tipo: episodio.tipo,
                esito,
                regola: REGOLA,
            };
            prese.push(Decisione {
                episodio,
                esito,
                scritta: serde_json::to_value(scritta).map_err(|e| e.to_string())?,
            });
        }
        prese.sort_by_key(|d| d.episodio.da_ms);
        self.scrivi(prese, proposte)
    }
}
