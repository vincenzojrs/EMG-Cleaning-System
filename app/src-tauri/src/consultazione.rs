//! La sessione aperta e ciò che la pagina disegna di lei. I testi sono già in italiano.

use crate::annotazioni::Annotazioni;
use crate::attivita::{self, Attivita};
use crate::difetti::{self, Difetto, Punto, Tipo};
use crate::esportazione::{self, Contenuto, Pacchetto, Scelte};
use crate::importazione::{durata, titolo, Quale};
use crate::logger::{self, scarto_ms, Campione, MARGINE_ORA};
use crate::sessione::{self, Letta, Origine, Scarto, SensoreLetto, Sessione};
use jiff::civil::Time;
use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{Timestamp, ZonedDateTime};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// La vista più stretta; una notte più corta si vede solo intera.
const MINIMA_MS: u64 = 10_000;
/// Fino a questa durata nessun campione si unisce a un altro.
const DETTAGLIO_MS: i64 = 30_000;
/// Sotto questa durata gli estremi di una vista ingrandita si scrivono con i secondi.
const SENZA_SECONDI_MS: i64 = 600_000;
const PERIODO_MS: i64 = 10;
/// Oltre questo tempo tra due campioni c'è un buco.
const BUCO_MS: i64 = 15;
const CARATTERI: usize = 200;
const PULSANTE: &str = "Pulsante dell'apparecchio";
const SENZA_RIPOSO: &str = "Non ci sono segnaposti perché manca il riposo stimato: in nessun minuto ci sono almeno 5 s di segnale buono.";
/// Le righe dei segnaposti mostrate in tabella; degli altri si dice quanti sono.
const RIGHE: usize = 500;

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
    /// Cambia a ogni apertura riuscita: la pagina sa se la sessione è ancora quella.
    pub apertura: u64,
}

#[derive(Debug, Serialize)]
pub struct Tacca {
    pub ms: i64,
    pub testo: String,
}

#[derive(Debug, Serialize)]
pub struct Grafico {
    pub da_ms: i64,
    pub a_ms: i64,
    /// La finestra da chiedere per spostarsi dell'80 per cento; assente al bordo.
    pub indietro: Option<(i64, i64)>,
    pub avanti: Option<(i64, i64)>,
    /// La durata della notte intera.
    pub notte_ms: i64,
    pub vedi: String,
    pub buchi: Option<String>,
    /// Inizio e fine, in vista, dei tratti senza campioni.
    pub interruzioni: Vec<(i64, i64)>,
    /// Il fuso in cui la pagina scrive l'ora del punto; assente vale quello del computer.
    pub fuso: Option<String>,
    pub tacche: Vec<Tacca>,
    /// I valori dell'asse, in mV: il primo è il fondo, l'ultimo la cima. Comprende il riposo
    /// e i soli campioni buoni in vista; se non ce n'è nessuno, tutti.
    pub scala: Vec<i32>,
    /// Punti `[ms, minimo, massimo]`, un elenco per ogni tratto senza buchi.
    pub tratti: Vec<Vec<[f64; 3]>>,
    pub marcatori: Vec<i64>,
    pub note: Vec<Segno>,
    /// I difetti in vista, con il numero della tabella.
    pub difetti: Vec<Segno>,
    pub segnaposti: Segnaposti,
    /// Il riposo stimato, come `tratti`: la linea si interrompe anche nei difetti.
    pub riposo: Vec<Vec<[f64; 3]>>,
    /// Perché non c'è il riposo in tutta la notte.
    pub senza_riposo: Option<&'static str>,
    /// La media mobile chiesta, come `tratti` con minimo e massimo per colonna.
    pub media: Option<Vec<Vec<[f64; 3]>>>,
}

/// Una fascia di attività sul grafico.
#[derive(Debug, Serialize)]
pub struct Segnaposto {
    pub n: String,
    pub da_ms: i64,
    pub a_ms: i64,
    /// Ciò che la colonna a fianco e l'etichetta mostrano, scritto come in tabella.
    pub tipo: &'static str,
    pub inizio: String,
    pub durata: String,
    pub dettaglio: String,
}

/// I segnaposti: la soglia della regola, quanti nella notte e le fasce in vista.
#[derive(Debug, Serialize)]
pub struct Segnaposti {
    pub soglia_mv: i16,
    pub quanti: usize,
    pub fasce: Vec<Segnaposto>,
    /// I cancellati in vista, senza numero: la colonna li barra, il grafico non li disegna.
    pub cancellate: Vec<Segnaposto>,
    /// Falso se il campo `attivita` non si legge: non si può cancellare.
    pub cancellabili: bool,
}

/// Il campione sotto il cursore.
#[derive(Debug, Serialize)]
pub struct Valore {
    pub mv: i16,
    /// Di quanto sta sopra il riposo; assente nei difetti e senza riposo.
    pub sopra: Option<i16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Genere {
    Segnaposto,
    Nota,
    Marcatore,
    Difetto,
}

/// Le quattro famiglie degli avvenimenti, uguali in PolarPAP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Famiglia {
    Rilevati,
    Tuoi,
    Sospetto,
    Assente,
}

