//! Il segnale corretto diviso per un'unità: "volte il riposo" o % del massimo volontario.

use crate::difetti::Punto;

/// Sotto, "volte il riposo" ingigantirebbe il rumore.
const UNITA_MINIMA_MV: i16 = 3;
/// 500 ms a 100 Hz.
const CAMPIONI: usize = 50;

/// La mediana (quella bassa, se i valori sono pari) dei corretti della notte.
pub fn unita(corretti: &[Option<i16>]) -> f64 {
    let mut validi: Vec<i16> = corretti.iter().flatten().copied().collect();
    let meta = validi.len().saturating_sub(1) / 2;
    let mediana = (!validi.is_empty()).then(|| *validi.select_nth_unstable(meta).1);
    f64::from(mediana.unwrap_or(0).max(UNITA_MINIMA_MV))
}

/// La media più alta su 500 ms buoni di fila nell'intervallo semiaperto `[da, a)` in ms,
/// oppure perché il tratto non vale.
pub fn massimo(
    punti: &[Punto],
    corretti: &[Option<i16>],
    (da, a): (i64, i64),
) -> Result<f64, &'static str> {
    let primo = punti.partition_point(|p| p.ms < da);
    let dopo = punti.partition_point(|p| p.ms < a);
    // Un tratto vuoto dentro la notte è solo troppo corto.
    if dopo == 0 || primo == punti.len() {
        return Err("è fuori dalla notte registrata");
    }
    let (mut somma, mut quanti, mut migliore) = (0i64, 0, None);
    for i in primo..dopo {
        if i > primo && punti[i].tratto != punti[i - 1].tratto {
            (somma, quanti) = (0, 0);
        }
        let Some(mv) = corretti[i] else {
            (somma, quanti) = (0, 0);
            continue;
        };
        somma += i64::from(mv);
        quanti += 1;
        if quanti > CAMPIONI {
            somma -= corretti[i - CAMPIONI].map_or(0, i64::from);
            quanti = CAMPIONI;
        }
        if quanti == CAMPIONI {
            migliore = migliore.max(Some(somma));
        }
    }
    match migliore {
        None => Err("non ha 500 ms di segnale buono di fila"),
        Some(somma) if somma <= 0 => Err("non supera il riposo"),
        Some(somma) => Ok(somma as f64 / CAMPIONI as f64),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metodo {
    Riposo,
    Massimo,
}

/// Il metodo e il divisore dei corretti: l'unità, oppure un centesimo del massimo. I tratti
/// che non valgono più si ignorano.
pub fn metodo(punti: &[Punto], corretti: &[Option<i16>], tratti: &[(i64, i64)]) -> (Metodo, f64) {
    let validi = tratti
        .iter()
        .filter_map(|&t| massimo(punti, corretti, t).ok());
    match validi.reduce(f64::max) {
        Some(massimo) => (Metodo::Massimo, massimo / 100.0),
        None => (Metodo::Riposo, unita(corretti)),
    }
}
