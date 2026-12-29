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

pub fn leggi(nome: &str, input: &mut dyn BufRead) -> Result<FileLogger, String> {
    let mut file = FileLogger {
        nome: nome.into(),
        campioni: Vec::new(),
        eventi: Vec::new(),
        scartate: 0,
    };
    for riga in input.lines() {
        let riga = riga.map_err(|e| format!("{nome}: lettura non riuscita ({e})."))?;
        if let Some(resto) = riga.strip_prefix("# evento,") {
            file.eventi.extend(evento(resto));
        } else if !riga.starts_with('#') {
            file.campioni.extend(campione(&riga));
        }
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
    campi.next().is_none().then_some(letto)
}