/// Una riga della tabella degli avvenimenti.
#[derive(Debug, Serialize)]
pub struct Voce {
    pub genere: Genere,
    pub famiglia: Famiglia,
    /// "Lunga", "Nota", "Marcatore", "Interruzione", "Saturazione"...
    pub voce: String,
    /// "S1", "N1", "M1", "D1"...: ognuno in ordine di inizio; "-" i cancellati.
    pub n: String,
    pub inizio: String,
    pub inizio_ms: i64,
    /// Solo dei difetti: la fine in ms, per le zone della miniatura.
    pub fine_ms: Option<i64>,
    /// Vuota per un istante.
    pub fine: String,
    pub durata: String,
    pub dettaglio: String,
    pub stato: &'static str,
    /// Solo delle note: per modificarle e rimuoverle.
    pub id: Option<u64>,
    /// Solo dei segnaposti: l'intervallo in ms, per cancellarli e ripristinarli.
    pub tratto: Option<(i64, i64)>,
    /// Solo dei segnaposti: "punta", "breve" o "lunga", per il filtro.
    pub tipo: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Voci {
    /// In ordine di ora; alla stessa ora segnaposti, note, marcatori, difetti. Dei
    /// segnaposti ci sono solo i primi 500 di ogni tipo, dei cancellati i primi 500.
    pub voci: Vec<Voce>,
    /// Inizio e tipo di tutti i segnaposti non cancellati, senza il limite delle righe: per
    /// il navigatore.
    pub istanti: Vec<(i64, &'static str)>,
    pub segnaposti: usize,
    /// Punte, brevi e lunghe tra i segnaposti.
    pub tipi: [usize; 3],
    /// "12 (3 punte, 5 brevi, 4 lunghe)".
    pub riepilogo: String,
    pub cancellati: usize,
    /// Perché i cancellati non si possono leggere né salvare.
    pub attivita_guasto: Option<&'static str>,
    /// Perché le note non si possono leggere né modificare.
    pub guasto: Option<&'static str>,
}

/// I dati della sessione aperta e i totali dei difetti.
#[derive(Debug, Clone, Serialize)]
pub struct Dati {
    pub inizio: String,
    pub origine: String,
    pub fuso: String,
    pub originali: Vec<String>,
    pub cartella: String,
    pub difetti: usize,
    /// La durata dei difetti, contando una volta sola dove si sovrappongono.
    pub non_usabile: String,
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

/// Quale delle due ore chiedere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Campo {
    Inizio,
    Fine,
}

/// Perché una nota non è stata salvata.
#[derive(Debug, Serialize)]
pub struct Rifiuto {
    pub testo: String,
    /// L'ora scritta c'è stata due volte: si sceglie e si salva di nuovo.
    pub chiedi: Option<Campo>,
}

impl<T: Into<String>> From<T> for Rifiuto {
    fn from(testo: T) -> Self {
        Self {
            testo: testo.into(),
            chiedi: None,
        }
    }
}

/// Una nota o un difetto sul grafico; senza `a_ms` è un istante.
#[derive(Debug, Serialize)]
pub struct Segno {
    pub n: String,
    pub da_ms: i64,
    pub a_ms: Option<i64>,
    /// Il nome del difetto; le note non ne hanno.
    pub nome: Option<&'static str>,
    pub famiglia: Famiglia,
}

/// Lo shift della notte aperta e gli estremi che ne risultano.
#[derive(Debug, Serialize)]
pub struct Shift {
    pub secondi: i64,
    /// "+2 min 30 s", "Nessuno".
    pub testo: String,
    /// `hh:mm:ss` del primo campione e della fine dell'ultimo, spostati e com'erano.
    pub inizio: String,
    pub fine: String,
    pub inizio_originale: String,
    pub fine_originale: String,
    /// Perché quello salvato non si può leggere né modificare.
    pub guasto: Option<&'static str>,
}

/// Il sensore della notte aperta.
#[derive(Debug, Serialize)]
pub struct Sensore {
    /// Vuoto se non è scritto.
    pub nome: String,
    /// I nomi delle altre notti e di questa, come suggerimento.
    pub usati: Vec<String>,
    /// Perché quello salvato non si può leggere né modificare.
    pub guasto: Option<&'static str>,
}

/// La parte del nome del file presa dal sensore: lettere e cifre, il resto diventa "-".
fn per_file(nome: &str) -> String {
    let parti: Vec<&str> = nome
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect();
    parti.join("-").chars().take(40).collect()
}

/// Ciò che la finestra "Esporta" mostra prima di scrivere.
#[derive(Debug, Serialize)]
pub struct FinestraEsporta {
    /// "11 segnaposti di attività, 4 difetti, 3 marcatori, 2 note."
    pub voci: String,
    pub scarto: String,
    pub nome: String,
    pub fuso: Option<String>,
    /// Perché attività, difetti e note non si possono includere.
    pub senza_eventi: Option<String>,
    /// Perché non si può esportare.
    pub blocco: Option<&'static str>,
}

fn quanti(n: usize, uno: &str, tanti: &str) -> String {
    format!("{n} {}", if n == 1 { uno } else { tanti })
}

fn testo_scarto(secondi: i64) -> String {
    if secondi == 0 {
        return "Nessuno".into();
    }
    let verso = if secondi < 0 { '-' } else { '+' };
    let s = secondi.unsigned_abs();
    let parti = [(s / 3600, "h"), (s / 60 % 60, "min"), (s % 60, "s")];
    let parti: Vec<String> = parti
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, unita)| format!("{n} {unita}"))
        .collect();
    format!("{verso}{}", parti.join(" "))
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
    /// Due accensioni hanno campioni nello stesso intervallo di tempo.
    sovrapposte: bool,
    annotazioni: Annotazioni,
    scarto: Scarto,
    sensore: SensoreLetto,
    difetti: Vec<Difetto>,
    /// Quali punti stanno fuori dai difetti.
    buoni: Vec<bool>,
    dati: Dati,
    /// `sessione.json` com'era all'apertura o dopo l'ultima scrittura.
    scritto: String,
    /// Il riposo dei segnaposti, uno per punto: calcolato una volta sola.
    fondo: Vec<Option<i16>>,
    senza_riposo: bool,
    cancellati: Vec<(i64, i64)>,
    attivita_guasto: Option<&'static str>,
}

