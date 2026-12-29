//! Difetti del segnale, riposo che si sposta lentamente e valori corretti. Solo funzioni:
//! il file originale resta com'è e tutto si ricalcola a ogni apertura.

/// Da qui in su gli elettrodi sono staccati.
const STACCATI_MV: i16 = 2500;
/// Il distacco si allarga di tanto prima e dopo.
pub(crate) const MARGINE_STACCATI_MS: i64 = 1000;
/// Saturazione: fino a questo valore o da quello in su.
const SATURO_BASSO_MV: i16 = 5;
const SATURO_ALTO_MV: i16 = 3000;
/// Salto isolato: oltre tanto da entrambi i vicini, che tra loro differiscono meno di così.
const SALTO_MV: i32 = 200;
const VICINI_MV: i32 = 50;
const PERIODO_MS: i64 = 10;
/// Riposo: il 10° percentile dei campioni buoni in una finestra centrata, ogni secondo.
const FINESTRA_MS: i64 = 60_000;
const PASSO_MS: i64 = 1000;
const PERCENTILE: usize = 10;
/// Metà finestra: con meno campioni buoni il percentile non vale.
const BUONI_MINIMI: usize = 3000;

/// Un campione con la sua ora; `tratto` cambia a ogni buco.
#[derive(Debug, Clone, Copy)]
pub struct Punto {
    pub ms: i64,
    pub mv: i16,
    pub tratto: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tipo {
    Staccati,
    Saturazione,
    Salto,
    Persi,
}

/// Intervallo semiaperto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Difetto {
    pub tipo: Tipo,
    pub da_ms: i64,
    pub a_ms: i64,
}

/// Quali campioni stanno fuori dai difetti. I campioni persi non ne contengono.
pub(crate) fn buoni(punti: &[Punto], difetti: &[Difetto]) -> Vec<bool> {
    let mut buoni = vec![true; punti.len()];
    for d in difetti.iter().filter(|d| d.tipo != Tipo::Persi) {
        let primo = punti.partition_point(|p| p.ms < d.da_ms);
        let dopo = punti.partition_point(|p| p.ms < d.a_ms);
        buoni[primo..dopo].fill(false);
    }
    buoni
}

/// Lo stesso tipo sovrapposto o adiacente diventa uno solo.
fn uniti(mut difetti: Vec<Difetto>) -> Vec<Difetto> {
    difetti.sort_by_key(|d| (d.tipo, d.da_ms));
    difetti.dedup_by(|dopo, prima| {
        let stesso = dopo.tipo == prima.tipo && dopo.da_ms <= prima.a_ms;
        if stesso {
            prima.a_ms = prima.a_ms.max(dopo.a_ms);
        }
        stesso
    });
    difetti
}

/// I difetti in ordine di inizio. `punti` è in ordine di ora, `buchi` sono i tratti senza
/// campioni.
pub fn trova(punti: &[Punto], buchi: &[(i64, i64)]) -> Vec<Difetto> {
    // Un campione dura fino al successivo dello stesso tratto, altrimenti un periodo.
    let fine = |i: usize| {
        let p = punti[i];
        punti
            .get(i + 1)
            .filter(|q| q.tratto == p.tratto && q.ms > p.ms)
            .map_or(p.ms + PERIODO_MS, |q| q.ms)
    };
    // Il margine non esce dalla registrazione.
    let primo_ms = punti.first().map_or(0, |p| p.ms);
    let ultimo_ms = punti.len().checked_sub(1).map_or(0, fine);
    let mut trovati = Vec::new();
    for (i, p) in punti.iter().enumerate() {
        let mut segna = |tipo, margine: i64| {
            trovati.push(Difetto {
                tipo,
                da_ms: (p.ms - margine).max(primo_ms),
                a_ms: (fine(i) + margine).min(ultimo_ms),
            });
        };
        if p.mv >= STACCATI_MV {
            segna(Tipo::Staccati, MARGINE_STACCATI_MS);
        }
        if p.mv <= SATURO_BASSO_MV || p.mv >= SATURO_ALTO_MV {
            segna(Tipo::Saturazione, 0);
        }
    }
    let mut trovati = uniti(trovati);
    let fuori = buoni(punti, &trovati);
    for (i, tre) in punti.windows(3).enumerate() {
        let [prima, qui, dopo] = [tre[0], tre[1], tre[2]];
        let lontano = |a: Punto, b: Punto| (i32::from(a.mv) - i32::from(b.mv)).abs();
        if fuori[i + 1]
            && prima.tratto == qui.tratto
            && dopo.tratto == qui.tratto
            && lontano(qui, prima) > SALTO_MV
            && lontano(qui, dopo) > SALTO_MV
            && lontano(prima, dopo) < VICINI_MV
        {
            trovati.push(Difetto {
                tipo: Tipo::Salto,
                da_ms: qui.ms,
                a_ms: fine(i + 1),
            });
        }
    }
    trovati.extend(buchi.iter().map(|&(da_ms, a_ms)| Difetto {
        tipo: Tipo::Persi,
        da_ms,
        // Un indice saltato senza tempo perso vale un periodo.
        a_ms: if a_ms > da_ms {
            a_ms
        } else {
            da_ms + PERIODO_MS
        },
    }));
    let mut trovati = uniti(trovati);
    trovati.sort_by_key(|d| (d.da_ms, d.tipo));
    trovati
}

