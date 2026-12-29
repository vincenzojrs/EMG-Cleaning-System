//! Difetti del segnale, riposo che si sposta lentamente e valori corretti. Solo funzioni:
//! il file originale resta com'è e tutto si ricalcola a ogni apertura.

/// Da qui in su gli elettrodi sono staccati.
const STACCATI_MV: i16 = 2500;
/// Il distacco si allarga di tanto prima e dopo.
const MARGINE_STACCATI_MS: i64 = 1000;
/// Saturazione: fino a questo valore o da quello in su.
const SATURO_BASSO_MV: i16 = 5;
const SATURO_ALTO_MV: i16 = 3000;
/// Salto isolato: oltre tanto da entrambi i vicini, che tra loro differiscono meno di così.
const SALTO_MV: i32 = 200;
const VICINI_MV: i32 = 50;
const PERIODO_MS: i64 = 10;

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
fn buoni(punti: &[Punto], difetti: &[Difetto]) -> Vec<bool> {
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
    let mut trovati = Vec::new();
    for (i, p) in punti.iter().enumerate() {
        let mut segna = |tipo, margine| {
            trovati.push(Difetto {
                tipo,
                da_ms: p.ms - margine,
                a_ms: fine(i) + margine,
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
