//! Lettura dei CSV del logger versione 2. I file si leggono soltanto.

use std::cmp::Reverse;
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
const PERIODO_MS: i64 = 10;
/// Il logger riscrive al massimo un blocco di 2048 byte: non più di tante righe.
const RIGHE_RISCRITTE: usize = 230;
/// Due volte il buffer del logger (4096 campioni).
pub const MARGINE_ORA: u32 = 2 * 4096;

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
    // Una riga coi contatori incoerenti aspetta la successiva prima di essere giudicata.
    let mut sospetta: Option<Campione> = None;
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
            file.scartate += usize::from(evento_rovinato(riga));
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
                sospetta = None;
            } else if n > 1 && segue(file.campioni[n - 2], c) {
                // Era la riga precedente ad aver saltato in avanti.
                file.campioni.pop();
                file.scartate += 1;
                sospetta = None;
            } else if let Some(s) = sospetta {
                if n > 1 || !segue(s, c) {
                    return Err(format!(
                        "{nome}: i contatori non sono coerenti a metà file (dopo il campione {}). \
                         File rifiutato per non perdere dati senza dirlo.",
                        file.campioni[n - 1].campione
                    ));
                }
                // Con una sola riga letta era lei quella sbagliata: la sospetta torna buona.
                file.campioni[0] = s;
                sospetta = None;
            } else {
                sospetta = Some(c);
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

/// Un commento con la forma di un evento (`# ...,tipo,campione,valore`) che non lo è.
fn evento_rovinato(riga: &str) -> bool {
    let campi: Vec<&str> = riga.split(',').collect();
    riga.starts_with("# ") && campi.len() == 4 && campi[2].parse::<u32>().is_ok()
}

fn evento(resto: &str) -> Option<Evento> {
    let mut campi = resto.split(',');
    let letto = Evento {
        tipo: campi.next()?.into(),
        campione: campi.next()?.parse().ok()?,
        valore: campi.next()?.into(),
    };
    // I tre valori che l'app usa devono essere numeri in scala.
    let valido = match letto.tipo.as_str() {
        "ora_mac" | "ora_ntp" => ora(&letto).is_some(),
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
    /// I nomi dei file uniti, nell'ordine in cui il logger li ha scritti.
    pub file: Vec<String>,
    pub campioni: Vec<Campione>,
    pub eventi: Vec<Evento>,
    pub causa: Option<u32>,
    /// Ora Unix del primo campione, se il logger ha ricevuto l'ora da internet o dal Mac.
    pub inizio_ms: Option<i64>,
    /// Inizio e scostamento vengono dall'ora da internet, non da quella del Mac.
    pub da_internet: bool,
    /// Di quanto l'ultima ora ricevuta si discosta dalla prima.
    pub scostamento_ms: Option<i64>,
    pub doppioni_identici: usize,
    pub doppioni_diversi: usize,
    pub intervallo_diversi: Option<(u32, u32)>,
    pub avvisi: Vec<String>,
}

/// Gruppi di indici dei file, uno per registrazione proposta. Decide comunque la persona.
pub fn proponi(file: &[FileLogger]) -> Vec<Vec<usize>> {
    let file: Vec<&FileLogger> = file.iter().collect();
    let gruppi = accensioni(&file);
    let mut per_nome: Vec<usize> = (0..file.len()).collect();
    per_nome.sort_by_key(|&i| ordine(file[i]));
    let mut registrazione = vec![None; gruppi.len()];
    let mut proposta: Vec<Vec<usize>> = Vec::new();
    let mut precedente = None;
    for i in per_nome {
        let Some(g) = gruppi.iter().position(|g| g.contains(&i)) else {
            continue;
        };
        let r = registrazione[g].unwrap_or_else(|| {
            // Causa 1 è l'accensione, senza `avvio` non si sa: meglio separare.
            match (avvio(file[gruppi[g][0]]), precedente) {
                (Some((_, causa)), Some(r)) if causa != 1 => r,
                _ => {
                    proposta.push(Vec::new());
                    proposta.len() - 1
                }
            }
        });
        registrazione[g] = Some(r);
        proposta[r].push(i);
        // Un file vuoto non è la notte a cui legare un riavvio.
        if !file[i].campioni.is_empty() {
            precedente = Some(r);
        }
    }
    proposta
}

pub fn ricomponi(file: &[&FileLogger]) -> Vec<Accensione> {
    let gruppi = accensioni(file);
    let mut accensioni: Vec<Accensione> = gruppi
        .iter()
        .map(|a| unisci(&a.iter().map(|&i| file[i]).collect::<Vec<_>>()))
        .collect();
    // Due accensioni da zero con la stessa causa, una l'inizio esatto dell'altra: non si
    // uniscono, ma la più corta sembra una copia a metà.
    for (i, g) in gruppi.iter().enumerate() {
        let partenza = avvio(file[g[0]]);
        let corta = &accensioni[i].campioni;
        let copia = partenza.is_some_and(|a| a.0 == 0)
            && !corta.is_empty()
            && gruppi.iter().zip(&accensioni).any(|(altro, a)| {
                avvio(file[altro[0]]) == partenza
                    && a.campioni.len() > corta.len()
                    && a.campioni.starts_with(corta)
            });
        if copia {
            accensioni[i].avvisi.push(format!(
                "{}: sembra la copia incompleta di un altro file, con gli stessi campioni \
                 dall'inizio ma meno. Da controllare.",
                file[g[0]].nome
            ));
        }
    }
    accensioni
}

/// Gli indici dei file di ogni accensione, nell'ordine in cui il logger li ha scritti.
/// Le accensioni sono in ordine del primo nome.
fn accensioni(file: &[&FileLogger]) -> Vec<Vec<usize>> {
    // Il file scritto dopo riparte da un campione più alto; a pari merito vale il nome.
    let mut scrittura: Vec<usize> = (0..file.len()).collect();
    scrittura.sort_by_key(|&i| (avvio(file[i]).map(|a| a.0), ordine(file[i])));
    let mut gruppi: Vec<Vec<usize>> = Vec::new();
    for i in scrittura {
        let f = file[i];
        let trovato = avvio(f).and_then(|(da, causa)| {
            gruppi
                .iter()
                .enumerate()
                .filter(|(_, g)| avvio(file[g[0]]).is_some_and(|a| a.1 == causa))
                // Causa e tempi non bastano: servono campioni ripetuti.
                .filter_map(|(n, g)| Some((n, prova(file, g, f)?)))
                // Errore nel primo blocco: anche il file nuovo riparte da zero, tutto uguale.
                .filter(|&(_, (_, diversi))| da > 0 || diversi == 0)
                // Più campioni identici, poi meno diversi.
                .min_by_key(|&(_, (uguali, diversi))| (Reverse(uguali), diversi))
                .map(|c| c.0)
        });
        match trovato {
            Some(g) => gruppi[g].push(i),
            None => gruppi.push(vec![i]),
        }
    }
    gruppi.sort_by_key(|g| g.iter().map(|&i| ordine(file[i])).min());
    gruppi
}

/// Se i campioni ripetuti provano che `f` continua l'accensione, quanti di quelli in comune
/// sono identici e quanti diversi. Pochi diversi sono un file rovinato, la maggioranza un'altra accensione.
fn prova(file: &[&FileLogger], gruppo: &[usize], f: &FileLogger) -> Option<(usize, usize)> {
    let gruppo = || gruppo.iter().map(|&j| &file[j].campioni);
    // La copia di un file è la stessa accensione, per quanto sia lunga.
    if !f.campioni.is_empty() && gruppo().any(|altri| *altri == f.campioni) {
        return Some((f.campioni.len(), 0));
    }
    let primo = gruppo()
        .filter_map(|a| a.first())
        .map(|c| c.campione)
        .min()?;
    let ultimo = gruppo()
        .filter_map(|a| a.last())
        .map(|c| c.campione)
        .max()?;
    let inizio = f.campioni.partition_point(|c| c.campione < primo);
    let (mut uguali, mut diversi) = (0, 0);
    for c in f.campioni[inizio..]
        .iter()
        .take_while(|c| c.campione <= ultimo)
    {
        let mut uguale = None;
        for altri in gruppo() {
            if let Ok(k) = altri.binary_search_by_key(&c.campione, |a| a.campione) {
                uguale = Some(uguale == Some(true) || altri[k] == *c);
            }
        }
        match uguale {
            Some(true) => uguali += 1,
            Some(false) => diversi += 1,
            None => {}
        }
        // Ci si ferma appena l'esito non può più cambiare.
        if uguali + diversi > RIGHE_RISCRITTE || diversi > RIGHE_RISCRITTE / 2 {
            return None;
        }
    }
    (uguali > 0 && diversi <= uguali).then_some((uguali, diversi))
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

pub fn unisci(file: &[&FileLogger]) -> Accensione {
    let mut tutti: Vec<Campione> = file
        .iter()
        .flat_map(|f| f.campioni.iter().copied())
        .collect();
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

    // Se c'è l'ora da internet, quella del Mac non si usa.
    let fonte = if eventi.iter().any(|e| e.tipo == "ora_ntp") {
        "ora_ntp"
    } else {
        "ora_mac"
    };

    let mut avvisi = Vec::new();
    for f in file {
        match f.scartate {
            0 => {}
            1 => avvisi.push(format!(
                "{}: 1 riga illeggibile o tagliata a metà, scartata.",
                f.nome
            )),
            n => avvisi.push(format!(
                "{}: {n} righe illeggibili o tagliate a metà, scartate.",
                f.nome
            )),
        }
        if f.campioni.is_empty() {
            avvisi.push(format!("{}: nessun campione.", f.nome));
        }
        if avvio(f).is_none() {
            avvisi.push(format!(
                "{}: manca un evento di avvio leggibile, trattato come un'accensione a sé.",
                f.nome
            ));
        }
    }
    // Il primo file è quello con cui l'accensione comincia: se riparte da un campione
    // maggiore di 0, quello che c'era prima non c'è o non è provato.
    if let Some(f) = file.first().filter(|f| avvio(f).is_some_and(|a| a.0 > 0)) {
        avvisi.push(format!(
            "{}: l'inizio di questa accensione manca, o non è stato unito perché nessun \
             campione ripetuto lo prova. Da controllare.",
            f.nome
        ));
    }
    if let Some((da, a)) = intervallo {
        avvisi.push(format!(
            "{diversi} campioni doppi hanno valori diversi (dal campione {da} al {a}): \
             vale il valore del file successivo."
        ));
    }
    if let Some((primo, ultimo)) = campioni.first().zip(campioni.last()) {
        let vicini = primo.campione.saturating_sub(MARGINE_ORA)
            ..=ultimo.campione.saturating_add(MARGINE_ORA);
        for e in eventi.iter().filter(|e| e.tipo == fonte) {
            if !vicini.contains(&e.campione) {
                avvisi.push(format!(
                    "{} è riferita al campione {}, lontano da quelli letti: l'ora di inizio va \
                     controllata.",
                    if fonte == "ora_ntp" {
                        "L'ora da internet"
                    } else {
                        "L'ora del Mac"
                    },
                    e.campione
                ));
            }
        }
    }
    // Ogni ora ricevuta dice quando è iniziata l'accensione: vale la prima per indice campione.
    let mut inizi = eventi
        .iter()
        .filter(|e| e.tipo == fonte)
        .filter_map(|e| inizio(&campioni, e.campione, ora(e)?));
    let primo_inizio = inizi.next();
    let scostamento = inizi.next_back().zip(primo_inizio).map(|(u, p)| u - p);

    Accensione {
        file: file.iter().map(|f| f.nome.clone()).collect(),
        inizio_ms: primo_inizio,
        da_internet: fonte == "ora_ntp",
        scostamento_ms: scostamento,
        campioni,
        eventi,
        causa: file.iter().find_map(|f| avvio(f)).map(|a| a.1),
        doppioni_identici: identici,
        doppioni_diversi: diversi,
        intervallo_diversi: intervallo,
        avvisi,
    }
}

/// Dal primo campione alla fine dell'ultimo.
pub fn durata_ms(campioni: &[Campione]) -> i64 {
    campioni.first().zip(campioni.last()).map_or(0, |(p, u)| {
        i64::from(u.tempo_ms) - i64::from(p.tempo_ms) + PERIODO_MS
    })
}

/// Ora del primo campione, sapendo che il campione `indice` è delle `ora_ms`.
fn inizio(campioni: &[Campione], indice: u32, ora_ms: i64) -> Option<i64> {
    Some(ora_ms - scarto_ms(campioni, indice)?)
}

/// Dal primo campione al campione `indice`. Se quello manca vale il successivo, altrimenti
/// l'ultimo, corretto di 10 ms per campione (ADR 0004).
pub fn scarto_ms(campioni: &[Campione], indice: u32) -> Option<i64> {
    let k = campioni.partition_point(|c| c.campione < indice);
    let usato = campioni.get(k).or(campioni.last())?;
    let primo = campioni.first()?;
    let mancanti = i64::from(usato.campione) - i64::from(indice);
    let dal_primo = i64::from(usato.tempo_ms) - i64::from(primo.tempo_ms);
    Some(dal_primo - mancanti * PERIODO_MS)
}
