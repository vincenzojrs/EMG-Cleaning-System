//! Segnaposti di attività: dove il segnale sale sopra il riposo. Solo funzioni.

use crate::difetti::{buoni, mobile, Difetto, Punto};

const PERIODO_MS: i64 = 10;
/// Pause più brevi stanno dentro lo stesso episodio.
const PAUSA_MS: i64 = 1000;
/// Riposo: la mediana dei campioni buoni in una finestra centrata, ogni secondo.
const FINESTRA_MS: i64 = 60_000;
const MEDIANA: usize = 50;
/// 5 s: con meno campioni buoni la mediana non vale.
const BUONI_MINIMI: usize = 500;

/// Intervallo semiaperto; il picco è in mV sopra il riposo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attivita {
    pub da_ms: i64,
    pub a_ms: i64,
    pub picco_mv: i16,
}

/// Per ogni punto il riposo; `None` nei difetti e dove manca. La finestra non attraversa gli
/// `stacchi`, gli istanti in ordine in cui si spegne il Wi-Fi.
pub fn riposo(punti: &[Punto], difetti: &[Difetto], stacchi: &[i64]) -> Vec<Option<i16>> {
    let pezzo = |p: &Punto| stacchi.partition_point(|&s| s <= p.ms);
    punti
        .chunk_by(|a, b| pezzo(a) == pezzo(b))
        .flat_map(|punti| {
            let riposo = mobile(punti, difetti, FINESTRA_MS, MEDIANA, BUONI_MINIMI);
            punti
                .iter()
                .zip(buoni(punti, difetti))
                .map(move |(p, buono)| buono.then(|| riposo.a(p.ms)).flatten())
        })
        .collect()
}

/// I tratti con `mv - riposo >= soglia_mv`, in ordine di inizio. La durata minima vale
/// sull'episodio unito; un campione senza riposo o un buco (`tratto` che cambia) lo chiude.
pub fn trova(
    punti: &[Punto],
    riposo: &[Option<i16>],
    soglia_mv: i16,
    durata_ms: i64,
) -> Vec<Attivita> {
    let mut trovate: Vec<Attivita> = Vec::new();
    // Se l'ultimo episodio si può ancora allungare, e il tratto in cui siamo.
    let (mut aperto, mut tratto) = (false, 0);
    for (p, r) in punti.iter().zip(riposo) {
        aperto &= r.is_some() && p.tratto == tratto;
        tratto = p.tratto;
        let Some(sopra) = r.map(|r| p.mv - r).filter(|&v| v >= soglia_mv) else {
            continue;
        };
        match trovate.last_mut() {
            Some(a) if aperto && p.ms - a.a_ms < PAUSA_MS => {
                a.a_ms = p.ms + PERIODO_MS;
                a.picco_mv = a.picco_mv.max(sopra);
            }
            _ => trovate.push(Attivita {
                da_ms: p.ms,
                a_ms: p.ms + PERIODO_MS,
                picco_mv: sopra,
            }),
        }
        aperto = true;
    }
    trovate.retain(|a| a.a_ms - a.da_ms >= durata_ms);
    trovate
}
