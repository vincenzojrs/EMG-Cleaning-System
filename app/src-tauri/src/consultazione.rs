//! La sessione aperta e ciò che la pagina disegna di lei. I testi sono già in italiano.

use crate::annotazioni::Annotazioni;
use crate::importazione::{durata, titolo};
use crate::logger::{scarto_ms, Campione, MARGINE_ORA};
use crate::sessione::{self, Letta, Origine, Sessione};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const DIECI_MINUTI_MS: i64 = 600_000;
const DIECI_SECONDI_MS: i64 = 10_000;
const PERIODO_MS: i64 = 10;
/// Oltre questo tempo tra due campioni c'è un buco.
const BUCO_MS: i64 = 15;

#[derive(Debug, Default, Serialize)]
pub struct Elenco {
    pub sessioni: Vec<Riga>,
    pub errore: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Riga {
    /// La cartella: la pagina la rimanda per aprirla.
    pub nome: String,
    pub titolo: String,
    pub inizio: String,
    pub durata: String,
    pub ora_a_mano: bool,
    /// Perché non si può aprire.
    pub motivo: Option<String>,
    pub aperta: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Aperta {
    pub titolo: String,
    pub inizio: String,
    pub durata: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ampiezza {
    Notte,
    Minuti,
    Secondi,
}

#[derive(Debug, Serialize)]
pub struct Tacca {
    pub ms: i64,
    pub testo: String,
}

#[derive(Debug, Serialize)]
pub struct Grafico {
    /// Quella disegnata: una più lunga della notte diventa la notte intera.
    pub ampiezza: Ampiezza,
    pub da_ms: i64,
    pub a_ms: i64,
    /// Il centro da chiedere per spostarsi di mezza schermata; assente al bordo.
    pub indietro: Option<i64>,
    pub avanti: Option<i64>,
    pub dieci_minuti: bool,
    pub dieci_secondi: bool,
    pub vedi: String,
    pub buchi: Option<String>,
    /// Il fuso in cui la pagina scrive l'ora del punto; assente vale quello del computer.
    pub fuso: Option<String>,
    pub tacche: Vec<Tacca>,
    /// I valori dell'asse, in mV: il primo è il fondo, l'ultimo la cima.
    pub scala: Vec<i32>,
    /// Punti `[ms, minimo, massimo]`, un elenco per ogni tratto senza buchi.
    pub tratti: Vec<Vec<[f64; 3]>>,
    pub marcatori: Vec<i64>,
}

/// Le note manuali come le mostra la tabella.
#[derive(Debug, Serialize)]
pub struct Note {
    pub note: Vec<Nota>,
    /// Perché non si possono leggere né modificare.
    pub guasto: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Nota {
    pub id: u64,
    /// "N1", "N2"... in ordine di inizio: lo stesso sul grafico.
    pub n: String,
    pub inizio: String,
    /// Vuota per un istante.
    pub fine: String,
    pub testo: String,
    pub inizio_ms: i64,
    pub fine_ms: Option<i64>,
}

/// Un campione con la sua ora; `tratto` cambia a ogni buco.
struct Punto {
    ms: i64,
    mv: i16,
    tratto: u32,
}

/// La sessione aperta, pronta da disegnare.
struct Notte {
    cartella: PathBuf,
    aperta: Aperta,
    fuso: TimeZone,
    /// Il nome del fuso della sessione, se è stato riconosciuto.
    nome_fuso: Option<String>,
    /// Mai vuoto, in ordine di ora.
    punti: Vec<Punto>,
    /// Dal primo all'ultimo campione, allargata ai marcatori vicini.
    da_ms: i64,
    a_ms: i64,
    buchi: Vec<(i64, i64)>,
    marcatori: Vec<i64>,
    annotazioni: Annotazioni,
}

pub struct Consultazione {
    fuso: TimeZone,
    notte: Option<Notte>,
    /// Cartella e nome della prima sessione di "Crea sessioni": la pagina non li rimanda.
    creata: Option<(PathBuf, String)>,
}

fn locale(fuso: &TimeZone, ms: i64) -> ZonedDateTime {
    // Le ore della sessione sono già state controllate alla lettura.
    Timestamp::from_millisecond(ms)
        .unwrap_or_default()
        .to_zoned_datetime(fuso.clone())
}

fn riconosciuto(nome: &str) -> Option<TimeZone> {
    TimeZone::get(nome).ok().filter(|fuso| !fuso.is_unknown())
}

/// L'ora del giorno, `hh:mm:ss`.
fn hms(fuso: &TimeZone, ms: i64) -> String {
    locale(fuso, ms).strftime("%H:%M:%S").to_string()
}

/// Al massimo nove, alle ore tonde del fuso.
fn tacche(fuso: &TimeZone, da: i64, a: i64) -> Vec<Tacca> {
    const PASSI: [i64; 16] = [
        2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 10_800, 21_600, 43_200,
    ];
    let durata = (a / 1000).saturating_sub(da / 1000).max(1);
    // Oltre, si divide in otto parti.
    let passo = PASSI.into_iter().find(|passo| durata / passo <= 8);
    let passo = passo.unwrap_or(durata / 8 + 1);
    let scarto = i64::from(fuso.to_offset(locale(fuso, da).timestamp()).seconds());
    // Il primo secondo intero da `da` che nel fuso è un multiplo del passo.
    let mut alle = da.div_euclid(1000) + i64::from(da.rem_euclid(1000) > 0);
    alle += (passo - (alle + scarto).rem_euclid(passo)) % passo;
    let mut tacche = Vec::new();
    while alle <= a / 1000 {
        tacche.push(Tacca {
            ms: alle * 1000,
            testo: hms(fuso, alle * 1000),
        });
        alle += passo;
    }
    tacche
}

/// Di ogni colonna il minimo e il massimo. Un buco spezza la linea solo se cambia colonna:
/// così i punti restano al massimo quanti le colonne.
fn curva(punti: &[Punto], da: i64, a: i64, colonne: i64) -> Vec<Vec<[f64; 3]>> {
    let colonna = |ms: i64| (ms - da) * colonne / (a - da);
    let mut tratti: Vec<Vec<[f64; 3]>> = Vec::new();
    let mut prima: Option<(i64, u32)> = None;
    for p in punti {
        let (qui, mv) = (colonna(p.ms), f64::from(p.mv));
        let stessa = prima.is_some_and(|(c, _)| c == qui);
        if !stessa && prima.is_none_or(|(_, tratto)| tratto != p.tratto) {
            tratti.push(Vec::new());
        }
        if let Some(tratto) = tratti.last_mut() {
            match tratto.last_mut() {
                Some(punto) if stessa => {
                    punto[1] = punto[1].min(mv);
                    punto[2] = punto[2].max(mv);
                }
                _ => tratto.push([p.ms as f64, mv, mv]),
            }
        }
        prima = Some((qui, p.tratto));
    }
    tratti
}

/// Da tre a sei valori tondi attorno a ciò che si vede.
fn scala(punti: &[Punto]) -> Vec<i32> {
    let Some(minimo) = punti.iter().map(|p| i32::from(p.mv)).min() else {
        return Vec::new();
    };
    let massimo = punti
        .iter()
        .map(|p| i32::from(p.mv))
        .max()
        .unwrap_or(minimo);
    // Con un solo valore la linea sta a metà.
    let (minimo, massimo) = if minimo == massimo {
        (minimo - 1, massimo + 1)
    } else {
        (minimo, massimo)
    };
    let passo = (0..6)
        .flat_map(|e| [1, 2, 5].map(|m| m * 10_i32.pow(e)))
        .find(|passo| passo * 4 >= massimo - minimo)
        .unwrap_or(1_000_000);
    let fondo = minimo.div_euclid(passo);
    let cima = (massimo + passo - 1).div_euclid(passo);
    (fondo..=cima).map(|n| n * passo).collect()
}

fn testo_buchi(buchi: &[(i64, i64)], da: i64, a: i64) -> Option<String> {
    let (mut quanti, mut totale) = (0, 0);
    for &(inizio, fine) in buchi {
        // Anche un indice saltato senza tempo perso conta.
        if inizio < a && fine.max(inizio + 1) > da {
            quanti += 1;
            totale += fine.min(a) - inizio.max(da);
        }
    }
    let tratti = match quanti {
        0 => return None,
        1 => "1 tratto".into(),
        n => format!("{n} tratti"),
    };
    let lungo = if totale < 1000 {
        "meno di 1 s".into()
    } else {
        durata(totale)
    };
    Some(format!(
        "{tratti} senza campioni in quello che vedi, {lungo} in tutto."
    ))
}

fn ms(ns: i64) -> i64 {
    ns.div_euclid(1_000_000)
}

impl Notte {
    fn note(&self) -> Note {
        let note = self.annotazioni.manuali().enumerate().map(|(i, r)| {
            let (inizio_ms, fine_ms) = (ms(r.inizio_ns), r.fine_ns.map(ms));
            Nota {
                id: r.id,
                n: format!("N{}", i + 1),
                inizio: hms(&self.fuso, inizio_ms),
                fine: fine_ms.map_or(String::new(), |f| hms(&self.fuso, f)),
                testo: r.testo.clone(),
                inizio_ms,
                fine_ms,
            }
        });
        Note {
            note: note.collect(),
            guasto: self.annotazioni.guasto(),
        }
    }

    fn new(cartella: PathBuf, letta: Letta, fuso: TimeZone) -> Result<Self, String> {
        let Letta { sessione, unite } = letta;
        let mut campioni: Vec<(i64, usize, Campione)> = Vec::new();
        let mut marcatori = Vec::new();
        for (n, (accensione, unita)) in sessione.accensioni.iter().zip(&unite).enumerate() {
            let Some(primo) = unita.campioni.first() else {
                continue;
            };
            let inizio = accensione
                .inizio_ms
                .ok_or("sessione.json è rovinato o incompleto.")?;
            campioni.extend(unita.campioni.iter().map(|c| {
                let ms = inizio + i64::from(c.tempo_ms) - i64::from(primo.tempo_ms);
                (ms, n, *c)
            }));
            marcatori.extend(
                unita
                    .eventi
                    .iter()
                    .filter(|e| e.tipo == "marcatore")
                    .filter_map(|e| Some(inizio + scarto_ms(&unita.campioni, e.campione)?)),
            );
        }
        campioni.sort_by_key(|c| c.0);
        marcatori.sort_unstable();
        let mut punti = Vec::with_capacity(campioni.len());
        let mut buchi = Vec::new();
        let (mut tratto, mut prima) = (0, None::<(i64, usize, u32)>);
        for (ms, n, c) in campioni {
            if let Some((prima_ms, accensione, campione)) = prima {
                if accensione != n
                    || c.campione.checked_sub(campione) != Some(1)
                    || ms - prima_ms > BUCO_MS
                {
                    tratto += 1;
                    let fine = prima_ms + PERIODO_MS;
                    buchi.push((fine, ms.max(fine)));
                }
            }
            prima = Some((ms, n, c.campione));
            punti.push(Punto {
                ms,
                mv: c.mv,
                tratto,
            });
        }
        let aperta = aperta(&sessione, &fuso, sessione::fine_ms(&sessione, &unite))
            .filter(|_| !punti.is_empty())
            .ok_or("La sessione non ha campioni.")?;
        // Un marcatore appena fuori dai campioni letti si vede; uno lontanissimo (indice
        // rovinato) non allunga la notte. Il limite è quello del lettore per l'ora del Mac.
        let margine = i64::from(MARGINE_ORA) * PERIODO_MS;
        let primo = punti.first().map_or(0, |p| p.ms);
        let ultimo = punti.last().map_or(0, |p| p.ms);
        let vicini = marcatori
            .iter()
            .copied()
            .filter(|ms| (primo - margine..=ultimo + margine).contains(ms));
        let da_ms = vicini.clone().fold(primo, i64::min);
        let a_ms = vicini.fold(ultimo, i64::max) + PERIODO_MS;
        Ok(Self {
            da_ms,
            a_ms,
            annotazioni: Annotazioni::leggi(&cartella),
            cartella,
            aperta,
            nome_fuso: riconosciuto(&sessione.fuso).and(Some(sessione.fuso)),
            fuso,
            punti,
            buchi,
            marcatori,
        })
    }
}

/// Titolo, ora di inizio e durata, come dopo l'importazione.
fn aperta(sessione: &Sessione, fuso: &TimeZone, fine: Option<i64>) -> Option<Aperta> {
    let inizio = sessione.inizio_ms()?;
    let z = locale(fuso, inizio);
    Some(Aperta {
        titolo: titolo(&z),
        inizio: z.strftime("%H:%M").to_string(),
        durata: fine.map_or("-".into(), |fine| durata(fine - inizio)),
    })
}

impl Consultazione {
    /// Il fuso del computer arriva da fuori: i test non dipendono da lui.
    pub fn new(fuso: TimeZone) -> Self {
        Self {
            fuso,
            notte: None,
            creata: None,
        }
    }

    /// Il fuso scritto nella sessione; se non si riconosce, quello del computer.
    fn fuso_di(&self, sessione: &Sessione) -> TimeZone {
        riconosciuto(&sessione.fuso).unwrap_or_else(|| self.fuso.clone())
    }

    /// Le sessioni della cartella, la più recente in alto e quelle illeggibili in fondo.
    pub fn elenco(&self, cartella: Option<&Path>) -> Elenco {
        let Some(cartella) = cartella else {
            return Elenco::default();
        };
        let mut voci = match sessione::elenco(cartella) {
            Ok(voci) => voci,
            Err(errore) => {
                return Elenco {
                    errore: Some(errore),
                    ..Elenco::default()
                }
            }
        };
        let inizio = |v: &sessione::Voce| v.sessione.as_ref().ok().and_then(Sessione::inizio_ms);
        voci.sort_by(|a, b| (inizio(b), &b.nome).cmp(&(inizio(a), &a.nome)));
        let sessioni = voci
            .into_iter()
            .map(|voce| {
                let aperta_qui = self
                    .notte
                    .as_ref()
                    .is_some_and(|n| n.cartella == cartella.join(&voce.nome));
                let (mut riga, motivo) = (None, voce.sessione.as_ref().err().cloned());
                let mut ora_a_mano = false;
                if let Ok(s) = &voce.sessione {
                    let fuso = self.fuso_di(s);
                    riga = aperta(s, &fuso, voce.fine_ms).map(|a| Aperta {
                        // Con i secondi si distinguono due correzioni della stessa notte.
                        inizio: s.inizio_ms().map_or(a.inizio, |ms| hms(&fuso, ms)),
                        ..a
                    });
                    ora_a_mano = s
                        .accensioni
                        .iter()
                        .any(|a| a.origine == Some(Origine::Mano));
                }
                let riga = riga.unwrap_or_else(|| Aperta {
                    titolo: voce.nome.clone(),
                    inizio: "-".into(),
                    durata: "-".into(),
                });
                Riga {
                    nome: voce.nome,
                    titolo: riga.titolo,
                    inizio: riga.inizio,
                    durata: riga.durata,
                    ora_a_mano,
                    motivo,
                    aperta: aperta_qui,
                }
            })
            .collect();
        Elenco {
            sessioni,
            errore: None,
        }
    }

    /// Se qualcosa fallisce resta aperta la sessione di prima.
    pub fn apri(&mut self, cartella: &Path, nome: &str) -> Result<(), String> {
        let letta = sessione::apri(cartella, nome)?;
        let fuso = self.fuso_di(&letta.sessione);
        self.notte = Some(Notte::new(cartella.join(nome), letta, fuso)?);
        Ok(())
    }

    /// La prima sessione di "Crea sessioni": si apre e si ricorda dov'è.
    pub fn apri_creata(&mut self, cartella: &Path, nome: &str) -> Result<(), String> {
        self.creata = Some((cartella.into(), nome.into()));
        self.apri(cartella, nome)
    }

    /// Dalla cartella in cui è nata, anche se quella di lavoro è cambiata.
    pub fn riapri_creata(&mut self) -> Result<(), String> {
        let (cartella, nome) = self.creata.clone().ok_or("Nessuna sessione creata.")?;
        self.apri(&cartella, &nome)
    }

    pub fn aperta(&self) -> Option<Aperta> {
        self.notte.as_ref().map(|n| n.aperta.clone())
    }

    pub fn chiudi(&mut self) {
        self.notte = None;
    }

    pub fn note(&self) -> Result<Note, String> {
        let notte = self.notte.as_ref().ok_or("Nessuna sessione aperta.")?;
        Ok(notte.note())
    }

    pub fn rimuovi_nota(&mut self, id: u64) -> Result<Note, String> {
        let notte = self.notte.as_mut().ok_or("Nessuna sessione aperta.")?;
        notte.annotazioni.rimuovi(id)?;
        Ok(notte.note())
    }

    /// L'intervallo sta attorno a `centro_ms` e dentro la notte.
    pub fn grafico(
        &self,
        ampiezza: Ampiezza,
        centro_ms: Option<i64>,
        colonne: usize,
    ) -> Result<Grafico, String> {
        let notte = self.notte.as_ref().ok_or("Nessuna sessione aperta.")?;
        let (inizio, fine) = (notte.da_ms, notte.a_ms);
        let tutta = fine - inizio;
        let larga = match ampiezza {
            Ampiezza::Notte => None,
            Ampiezza::Minuti => Some(DIECI_MINUTI_MS),
            Ampiezza::Secondi => Some(DIECI_SECONDI_MS),
        }
        .filter(|&larga| larga <= tutta);
        let ampiezza = larga.map_or(Ampiezza::Notte, |_| ampiezza);
        let larga = larga.unwrap_or(tutta);
        let centro = centro_ms.unwrap_or(inizio + tutta / 2);
        let da = centro.saturating_sub(larga / 2).clamp(inizio, fine - larga);
        let a = da + larga;
        let punti = &notte.punti
            [notte.punti.partition_point(|p| p.ms < da)..notte.punti.partition_point(|p| p.ms < a)];
        // A 10 secondi una colonna per millisecondo: nessun campione si unisce a un altro.
        let colonne = if ampiezza == Ampiezza::Secondi {
            larga
        } else {
            colonne.clamp(100, 4000) as i64
        };
        let fuso = &notte.fuso;
        let ora = |ms| {
            let formato = if ampiezza == Ampiezza::Secondi {
                "%H:%M:%S"
            } else {
                "%H:%M"
            };
            locale(fuso, ms).strftime(formato).to_string()
        };
        Ok(Grafico {
            ampiezza,
            da_ms: da,
            a_ms: a,
            indietro: (da > inizio).then_some(da),
            avanti: (a < fine).then_some(da + larga),
            dieci_minuti: tutta >= DIECI_MINUTI_MS,
            dieci_secondi: tutta >= DIECI_SECONDI_MS,
            vedi: format!("Stai vedendo: dalle {} alle {}.", ora(da), ora(a)),
            buchi: testo_buchi(&notte.buchi, da, a),
            fuso: notte.nome_fuso.clone(),
            tacche: tacche(fuso, da, a),
            scala: scala(punti),
            tratti: curva(punti, da, a, colonne),
            marcatori: notte
                .marcatori
                .iter()
                .copied()
                .filter(|&ms| ms >= da && ms < a)
                .collect(),
        })
    }
}