pub struct Consultazione {
    fuso: TimeZone,
    notte: Option<Notte>,
    aperture: u64,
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
fn curva(
    punti: impl Iterator<Item = (i64, u32, f64)>,
    da: i64,
    a: i64,
    colonne: i64,
) -> Vec<Vec<[f64; 3]>> {
    let colonna = |ms: i64| (ms - da) * colonne / (a - da);
    let mut tratti: Vec<Vec<[f64; 3]>> = Vec::new();
    let mut prima: Option<(i64, u32)> = None;
    for (ms, gruppo, valore) in punti {
        let qui = colonna(ms);
        let stessa = prima.is_some_and(|(c, _)| c == qui);
        if !stessa && prima.is_none_or(|(_, g)| g != gruppo) {
            tratti.push(Vec::new());
        }
        if let Some(tratto) = tratti.last_mut() {
            match tratto.last_mut() {
                Some(punto) if stessa => {
                    punto[1] = punto[1].min(valore);
                    punto[2] = punto[2].max(valore);
                }
                _ => tratto.push([ms as f64, valore, valore]),
            }
        }
        prima = Some((qui, gruppo));
    }
    tratti
}

/// Per ogni punto la media di quelli a non più di `mezza` ms. Conta solo i campioni buoni e
/// non attraversa un buco né un difetto: un campione difettoso non ha media.
fn medie(punti: &[Punto], buoni: &[bool], mezza: i64) -> Vec<Option<f64>> {
    let mut medie = vec![None; punti.len()];
    let mut i = 0;
    while i < punti.len() {
        if !buoni[i] {
            i += 1;
            continue;
        }
        // Il tratto di campioni buoni e senza buchi che comincia in `i`.
        let fine = (i + 1..punti.len())
            .find(|&j| !buoni[j] || punti[j].tratto != punti[i].tratto)
            .unwrap_or(punti.len());
        let (mut basso, mut alto, mut somma) = (i, i, 0_i64);
        for j in i..fine {
            while alto < fine && punti[alto].ms - punti[j].ms <= mezza {
                somma += i64::from(punti[alto].mv);
                alto += 1;
            }
            while punti[j].ms - punti[basso].ms > mezza {
                somma -= i64::from(punti[basso].mv);
                basso += 1;
            }
            medie[j] = Some(somma as f64 / (alto - basso) as f64);
        }
        i = fine;
    }
    medie
}

/// Metà della finestra della media, in ms: da 1 a 60 s.
fn mezza(secondi: u32) -> i64 {
    i64::from(secondi.clamp(1, 60)) * 500
}

/// Da tre a sei valori tondi attorno a ciò che si vede.
fn scala(valori: impl Iterator<Item = i32> + Clone) -> Vec<i32> {
    let Some(minimo) = valori.clone().min() else {
        return Vec::new();
    };
    let massimo = valori.max().unwrap_or(minimo);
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

fn nome_difetto(tipo: Tipo) -> &'static str {
    match tipo {
        Tipo::Staccati => "Elettrodi staccati",
        Tipo::Saturazione => "Saturazione",
        Tipo::Salto => "Salto isolato",
        Tipo::Persi => "Campioni persi",
        Tipo::WiFi => "Wi-Fi acceso",
    }
}

/// La durata di una voce.
fn lunga(ms: i64) -> String {
    match ms {
        0 => "0 s".into(),
        ..1000 => "meno di 1 s".into(),
        _ => durata(ms),
    }
}

/// La durata di un segnaposto, fino al decimo sotto il minuto.
fn breve(ms: i64) -> String {
    if ms >= 60_000 {
        return durata(ms);
    }
    format!("{} s", decimale(ms as f64 / 1000.0))
}

/// "2,3 s, +38 mV, forza 60": il tipo sta nella colonna "Voce".
fn dettaglio(v: &Attivita) -> String {
    let durata = breve(v.a_ms - v.da_ms);
    format!("{durata}, +{} mV, forza {}", v.picco_mv, decimale(v.forza))
}

fn maiuscola(testo: &str) -> String {
    let mut lettere = testo.chars();
    let prima = lettere.next().map(char::to_uppercase);
    prima.into_iter().flatten().chain(lettere).collect()
}

/// Sospetto se il segnale c'è ma non è affidabile, assente se non c'è.
fn famiglia(tipo: Tipo) -> Famiglia {
    match tipo {
        Tipo::Saturazione | Tipo::Salto | Tipo::WiFi => Famiglia::Sospetto,
        Tipo::Staccati | Tipo::Persi => Famiglia::Assente,
    }
}

/// Un decimale, con la virgola; senza se è zero.
fn decimale(v: f64) -> String {
    let testo = format!("{v:.1}");
    testo.strip_suffix(".0").unwrap_or(&testo).replace('.', ",")
}

/// `difetti` è in ordine di inizio.
fn non_usabile(difetti: &[Difetto]) -> i64 {
    let (mut totale, mut fino) = (0, i64::MIN);
    for d in difetti {
        totale += (d.a_ms - d.da_ms.max(fino)).max(0);
        fino = fino.max(d.a_ms);
    }
    totale
}

/// Come si è saputa l'ora, per ogni accensione che ne ha una.
fn origine(sessione: &Sessione) -> String {
    let mut origini: Vec<&str> = Vec::new();
    for accensione in &sessione.accensioni {
        let testo = match accensione.origine {
            Some(Origine::Ntp) => "Ricevuta da internet",
            Some(Origine::Mac) => "Presa dall'ora del Mac",
            Some(Origine::Mano) => "Inserita a mano",
            None => continue,
        };
        if !origini.contains(&testo) {
            origini.push(testo);
        }
    }
    origini.join(", ")
}

/// I tratti senza campioni che toccano la vista.
fn buchi_in_vista(buchi: &[(i64, i64)], da: i64, a: i64) -> impl Iterator<Item = &(i64, i64)> {
    // Anche un indice saltato senza tempo perso conta.
    buchi
        .iter()
        .filter(move |&&(inizio, fine)| inizio < a && fine.max(inizio + 1) > da)
}

fn testo_buchi(buchi: &[(i64, i64)], da: i64, a: i64) -> Option<String> {
    let (mut quanti, mut totale) = (0, 0);
    for &(inizio, fine) in buchi_in_vista(buchi, da, a) {
        quanti += 1;
        totale += fine.min(a) - inizio.max(da);
    }
    let tratti = match quanti {
        0 => return None,
        1 => "1 tratto".into(),
        n => format!("{n} tratti"),
    };
    // Un indice saltato senza tempo perso non dura "0 s".
    let lungo = lunga(totale.max(1));
    Some(format!(
        "{tratti} senza campioni in quello che vedi, {lungo} in tutto."
    ))
}

/// Sovrapposti o attaccati diventano uno.
fn fusi(tratti: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let mut tratti = tratti.to_vec();
    tratti.sort_unstable();
    tratti.dedup_by(|dopo, prima| {
        let tocca = dopo.0 <= prima.1;
        if tocca {
            prima.1 = prima.1.max(dopo.1);
        }
        tocca
    });
    tratti
}

/// Se almeno metà di `a` cade nei tratti, che sono in ordine e disgiunti.
fn coperta(tratti: &[(i64, i64)], a: &Attivita) -> bool {
    let primo = tratti.partition_point(|t| t.1 <= a.da_ms);
    let sopra: i64 = tratti[primo..]
        .iter()
        .take_while(|t| t.0 < a.a_ms)
        .map(|t| t.1.min(a.a_ms) - t.0.max(a.da_ms))
        .sum();
    sopra * 2 >= a.a_ms - a.da_ms
}

fn ms(ns: i64) -> i64 {
    ns.div_euclid(1_000_000)
}

/// Il campo dell'ora può omettere i secondi quando sono zero.
fn completa(testo: &str) -> String {
    match testo.len() {
        5 => format!("{testo}:00"),
        _ => testo.into(),
    }
}

fn orario(intero: &str) -> Result<Time, String> {
    let forma = intero.len() == 8
        && intero.bytes().enumerate().all(|(i, b)| match i {
            2 | 5 => b == b':',
            _ => b.is_ascii_digit(),
        });
    let ora = forma.then(|| intero.parse().ok()).flatten();
    ora.ok_or_else(|| "Scrivi le ore nel formato hh:mm:ss.".into())
}

fn testo_nota(testo: &str) -> Result<&str, String> {
    let testo = testo.trim();
    if testo.is_empty() {
        Err("Scrivi il testo della nota.".into())
    } else if testo
        .chars()
        .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
    {
        Err("Il testo sta su una riga sola.".into())
    } else if testo.chars().count() > CARATTERI {
        Err(format!(
            "Il testo è troppo lungo: al massimo {CARATTERI} caratteri."
        ))
    } else {
        Ok(testo)
    }
}

/// Tra due istanti che hanno la stessa ora decide chi scrive.
fn scegli(trovati: &[i64], quale: Option<Quale>, campo: Campo) -> Result<i64, Rifiuto> {
    match (trovati, quale) {
        ([solo], _) => Ok(*solo),
        ([primo, ..], Some(Quale::Prima)) => Ok(*primo),
        ([_, secondo, ..], Some(Quale::Seconda)) => Ok(*secondo),
        _ => {
            let quale = match campo {
                Campo::Inizio => "di inizio",
                Campo::Fine => "di fine",
            };
            Err(Rifiuto {
                testo: format!(
                    "L'ora {quale} c'è stata due volte in questa registrazione. Scegli quale."
                ),
                chiedi: Some(campo),
            })
        }
    }
}

impl Notte {
    /// I marcatori dentro la notte: fuori (indice rovinato) non hanno dove portare.
    fn marcatori_dentro(&self) -> impl Iterator<Item = i64> + '_ {
        let dentro = |ms: &i64| (self.da_ms..self.a_ms).contains(ms);
        self.marcatori.iter().copied().filter(dentro)
    }

