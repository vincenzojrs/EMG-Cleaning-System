// Difetti, su segnali sintetici: un campione ogni 10 ms.
use emgpap::difetti::{trova, Difetto, Punto, Tipo};

/// Un tratto senza buchi che parte da zero.
fn punti(mv: impl IntoIterator<Item = i16>) -> Vec<Punto> {
    (0..)
        .zip(mv)
        .map(|(i, mv)| Punto {
            ms: i * 10,
            mv,
            tratto: 0,
        })
        .collect()
}

/// Segnale a riposo con i valori dati dal campione `da`.
fn con(da: usize, valori: &[i16]) -> Vec<Punto> {
    let mut mv = vec![1380; 1000];
    mv[da..da + valori.len()].copy_from_slice(valori);
    punti(mv)
}

fn difetto(tipo: Tipo, da_ms: i64, a_ms: i64) -> Difetto {
    Difetto { tipo, da_ms, a_ms }
}

#[test]
fn staccati_da_2500_con_un_secondo_di_margine() {
    assert_eq!(
        trova(&con(500, &[2500]), &[]),
        [difetto(Tipo::Staccati, 4000, 6010)]
    );
}

#[test]
fn il_margine_non_esce_dalla_registrazione() {
    // Staccati il primo e l'ultimo di 1000 campioni: 0..10_000 ms.
    let mut mv = vec![1380; 1000];
    (mv[0], mv[999]) = (2600, 2600);
    assert_eq!(
        trova(&punti(mv), &[]),
        [
            difetto(Tipo::Staccati, 0, 1010),
            difetto(Tipo::Staccati, 8990, 10_000)
        ]
    );
}

#[test]
fn una_stretta_a_2499_non_e_un_difetto() {
    assert_eq!(trova(&con(500, &[2499; 100]), &[]), []);
}

#[test]
fn saturazione_ai_limiti() {
    for (mv, saturo) in [(5, true), (6, false), (2999, false), (3000, true)] {
        let trovati = trova(&con(500, &[mv; 3]), &[]);
        let saturi: Vec<_> = trovati
            .into_iter()
            .filter(|d| d.tipo == Tipo::Saturazione)
            .collect();
        let atteso = saturo.then(|| difetto(Tipo::Saturazione, 5000, 5030));
        assert_eq!(saturi, Vec::from_iter(atteso), "{mv}");
    }
}

#[test]
fn un_salto_isolato() {
    let salto = [difetto(Tipo::Salto, 5000, 5010)];
    assert_eq!(trova(&con(500, &[1581]), &[]), salto);
    assert_eq!(trova(&con(500, &[1179]), &[]), salto);
    assert_eq!(trova(&con(500, &[1580]), &[]), []);
    // I vicini differiscono di 49 e poi di 50 mV.
    assert_eq!(trova(&con(499, &[1380, 1700, 1429]), &[]), salto);
    assert_eq!(trova(&con(499, &[1380, 1700, 1430]), &[]), []);
    // Due campioni non sono un salto isolato.
    assert_eq!(trova(&con(500, &[1700, 1700]), &[]), []);
    // Un buco prima o dopo: manca un vicino.
    for taglio in [500, 501] {
        let mut a_cavallo = con(500, &[1700]);
        a_cavallo[taglio..].iter_mut().for_each(|p| p.tratto = 1);
        assert_eq!(trova(&a_cavallo, &[]), [], "{taglio}");
    }
}

#[test]
fn un_campione_staccato_non_e_anche_un_salto() {
    let tipi = |mv| -> Vec<Tipo> {
        trova(&con(500, &[mv]), &[])
            .iter()
            .map(|d| d.tipo)
            .collect()
    };
    assert_eq!(tipi(2600), [Tipo::Staccati]);
    assert_eq!(tipi(3), [Tipo::Saturazione]);
}

#[test]
fn i_buchi_sono_campioni_persi() {
    // Anche un indice saltato senza tempo perso: vale un campione.
    assert_eq!(
        trova(&punti([1380; 10]), &[(2000, 3000), (5000, 5000)]),
        [
            difetto(Tipo::Persi, 2000, 3000),
            difetto(Tipo::Persi, 5000, 5010)
        ]
    );
}

#[test]
fn lo_stesso_tipo_si_unisce() {
    // Due distacchi a 1,5 s: i margini si sovrappongono. Un saturo sta dentro il secondo.
    let mut mv = vec![1380; 1000];
    (mv[300], mv[450]) = (2600, 3100);
    assert_eq!(
        trova(&punti(mv), &[]),
        [
            difetto(Tipo::Staccati, 2000, 5510),
            difetto(Tipo::Saturazione, 4500, 4510)
        ]
    );
    // Campioni consecutivi sono adiacenti anche se passano 12 ms invece di 10.
    let mut radi = con(500, &[3, 3]);
    radi[501..].iter_mut().for_each(|p| p.ms += 2);
    assert_eq!(trova(&radi, &[]), [difetto(Tipo::Saturazione, 5000, 5022)]);
}