/// Aggiunge gli elettrodi staccati detti dal logger (`segnale_perso`), già con il margine.
pub fn con_persi(mut difetti: Vec<Difetto>, persi: &[(i64, i64)]) -> Vec<Difetto> {
    difetti.extend(persi.iter().map(|&(da_ms, a_ms)| Difetto {
        tipo: Tipo::Staccati,
        da_ms,
        a_ms,
    }));
    let mut difetti = uniti(difetti);
    difetti.sort_by_key(|d| (d.da_ms, d.tipo));
    difetti
}

/// Un valore ogni secondo dal primo campione; vuoto se nessuna finestra è valida.
pub struct Riposo {
    inizio_ms: i64,
    valori: Vec<i16>,
}

impl Riposo {
    pub fn a(&self, ms: i64) -> Option<i16> {
        let secondo = usize::try_from((ms - self.inizio_ms) / PASSO_MS).unwrap_or(0);
        self.valori.get(secondo).or(self.valori.last()).copied()
    }
}

/// Dove la finestra ha meno di metà dei campioni vale il riposo valido più vicino.
pub fn riposo(punti: &[Punto], difetti: &[Difetto]) -> Riposo {
    mobile(punti, difetti, FINESTRA_MS, PERCENTILE, BUONI_MINIMI)
}

/// Il percentile dei campioni buoni in una finestra centrata, ogni secondo. Dove ce ne sono
/// meno di `buoni_minimi` vale il valore valido più vicino.
pub(crate) fn mobile(
    punti: &[Punto],
    difetti: &[Difetto],
    finestra_ms: i64,
    percentile: usize,
    buoni_minimi: usize,
) -> Riposo {
    let inizio_ms = punti.first().map_or(0, |p| p.ms);
    let ultimo_ms = punti.last().map_or(-PASSO_MS, |p| p.ms);
    let fuori = buoni(punti, difetti);
    // Quanti campioni buoni per ogni valore: ordinare ogni finestra sarebbe troppo lento.
    let mut istogramma = [0u32; STACCATI_MV as usize];
    let (mut quanti, mut entra, mut esce) = (0usize, 0, 0);
    let casella = |i: usize| fuori[i].then(|| punti[i].mv as usize);
    // shortcut: un valore per secondo anche nelle pause; da rivedere se una sessione coprisse mesi.
    let secondi = (ultimo_ms - inizio_ms + PASSO_MS) / PASSO_MS;
    let valori: Vec<Option<i16>> = (0..secondi)
        .map(|secondo| {
            let centro = inizio_ms + secondo * PASSO_MS;
            while entra < punti.len() && punti[entra].ms < centro + finestra_ms / 2 {
                if let Some(mv) = casella(entra) {
                    istogramma[mv] += 1;
                    quanti += 1;
                }
                entra += 1;
            }
            while esce < entra && punti[esce].ms < centro - finestra_ms / 2 {
                if let Some(mv) = casella(esce) {
                    istogramma[mv] -= 1;
                    quanti -= 1;
                }
                esce += 1;
            }
            if quanti < buoni_minimi {
                return None;
            }
            let posto = (quanti - 1) * percentile / 100;
            let mut fino = 0;
            let valore = istogramma.iter().position(|&n| {
                fino += n as usize;
                fino > posto
            });
            valore.map(|mv| mv as i16)
        })
        .collect();
    let validi: Vec<(usize, i16)> = (0..)
        .zip(&valori)
        .filter_map(|(i, v)| Some((i, (*v)?)))
        .collect();
    // Il più vicino, prima o dopo; a pari distanza quello di prima.
    let vicino = |i: usize| {
        let k = validi.partition_point(|v| v.0 < i);
        let attorno = [k.checked_sub(1), Some(k)].into_iter().flatten();
        attorno
            .filter_map(|k| validi.get(k))
            .min_by_key(|v| v.0.abs_diff(i))
            .map(|v| v.1)
    };
    Riposo {
        inizio_ms,
        valori: (0..valori.len()).filter_map(vicino).collect(),
    }
}

/// Per ogni punto `mv - riposo`; `None` se difettoso o senza riposo.
pub fn corretti(punti: &[Punto], difetti: &[Difetto], riposo: &Riposo) -> Vec<Option<i16>> {
    punti
        .iter()
        .zip(buoni(punti, difetti))
        .map(|(p, buono)| buono.then(|| riposo.a(p.ms)).flatten().map(|r| p.mv - r))
        .collect()
}