    /// Il fuso scritto nel manifest: quello della sessione, altrimenti quello del computer.
    fn fuso_esportato(&self) -> Result<String, String> {
        self.nome_fuso
            .as_deref()
            .or_else(|| self.fuso.iana_name())
            .map(String::from)
            .ok_or_else(|| {
                "Il fuso orario del computer non ha un nome: non posso esportare.".into()
            })
    }

    /// `AAAA-MM-GG_HHMMSS_EMG_export`, dall'ora locale dell'inizio con lo scarto; con il nome
    /// del sensore, `..._EMG_<sensore>_export`.
    fn nome_pacchetto(&self, scarto_ns: i64) -> String {
        let inizio = self.punti.first().map_or(0, |p| p.ms) + scarto_ns / 1_000_000;
        let quando = locale(&self.fuso, inizio).strftime("%Y-%m-%d_%H%M%S");
        match per_file(self.sensore.as_deref().unwrap_or_default()) {
            sensore if sensore.is_empty() => format!("{quando}_EMG_export"),
            sensore => format!("{quando}_EMG_{sensore}_export"),
        }
    }

    /// Ciò che va in `events.csv`: difetti, segnaposti non cancellati, marcatori e note.
    fn eventi(&self) -> Result<Vec<esportazione::Evento>, String> {
        if let Some(motivo) = self.annotazioni.guasto().or(self.attivita_guasto) {
            return Err(format!(
                "{motivo} Per esportare togli la spunta ad attività, difetti e note."
            ));
        }
        let ns = |ms: i64| ms.saturating_mul(1_000_000);
        let evento = |inizio_ns, tipo, fine_ns, valore: &str| esportazione::Evento {
            inizio_ns,
            tipo,
            fine_ns,
            valore: valore.into(),
        };
        let difetti = self.difetti.iter().map(|d| {
            let nome = nome_difetto(d.tipo);
            evento(ns(d.da_ms), "difetto", Some(ns(d.a_ms)), nome)
        });
        let (viste, _) = self.attivita();
        // In `type` va il tipo: Sleep Guardian mostra quello e la durata, non il testo.
        let attivita = viste.iter().map(|v| {
            // I decimali hanno il punto; le virgole che separano diventano poi ";".
            let punto = |numero: String| numero.replace(',', ".");
            let testo = format!(
                "{}, +{} mV, forza {}",
                punto(breve(v.a_ms - v.da_ms)),
                v.picco_mv,
                punto(decimale(v.forza)),
            );
            let tipo = attivita::tipo(v.a_ms - v.da_ms).nome();
            evento(ns(v.da_ms), tipo, Some(ns(v.a_ms)), &testo)
        });
        let marcatori = self
            .marcatori_dentro()
            .map(|ms| evento(ns(ms), "marcatore", None, PULSANTE));
        let note = self
            .annotazioni
            .manuali()
            .map(|r| evento(r.inizio_ns, "nota", r.fine_ns, &r.testo));
        let tutti = difetti.chain(attivita).chain(marcatori).chain(note);
        Ok(tutti.collect())
    }

    /// Gli istanti della notte, al secondo, in cui l'orologio segna `testo`: da quello del
    /// primo campione a quello dopo la fine. Se non ce n'è nessuno, perché.
    fn istanti(&self, testo: &str) -> Result<Vec<i64>, String> {
        let ora = orario(testo)?;
        let da = self.da_ms - self.da_ms.rem_euclid(1000);
        let a = self.a_ms + (-self.a_ms).rem_euclid(1000);
        let dentro = |t: &i64| (da..=a).contains(t);
        let (mut trovati, mut saltata) = (Vec::new(), false);
        let mut data = locale(&self.fuso, da).date();
        let ultima = locale(&self.fuso, a).date();
        while data <= ultima {
            let possibili = self.fuso.to_ambiguous_timestamp(data.to_datetime(ora));
            let saltato = matches!(possibili.offset(), AmbiguousOffset::Gap { .. });
            let ms = |t: Result<Timestamp, jiff::Error>| t.ok().map(Timestamp::as_millisecond);
            let prima = ms(possibili.earlier());
            let dopo = ms(possibili.later()).filter(|&t| Some(t) != prima);
            let istanti = prima.into_iter().chain(dopo).filter(dentro);
            if saltato {
                // Un'ora saltata dà i due istanti attorno al salto.
                saltata |= istanti.count() > 0;
            } else {
                trovati.extend(istanti);
            }
            let Ok(domani) = data.tomorrow() else {
                break;
            };
            data = domani;
        }
        if !trovati.is_empty() {
            Ok(trovati)
        } else if saltata {
            Err(
                "Quest'ora non esiste: quella notte l'orologio è andato avanti per l'ora legale."
                    .into(),
            )
        } else {
            Err("L'ora non è nella notte registrata.".into())
        }
    }

    /// Inizio e fine in ms. Un'ora lasciata com'era nella nota `id` resta la stessa.
    fn ore(
        &self,
        id: Option<u64>,
        inizio: &str,
        fine: &str,
        quale_inizio: Option<Quale>,
        quale_fine: Option<Quale>,
    ) -> Result<(i64, Option<i64>), Rifiuto> {
        let prima = id.map(|id| self.annotazioni.nota(id)).transpose()?;
        let uguale = |t: &i64, testo: &str| hms(&self.fuso, *t) == testo;
        let tenuto = prima.map(|r| ms(r.inizio_ns)).filter(|t| uguale(t, inizio));
        let da = match tenuto {
            Some(t) => t,
            None => {
                let mut trovati = self.istanti(inizio)?;
                // Il secondo dopo l'ultimo campione vale solo come fine.
                trovati.retain(|&t| t < self.a_ms);
                if trovati.is_empty() {
                    return Err("L'ora non è nella notte registrata.".into());
                }
                scegli(&trovati, quale_inizio, Campo::Inizio)?.max(self.da_ms)
            }
        };
        if fine.is_empty() {
            return Ok((da, None));
        }
        let tenuta = prima.and_then(|r| r.fine_ns).map(ms);
        if let Some(a) = tenuta.filter(|a| *a > da && uguale(a, fine)) {
            return Ok((da, Some(a)));
        }
        let trovati = self.istanti(fine)?;
        let stesso = trovati
            .iter()
            .any(|t| t.div_euclid(1000) == da.div_euclid(1000));
        let dopo: Vec<i64> = trovati.into_iter().filter(|&t| t > da).collect();
        if dopo.is_empty() {
            return Err(if stesso {
                "La fine è uguale all'inizio: lasciala vuota per un istante."
            } else {
                "La fine viene prima dell'inizio: controlla le ore."
            }
            .into());
        }
        Ok((da, Some(scegli(&dopo, quale_fine, Campo::Fine)?)))
    }

    /// Le attività: quelle da mostrare e quelle cancellate.
    fn attivita(&self) -> (Vec<Attivita>, Vec<Attivita>) {
        let cancellati = fusi(&self.cancellati);
        let (soglia, durata) = (attivita::SOGLIA_MV, attivita::DURATA_MS);
        attivita::trova(&self.punti, &self.fondo, soglia, durata)
            .into_iter()
            .partition(|a| !coperta(&cancellati, a))
    }

