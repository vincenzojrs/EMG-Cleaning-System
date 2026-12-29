//! Lettura dei CSV del logger versione 2. I file si leggono soltanto.

use std::io::BufRead;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Campione {
    pub campione: u32,
    pub tempo_ms: u32,
    pub mv: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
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
            match campione(riga) {
                Some(c) => file.campioni.push(c),
                None => file.scartate += 1,
            }
        }
    }
    if !colonne {
        return Err(senza_colonne());
    }
    Ok(file)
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
