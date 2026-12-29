//! Lettura dei CSV del logger versione 2. I file si leggono soltanto.

use std::collections::HashSet;
use std::io::BufRead;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Campione {
    pub campione: u32,
    pub tempo_ms: u32,
    pub mv: i16,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Evento {
    pub tipo: String,
    pub campione: u32,
    pub valore: String,
}

#[derive(Debug)]
pub struct FileLogger {
    pub nome: String,
    pub campioni: Vec<Campione>,
    pub eventi: Vec<Evento>,
    pub scartate: usize,
}

const COLONNE: &str = "campione,tempo_ms,mV";

pub fn leggi(nome: &str, input: &mut dyn BufRead) -> Result<FileLogger, String> {
    let mut file = FileLogger {
        nome: nome.into(),
        campioni: Vec::new(),
        eventi: Vec::new(),
        scartate: 0,
    };
    let senza_colonne = || format!("{nome}: manca l'intestazione {COLONNE}.");
    let mut colonne = false;
    let mut byte = Vec::new();
    // Una riga coi contatori indietro aspetta la successiva prima di essere giudicata.
    let mut sospetta = false;
    loop {
        byte.clear();
        let letti = input
            .read_until(b'\n', &mut byte)
            .map_err(|e| format!("{nome}: lettura non riuscita ({e})."))?;
        if letti == 0 {
            break;
        }
        // Senza a capo l'ultima riga è troncata: il valore può essere monco.
        let Some(Ok(riga)) = byte.strip_suffix(b"\n").map(std::str::from_utf8) else {
            file.scartate += 1;
            continue;
        };
        let riga = riga.trim_end_matches('\r');
        if let Some(resto) = riga.strip_prefix("# evento,") {
            match evento(resto) {
                Some(e) => file.eventi.push(e),
                None => file.scartate += 1,
            }
        } else if riga.starts_with('#') || riga.is_empty() {
        } else if !colonne {
            if riga != COLONNE {
                return Err(senza_colonne());
            }
            colonne = true;
        } else {
            let Some(c) = campione(riga) else {
                file.scartate += 1;
                continue;
            };
            let n = file.campioni.len();
            if n == 0 || segue(file.campioni[n - 1], c) {
                sospetta = false;
            } else if n == 1 || segue(file.campioni[n - 2], c) {
                // Era la riga precedente ad aver saltato in avanti.
                file.campioni.pop();
                file.scartate += 1;
                sospetta = false;
            } else {
                if sospetta {
                    return Err(format!(
                        "{nome}: i contatori tornano indietro a metà file (dopo il campione {}). \
                         File rifiutato per non perdere dati senza dirlo.",
                        file.campioni[n - 1].campione
                    ));
                }
                sospetta = true;
                file.scartate += 1;
                continue;
            }
            file.campioni.push(c);
        }
    }
    if !colonne {
        return Err(senza_colonne());
    }
    Ok(file)
}

/// `dopo` può stare dopo `prima` nella stessa accensione.
fn segue(prima: Campione, dopo: Campione) -> bool {
    dopo.campione > prima.campione && dopo.tempo_ms >= prima.tempo_ms
}

fn campione(riga: &str) -> Option<Campione> {
    let mut campi = riga.split(',');
    let letto = Campione {
        campione: campi.next()?.parse().ok()?,
        tempo_ms: campi.next()?.parse().ok()?,
        mv: campi.next()?.parse().ok()?,
    };
    campi.next().is_none().then_some(letto)
}

fn evento(resto: &str) -> Option<Evento> {
    let mut campi = resto.split(',');
    let letto = Evento {
        tipo: campi.next()?.into(),
        campione: campi.next()?.parse().ok()?,
        valore: campi.next()?.into(),
    };
    // I due valori che l'app usa devono essere numeri in scala.
    let valido = match letto.tipo.as_str() {
        "ora_mac" => ora(&letto).is_some(),
        "avvio" => causa(&letto).is_some(),
        _ => true,
    };
    (campi.next().is_none() && valido).then_some(letto)
}

/// Ora Unix in millisecondi; il limite evita conti fuori scala (circa l'anno 5000).
fn ora(e: &Evento) -> Option<i64> {
    let ms = e.valore.parse().ok()?;
    (0..100_000_000_000_000).contains(&ms).then_some(ms)
}

fn causa(e: &Evento) -> Option<u32> {
    e.valore.parse().ok()
}

/// I campioni di una sola accensione dell'ESP32, riuniti da uno o più file.
#[derive(Debug)]
pub struct Accensione {
    pub campioni: Vec<Campione>,
    pub eventi: Vec<Evento>,
    pub causa: Option<u32>,
    pub doppioni_identici: usize,
    pub doppioni_diversi: usize,
    pub intervallo_diversi: Option<(u32, u32)>,
    pub avvisi: Vec<String>,
}

pub fn ricomponi(file: &[&FileLogger]) -> Vec<Accensione> {
    let mut file = file.to_vec();
    // Il file scritto dopo: riparte da un campione più alto, a pari merito vale il nome.
    file.sort_by_key(|f| (avvio(f).map(|a| a.0), ordine(f)));
    vec![unisci(&file)]
}

/// Ordine dei nomi: la lunghezza prima, così EMG1000 viene dopo EMG999.
fn ordine(f: &FileLogger) -> (usize, &str) {
    (f.nome.len(), &f.nome)
}

/// Campione e causa dell'evento `avvio` con cui il logger apre il file.
fn avvio(f: &FileLogger) -> Option<(u32, u32)> {
    let e = f.eventi.iter().find(|e| e.tipo == "avvio")?;
    Some((e.campione, causa(e)?))
}

fn unisci(file: &[&FileLogger]) -> Accensione {
    let mut tutti: Vec<Campione> = file.iter().flat_map(|f| f.campioni.iter().copied()).collect();
    tutti.sort_by_key(|c| c.campione); // stabile: a pari indice resta l'ordine dei file
    let mut campioni: Vec<Campione> = Vec::with_capacity(tutti.len());
    let (mut identici, mut diversi, mut intervallo) = (0, 0, None);
    for c in tutti {
        match campioni.last_mut() {
            Some(prima) if prima.campione == c.campione => {
                if *prima == c {
                    identici += 1;
                } else {
                    diversi += 1;
                    let da = intervallo.map_or(c.campione, |i: (u32, u32)| i.0);
                    intervallo = Some((da, c.campione));
                    *prima = c;
                }
            }
            _ => campioni.push(c),
        }
    }

    let mut visti = HashSet::new();
    let mut eventi: Vec<Evento> = file
        .iter()
        .flat_map(|f| &f.eventi)
        .filter(|e| visti.insert(*e))
        .cloned()
        .collect();
    eventi.sort_by_key(|e| e.campione);

    let mut avvisi = Vec::new();
    for f in file.iter().filter(|f| f.scartate > 0) {
        avvisi.push(format!(
            "{}: {} righe illeggibili o tagliate a metà, scartate.",
            f.nome, f.scartate
        ));
    }
    if let Some((da, a)) = intervallo {
        avvisi.push(format!(
            "{diversi} campioni doppi hanno valori diversi (dal campione {da} al {a}): \
             vale il valore del file successivo."
        ));
    }
    Accensione {
        campioni,
        eventi,
        causa: file.iter().find_map(|f| avvio(f)).map(|a| a.1),
        doppioni_identici: identici,
        doppioni_diversi: diversi,
        intervallo_diversi: intervallo,
        avvisi,
    }
}