    fn segnaposti(&self, da: i64, a: i64) -> Segnaposti {
        let (viste, cancellate) = self.attivita();
        let in_vista = |v: &Attivita| v.da_ms < a && v.a_ms > da;
        let fascia = |n: String, v: &Attivita| Segnaposto {
            n,
            da_ms: v.da_ms,
            a_ms: v.a_ms,
            tipo: attivita::tipo(v.a_ms - v.da_ms).nome(),
            inizio: hms(&self.fuso, v.da_ms),
            durata: breve(v.a_ms - v.da_ms),
            dettaglio: dettaglio(v),
        };
        let fasce = viste
            .iter()
            .enumerate()
            .filter(|(_, v)| in_vista(v))
            .map(|(i, v)| fascia(format!("S{}", i + 1), v))
            .collect();
        let cancellate = cancellate
            .iter()
            .filter(|v| in_vista(v))
            .map(|v| fascia("-".into(), v))
            .collect();
        Segnaposti {
            soglia_mv: attivita::SOGLIA_MV,
            quanti: viste.len(),
            fasce,
            cancellate,
            cancellabili: self.attivita_guasto.is_none(),
        }
    }

    fn riga_segnaposto(&self, n: String, v: &Attivita, stato: &'static str) -> Voce {
        let tipo = attivita::tipo(v.a_ms - v.da_ms).nome();
        Voce {
            genere: Genere::Segnaposto,
            famiglia: Famiglia::Rilevati,
            voce: maiuscola(tipo),
            n,
            inizio: hms(&self.fuso, v.da_ms),
            inizio_ms: v.da_ms,
            fine: hms(&self.fuso, v.a_ms),
            durata: breve(v.a_ms - v.da_ms),
            dettaglio: dettaglio(v),
            stato,
            id: None,
            tratto: Some((v.da_ms, v.a_ms)),
            fine_ms: None,
            tipo: Some(tipo),
        }
    }

    /// Scrive questi cancellati. Se non riesce non cambia nulla.
    fn scrivi_attivita(&mut self, cancellati: Vec<(i64, i64)>) -> Result<(), String> {
        if let Some(motivo) = self.attivita_guasto {
            return Err(motivo.into());
        }
        self.scritto = sessione::scrivi_attivita(&self.cartella, &self.scritto, &cancellati)?;
        self.cancellati = cancellati;
        Ok(())
    }

    fn segni(&self, da: i64, a: i64) -> Vec<Segno> {
        let in_vista = |n: &Nota| match n.fine_ms {
            Some(fine) => n.inizio_ms < a && fine > da,
            None => (da..a).contains(&n.inizio_ms),
        };
        let note = self.note().note.into_iter().filter(in_vista);
        note.map(|n| Segno {
            n: n.n,
            da_ms: n.inizio_ms,
            a_ms: n.fine_ms,
            nome: None,
            famiglia: Famiglia::Tuoi,
        })
        .collect()
    }

    fn segni_difetti(&self, da: i64, a: i64) -> Vec<Segno> {
        let numerati = self.difetti.iter().enumerate();
        numerati
            .filter(|(_, d)| d.da_ms < a && d.a_ms > da)
            .map(|(i, d)| Segno {
                n: format!("D{}", i + 1),
                da_ms: d.da_ms,
                a_ms: Some(d.a_ms),
                nome: Some(nome_difetto(d.tipo)),
                famiglia: famiglia(d.tipo),
            })
            .collect()
    }

