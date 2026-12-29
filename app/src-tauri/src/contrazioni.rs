//! Le contrazioni proposte e le decisioni su di esse.

use crate::difetti::Punto;

const PERIODO_MS: i64 = 10;
/// Un calo più breve non interrompe uno scatto o una stretta.
const CALO_MS: i64 = 100;

#[derive(Debug, Clone, Copy, PartialEq)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