    fn voci(&self) -> Voci {
        let Note { note, guasto } = self.note();
        let note = note.into_iter().map(|n| Voce {
            genere: Genere::Nota,
            famiglia: Famiglia::Tuoi,
            voce: "Nota".into(),
            n: n.n,
            inizio: n.inizio,
            inizio_ms: n.inizio_ms,
            durata: n
                .fine_ms
                .map_or("-".into(), |fine| lunga(fine - n.inizio_ms)),
            fine: n.fine,
            dettaglio: n.testo,
            stato: "A mano",
            id: Some(n.id),
            tratto: None,
            fine_ms: None,
            tipo: None,
        });
        let marcatori = self.marcatori_dentro().enumerate();
        let marcatori = marcatori.map(|(i, ms)| Voce {
            genere: Genere::Marcatore,
            famiglia: Famiglia::Tuoi,
            voce: "Marcatore".into(),
            n: format!("M{}", i + 1),
            inizio: hms(&self.fuso, ms),
            inizio_ms: ms,
            fine: String::new(),
            durata: "-".into(),
            dettaglio: PULSANTE.into(),
            stato: "Marcatore",
            id: None,
            tratto: None,
            fine_ms: None,
            tipo: None,
        });
        let mut voci = Vec::new();
        let (viste, cancellate) = self.attivita();
        // I primi di ogni tipo: così ogni filtro ha le sue righe, e insieme restano i primi.
        let mut tipi = [0; 3];
        voci.extend(viste.iter().enumerate().filter_map(|(i, v)| {
            let quanti = &mut tipi[attivita::tipo(v.a_ms - v.da_ms) as usize];
            *quanti += 1;
            (*quanti <= RIGHE).then(|| self.riga_segnaposto(format!("S{}", i + 1), v, "Automatico"))
        }));
        let riepilogo = format!(
            "{} ({}, {}, {})",
            viste.len(),
            quanti(tipi[0], "punta", "punte"),
            quanti(tipi[1], "breve", "brevi"),
            quanti(tipi[2], "lunga", "lunghe"),
        );
        let prime = cancellate.iter().take(RIGHE);
        voci.extend(prime.map(|v| self.riga_segnaposto("-".into(), v, "Cancellato")));
        voci.extend(note.chain(marcatori));
        let difetti = self.difetti.iter().enumerate().map(|(i, d)| {
            let lungo = lunga(d.a_ms - d.da_ms);
            // I campioni persi sono le interruzioni del grafico.
            let (voce, dettaglio) = match d.tipo {
                Tipo::Persi => ("Interruzione", format!("{lungo} di campioni persi")),
                tipo => (nome_difetto(tipo), lungo.clone()),
            };
            Voce {
                genere: Genere::Difetto,
                famiglia: famiglia(d.tipo),
                voce: voce.into(),
                n: format!("D{}", i + 1),
                inizio: hms(&self.fuso, d.da_ms),
                inizio_ms: d.da_ms,
                fine: hms(&self.fuso, d.a_ms),
                durata: lungo,
                dettaglio,
                stato: "Sistema",
                id: None,
                tratto: None,
                fine_ms: Some(d.a_ms),
                tipo: None,
            }
        });
        voci.extend(difetti);
        // Alla stessa ora mostrata resta l'ordine S, N, M, D.
        voci.sort_by_key(|v| v.inizio_ms.div_euclid(1000));
        let istanti = viste
            .iter()
            .map(|v| (v.da_ms, attivita::tipo(v.a_ms - v.da_ms).nome()))
            .collect();
        Voci {
            voci,
            istanti,
            segnaposti: viste.len(),
            tipi,
            riepilogo,
            cancellati: cancellate.len(),
            attivita_guasto: self.attivita_guasto,
            guasto,
        }
    }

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
        let Letta {
            sessione,
            unite,
            scarto,
            attivita,
            sensore,
            testo,
        } = letta;
        let mut campioni: Vec<(i64, usize, Campione)> = Vec::new();
        let mut marcatori = Vec::new();
        let mut persi = Vec::new();
        let mut wifi = Vec::new();
        // Gli istanti in cui il riposo ricomincia: ogni accensione e ogni `wifi_spento`.
        let mut stacchi = Vec::new();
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
            persi.extend(segnale_perso(unita, inizio));
            wifi.extend(wifi_acceso(unita, inizio));
            stacchi.push(inizio);
            stacchi.extend(
                unita
                    .eventi
                    .iter()
                    .filter(|e| e.tipo == "wifi_spento")
                    .filter_map(|e| Some(inizio + scarto_ms(&unita.campioni, e.campione)?)),
            );
            marcatori.extend(
                unita
                    .eventi
                    .iter()
                    .filter(|e| e.tipo == "marcatore")
                    .filter_map(|e| Some(inizio + scarto_ms(&unita.campioni, e.campione)?)),
            );
        }
        // Ancora in ordine di accensione: di ognuna il primo e l'ultimo istante.
        let mut intervalli: Vec<(i64, i64)> = campioni
            .chunk_by(|a, b| a.1 == b.1)
            .filter_map(|c| Some((c.first()?.0, c.last()?.0)))
            .collect();
        intervalli.sort_unstable();
        let sovrapposte = intervalli.windows(2).any(|due| due[1].0 <= due[0].1);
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
        let difetti = difetti::con_eventi(difetti::trova(&punti, &buchi), &persi, &wifi);
        let cartella_nome = cartella.file_name().unwrap_or_default();
        let dati = Dati {
            inizio: sessione.inizio_ms().map_or("-".into(), |ms| hms(&fuso, ms)),
            origine: origine(&sessione),
            fuso: match riconosciuto(&sessione.fuso) {
                Some(_) => sessione.fuso.clone(),
                None => format!(
                    "{} (non riconosciuto: orari nel fuso del computer)",
                    sessione.fuso
                ),
            },
            originali: sessione.originali.iter().map(|o| o.nome.clone()).collect(),
            cartella: cartella_nome.to_string_lossy().into(),
            difetti: difetti.len(),
            non_usabile: lunga(non_usabile(&difetti)),
        };
        let buoni = difetti::buoni(&punti, &difetti);
        stacchi.sort_unstable();
        let fondo = attivita::riposo(&punti, &difetti, &stacchi);
        let attivita_guasto = attivita.as_ref().err().copied();
        Ok(Self {
            senza_riposo: fondo.iter().all(Option::is_none),
            fondo,
            cancellati: attivita.unwrap_or_default(),
            attivita_guasto,
            scritto: testo,
            difetti,
            buoni,
            dati,
            da_ms,
            a_ms,
            sovrapposte,
            annotazioni: Annotazioni::leggi(&cartella),
            scarto,
            sensore,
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

/// Il tratto col Wi-Fi acceso: dall'inizio dell'accensione al suo primo `wifi_spento`. Senza
/// l'evento, o se cade oltre i campioni letti, non si esclude nulla.
fn wifi_acceso(unita: &logger::Accensione, inizio: i64) -> Option<(i64, i64)> {
    let ultimo = unita.campioni.last()?.campione;
    let spento = unita
        .eventi
        .iter()
        .find(|e| e.tipo == "wifi_spento" && e.campione <= ultimo)?;
    let a = inizio + scarto_ms(&unita.campioni, spento.campione)?;
    (a > inizio).then_some((inizio, a))
}

/// I tratti da `segnale_perso` a `segnale_ok` di un'accensione che comincia alle `inizio`;
/// senza `segnale_ok` arrivano alla fine. Il margine è quello degli staccati visti dai mV e
/// non esce dall'accensione.
fn segnale_perso(unita: &logger::Accensione, inizio: i64) -> Vec<(i64, i64)> {
    let fine = inizio + logger::durata_ms(&unita.campioni);
    let (mut tratti, mut aperto) = (Vec::new(), None);
    for e in &unita.eventi {
        let ms = || Some((inizio + scarto_ms(&unita.campioni, e.campione)?).clamp(inizio, fine));
        match e.tipo.as_str() {
            "segnale_perso" => aperto = aperto.or_else(ms),
            "segnale_ok" => tratti.extend(aperto.take().zip(ms())),
            _ => {}
        }
    }
    tratti.extend(aperto.map(|da| (da, fine)));
    // Un evento fuori dai campioni letti non ne toglie nessuno.
    tratti.retain(|&(da, a)| a > da);
    let margine = difetti::MARGINE_STACCATI_MS;
    let allargato = |(da, a): (i64, i64)| ((da - margine).max(inizio), (a + margine).min(fine));
    tratti.into_iter().map(allargato).collect()
}

/// Titolo, ora di inizio e durata, come dopo l'importazione.
fn aperta(sessione: &Sessione, fuso: &TimeZone, fine: Option<i64>) -> Option<Aperta> {
    let inizio = sessione.inizio_ms()?;
    let z = locale(fuso, inizio);
    Some(Aperta {
        titolo: titolo(&z),
        inizio: z.strftime("%H:%M").to_string(),
        durata: fine.map_or("-".into(), |fine| durata(fine - inizio)),
        apertura: 0,
    })
}

impl Consultazione {
    /// Il fuso del computer arriva da fuori: i test non dipendono da lui.
    pub fn new(fuso: TimeZone) -> Self {
        Self {
            fuso,
            notte: None,
            aperture: 0,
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
                    apertura: 0,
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
        let mut notte = Notte::new(cartella.join(nome), letta, fuso)?;
        self.aperture += 1;
        notte.aperta.apertura = self.aperture;
        self.notte = Some(notte);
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

    /// La cartella della sessione aperta, da mostrare nel Finder.
    pub fn cartella_sessione(&self) -> Result<PathBuf, String> {
        let notte = self.notte.as_ref().ok_or("Nessuna sessione aperta.")?;
        Some(notte.cartella.clone())
            .filter(|c| c.is_dir())
            .ok_or_else(|| "La cartella della sessione non c'è più.".into())
    }

    pub fn voci(&self) -> Result<Voci, String> {
        let notte = self.notte.as_ref().ok_or("Nessuna sessione aperta.")?;
        Ok(notte.voci())
    }

    pub fn dati(&self) -> Result<Dati, String> {
        let notte = self.notte.as_ref().ok_or("Nessuna sessione aperta.")?;
        Ok(notte.dati.clone())
    }

    pub fn note(&self) -> Result<Note, String> {
        let notte = self.notte.as_ref().ok_or("Nessuna sessione aperta.")?;
        Ok(notte.note())
    }

    /// Crea (`id` è `None`) o modifica una nota. Le ore sono `hh:mm:ss` nel fuso della
    /// sessione; `quale_*` risponde a un rifiuto con `chiedi`.
    pub fn salva_nota(
        &mut self,
        id: Option<u64>,
        inizio: &str,
        fine: &str,
        testo: &str,
        quale_inizio: Option<Quale>,
        quale_fine: Option<Quale>,
    ) -> Result<Voci, Rifiuto> {
        let notte = self.notte.as_mut().ok_or("Nessuna sessione aperta.")?;
        if let Some(motivo) = notte.annotazioni.guasto() {
            return Err(motivo.into());
        }
        let testo = testo_nota(testo)?;
        let (inizio, fine) = (completa(inizio), completa(fine));
        let (da, a) = notte.ore(id, &inizio, &fine, quale_inizio, quale_fine)?;
        let ns = |ms: i64| ms.saturating_mul(1_000_000);
        notte.annotazioni.salva(id, ns(da), a.map(ns), testo)?;
        Ok(notte.voci())
    }

    pub fn rimuovi_nota(&mut self, id: u64) -> Result<Voci, String> {
        let notte = self.notte.as_mut().ok_or("Nessuna sessione aperta.")?;
        notte.annotazioni.rimuovi(id)?;
        Ok(notte.voci())
    }

    /// Cancella il segnaposto di quell'intervallo.
    pub fn cancella(&mut self, tratto: (i64, i64)) -> Result<Voci, String> {
        let notte = self.notte.as_mut().ok_or("Nessuna sessione aperta.")?;
        let viste = notte.attivita().0;
        if !viste.iter().any(|v| (v.da_ms, v.a_ms) == tratto) {
            return Err("Questo segnaposto non c'è più.".into());
        }
        let mut cancellati = notte.cancellati.clone();
        cancellati.push(tratto);
        notte.scrivi_attivita(cancellati)?;
        Ok(notte.voci())
    }

    /// Toglie dai cancellati il solo intervallo di quel segnaposto: un tratto più lungo si spezza.
    pub fn ripristina(&mut self, tratto: (i64, i64)) -> Result<Voci, String> {
        let notte = self.notte.as_mut().ok_or("Nessuna sessione aperta.")?;
        let cancellate = notte.attivita().1;
        if !cancellate.iter().any(|v| (v.da_ms, v.a_ms) == tratto) {
            return Err("Questo segnaposto non è tra i cancellati.".into());
        }
        let cancellati = notte.cancellati.iter();
        // Di ogni tratto resta ciò che sta prima e ciò che sta dopo, se non è vuoto.
        let resti = cancellati
            .flat_map(|&(da, a)| [(da, a.min(tratto.0)), (da.max(tratto.1), a)])
            .filter(|(da, a)| da < a)
            .collect();
        notte.scrivi_attivita(resti)?;
        Ok(notte.voci())
    }

    /// Il campione più vicino a `ms`; in un buco o fuori dalla registrazione non ce n'è.
    pub fn valore(&self, ms: i64) -> Result<Option<Valore>, String> {
        let notte = self.notte.as_ref().ok_or("Nessuna sessione aperta.")?;
        let punti = &notte.punti;
        let dopo = punti.partition_point(|p| p.ms < ms);
        let vicino = [dopo.checked_sub(1), Some(dopo)]
            .into_iter()
            .flatten()
            .filter_map(|i| Some((i, punti.get(i)?)))
            .min_by_key(|(_, p)| p.ms.abs_diff(ms));
        let buco = notte.buchi.iter().any(|&(da, a)| (da..a).contains(&ms));
        let prima = punti.first().is_some_and(|p| ms < p.ms);
        Ok(vicino
            .filter(|(_, p)| !buco && !prima && p.ms.abs_diff(ms) < PERIODO_MS as u64)
            .map(|(i, p)| Valore {
                mv: p.mv,
                sopra: notte.fondo[i].map(|r| p.mv - r),
            }))
    }

    /// `cartella` è quella in cui si salverebbe.
    pub fn finestra_esporta(&self, cartella: &Path) -> Result<FinestraEsporta, String> {
        let notte = self.notte.as_ref().ok_or("Nessuna sessione aperta.")?;
        let voci = notte.voci();
        let numero = |genere| voci.voci.iter().filter(|v| v.genere == genere).count();
        let conteggi = [
            quanti(
                voci.segnaposti,
                "segnaposto di attività",
                "segnaposti di attività",
            ),
            quanti(notte.difetti.len(), "difetto", "difetti"),
            quanti(numero(Genere::Marcatore), "marcatore", "marcatori"),
            quanti(numero(Genere::Nota), "nota", "note"),
        ];
        let scarto_ns = notte.scarto.unwrap_or(0);
        let nome = esportazione::nome_libero(cartella, &notte.nome_pacchetto(scarto_ns));
        let fuso = match notte.nome_fuso {
            Some(_) => None,
            None => Some(format!(
                "Il fuso orario della sessione non è riconosciuto: esporto con quello del computer, {}.",
                notte.fuso_esportato()?
            )),
        };
        Ok(FinestraEsporta {
            voci: conteggi.join(", ") + ".",
            scarto: testo_scarto(scarto_ns / 1_000_000_000),
            nome,
            fuso,
            senza_eventi: notte.eventi().err(),
            blocco: notte
                .scarto
                .err()
                .or(notte.sensore.as_ref().err().copied())
                .or(notte.sovrapposte.then_some(esportazione::SOVRAPPOSTI)),
        })
    }

    pub fn scarto(&self) -> Result<Shift, String> {
        let notte = self.notte.as_ref().ok_or("Nessuna sessione aperta.")?;
        let ns = notte.scarto.unwrap_or(0);
        let ora = |i: Option<&Punto>, dopo| hms(&notte.fuso, i.map_or(0, |p| p.ms) + dopo);
        let spostato = ns / 1_000_000;
        Ok(Shift {
            secondi: ns / 1_000_000_000,
            testo: testo_scarto(ns / 1_000_000_000),
            inizio: ora(notte.punti.first(), spostato),
            fine: ora(notte.punti.last(), PERIODO_MS + spostato),
            inizio_originale: ora(notte.punti.first(), 0),
            fine_originale: ora(notte.punti.last(), PERIODO_MS),
            guasto: notte.scarto.err(),
        })
    }

    /// Ricorda lo scarto di questa notte; zero lo toglie.
    pub fn salva_scarto(&mut self, secondi: i64) -> Result<(), String> {
        let notte = self.notte.as_mut().ok_or("Nessuna sessione aperta.")?;
        notte.scritto = sessione::scrivi_scarto(&notte.cartella, &notte.scritto, secondi)?;
        notte.scarto = Ok(secondi * 1_000_000_000);
        Ok(())
    }

    pub fn sensore(&self) -> Result<Sensore, String> {
        let notte = self.notte.as_ref().ok_or("Nessuna sessione aperta.")?;
        Ok(Sensore {
            nome: notte.sensore.clone().unwrap_or_default(),
            usati: notte
                .cartella
                .parent()
                .map_or(Vec::new(), sessione::sensori),
            guasto: notte.sensore.as_ref().err().copied(),
        })
    }

    /// Ricorda il nome del sensore di questa notte; vuoto lo toglie.
    pub fn salva_sensore(&mut self, nome: &str) -> Result<(), String> {
        let notte = self.notte.as_mut().ok_or("Nessuna sessione aperta.")?;
        notte.scritto = sessione::scrivi_sensore(&notte.cartella, &notte.scritto, nome)?;
        notte.sensore = Ok(nome.trim().into());
        Ok(())
    }

    /// Il pacchetto per Sleep Guardian, pronto da scrivere.
    pub fn pacchetto(&self, scelte: Scelte) -> Result<Pacchetto, String> {
        let notte = self.notte.as_ref().ok_or("Nessuna sessione aperta.")?;
        let scarto_ns = notte.scarto?;
        let sensore = notte.sensore.as_deref().map_err(|e| *e)?;
        if notte.sovrapposte {
            return Err(esportazione::SOVRAPPOSTI.into());
        }
        let id = notte.cartella.file_name().unwrap_or_default();
        let fuso = notte.fuso_esportato()?;
        let contenuto = Contenuto {
            eventi: scelte.eventi.then(|| notte.eventi()).transpose()?,
            media: scelte
                .media
                .map(|s| (s, medie(&notte.punti, &notte.buoni, mezza(s)))),
            id: &id.to_string_lossy(),
            fuso: &fuso,
            sensore,
            punti: &notte.punti,
            scarto_ns,
        };
        esportazione::pacchetto(contenuto, notte.nome_pacchetto(scarto_ns))
    }

    /// La curva della media mobile dei punti `[primo, dopo)`, della finestra `da..a`.
    #[allow(clippy::too_many_arguments)]
    fn curva_media(
        notte: &Notte,
        primo: usize,
        dopo: usize,
        da: i64,
        a: i64,
        colonne: i64,
        secondi: u32,
    ) -> Vec<Vec<[f64; 3]>> {
        let mezza = mezza(secondi);
        // Contano anche i campioni appena fuori dalla vista.
        let largo = notte.punti.partition_point(|p| p.ms < da - mezza);
        let oltre = notte.punti.partition_point(|p| p.ms < a + mezza);
        let medie = medie(
            &notte.punti[largo..oltre],
            &notte.buoni[largo..oltre],
            mezza,
        );
        // Cresce a ogni campione senza media: sommato al tratto spezza la linea.
        let mut vuoti = 0;
        let valori = notte.punti[primo..dopo].iter().zip(&medie[primo - largo..]);
        let valori = valori.filter_map(|(p, m)| match m {
            Some(m) => Some((p.ms, p.tratto + vuoti, *m)),
            None => {
                vuoti += 1;
                None
            }
        });
        curva(valori, da, a, colonne)
    }

    /// `finestra` sono gli estremi chiesti, in qualsiasi ordine (`None`: la notte intera).
    /// Ciò che si disegna resta dentro la notte e dura almeno 10 secondi.
    pub fn grafico(&self, finestra: Option<(i64, i64)>, colonne: usize) -> Result<Grafico, String> {
        self.grafico_con_media(finestra, colonne, None)
    }

    /// Come [`Self::grafico`], con la media mobile di `media` secondi.
    pub fn grafico_con_media(
        &self,
        finestra: Option<(i64, i64)>,
        colonne: usize,
        media: Option<u32>,
    ) -> Result<Grafico, String> {
        let notte = self.notte.as_ref().ok_or("Nessuna sessione aperta.")?;
        let (inizio, fine) = (notte.da_ms, notte.a_ms);
        let tutta = fine - inizio;
        let (da, larga) = finestra.map_or((inizio, tutta), |(uno, altro)| {
            let larga = uno.abs_diff(altro).max(MINIMA_MS).min(tutta as u64) as i64;
            (uno.min(altro).clamp(inizio, fine - larga), larga)
        });
        let a = da + larga;
        // L'80 per cento della vista, senza uscire dalla notte.
        let passo = larga * 4 / 5;
        let spostata = |da: i64| (da, da + larga);
        let primo = notte.punti.partition_point(|p| p.ms < da);
        let dopo = notte.punti.partition_point(|p| p.ms < a);
        let punti = &notte.punti[primo..dopo];
        // Una colonna per millisecondo: nessun campione si unisce a un altro.
        let colonne = if larga <= DETTAGLIO_MS {
            larga
        } else {
            colonne.clamp(100, 4000) as i64
        };
        let fuso = &notte.fuso;
        let ora = |ms| {
            let formato = if larga < tutta.min(SENZA_SECONDI_MS) {
                "%H:%M:%S"
            } else {
                "%H:%M"
            };
            locale(fuso, ms).strftime(formato).to_string()
        };
        let campioni = punti.iter().map(|p| (p.ms, p.tratto, f64::from(p.mv)));
        let tratti = curva(campioni, da, a, colonne);
        // Cresce a ogni campione senza riposo: sommato al tratto spezza la linea.
        let mut vuoti = 0;
        let fondo = punti.iter().zip(&notte.fondo[primo..dopo]);
        let fondo = fondo.filter_map(|(p, r)| match r {
            Some(r) => Some((p.ms, p.tratto + vuoti, f64::from(*r))),
            None => {
                vuoti += 1;
                None
            }
        });
        let riposo = curva(fondo, da, a, colonne);
        // I campioni difettosi non fanno scala, salvo quando in vista non ce ne sono altri.
        let buoni = &notte.buoni[primo..dopo];
        let tutti = !buoni.contains(&true);
        let valori = punti
            .iter()
            .zip(buoni)
            .filter(move |(_, &buono)| buono || tutti)
            .map(|(p, _)| i32::from(p.mv));
        Ok(Grafico {
            da_ms: da,
            a_ms: a,
            indietro: (da > inizio).then(|| spostata((da - passo).max(inizio))),
            avanti: (a < fine).then(|| spostata((da + passo).min(fine - larga))),
            notte_ms: tutta,
            vedi: format!("Stai vedendo: dalle {} alle {}.", ora(da), ora(a)),
            buchi: testo_buchi(&notte.buchi, da, a),
            interruzioni: buchi_in_vista(&notte.buchi, da, a)
                .map(|&(inizio, fine)| (inizio.max(da), fine.max(inizio + PERIODO_MS).min(a)))
                .collect(),
            fuso: notte.nome_fuso.clone(),
            tacche: tacche(fuso, da, a),
            scala: scala(valori.chain(riposo.iter().flatten().map(|p| p[1] as i32))),
            tratti,
            marcatori: notte
                .marcatori
                .iter()
                .copied()
                .filter(|&ms| ms >= da && ms < a)
                .collect(),
            note: notte.segni(da, a),
            difetti: notte.segni_difetti(da, a),
            segnaposti: notte.segnaposti(da, a),
            riposo,
            senza_riposo: notte.senza_riposo.then_some(SENZA_RIPOSO),
            media: media.map(|s| Self::curva_media(notte, primo, dopo, da, a, colonne, s)),
        })
    }
}
