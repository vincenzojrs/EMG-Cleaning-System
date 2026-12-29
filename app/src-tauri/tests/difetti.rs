// Difetti, riposo e valori corretti, su segnali sintetici: un campione ogni 10 ms.
use emgpap::difetti::{corretti, riposo, trova, Difetto, Punto, Tipo};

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

/// Un secondo di campioni ogni 10 ms.
const SECONDO: usize = 100;

#[test]
fn il_riposo_e_il_decimo_percentile_di_60_secondi_ogni_secondo() {
    // 200 s in salita di 1 mV ogni 10 campioni, da 100 mV.
    let p = punti((0..200 * SECONDO as i32).map(|i| 100 + (i / 10) as i16));
    let r = riposo(&p, &[]);
    // Al centro dei 100 s la finestra ha i campioni 7000..13000: il posto (6000-1)*10/100 = 599
    // è il campione 7599. Un secondo dopo tutto si sposta di 100 campioni.
    assert_eq!(
        (r.a(100_000), r.a(100_999), r.a(101_000)),
        (Some(859), Some(859), Some(869))
    );
    // All'inizio c'è solo mezza finestra, 0..3000: posto 299.
    assert_eq!(r.a(0), Some(129));
}

#[test]
fn il_riposo_segue_la_deriva() {
    // Un'ora con il riposo che sale da 1380 a 1480 mV.
    let p = punti((0..3600 * SECONDO as i32).map(|i| 1380 + (i / 3600) as i16));
    let r = riposo(&p, &[]);
    let c = corretti(&p, &[], &r);
    assert!(c.iter().all(|v| v.is_some_and(|v| v.abs() <= 5)));
}

#[test]
fn una_stretta_di_20_secondi_non_alza_il_riposo() {
    let mut mv = vec![1380; 120 * SECONDO];
    mv[50 * SECONDO..70 * SECONDO].fill(2000);
    let p = punti(mv);
    let r = riposo(&p, &[]);
    assert_eq!((r.a(60_000), r.a(50_000)), (Some(1380), Some(1380)));
}

#[test]
fn i_difetti_non_entrano_nel_riposo() {
    // Dieci minuti staccati.
    let mut mv = vec![1380; 1200 * SECONDO];
    mv[300 * SECONDO..900 * SECONDO].fill(2750);
    let p = punti(mv);
    let r = riposo(&p, &trova(&p, &[]));
    for ms in [0, 299_000, 300_000, 600_000, 899_000, 1_199_000] {
        assert_eq!(r.a(ms), Some(1380), "{ms}");
    }
}

#[test]
fn meno_di_meta_finestra_usa_il_piu_vicino() {
    // 100 s a 1380, 100 s senza campioni buoni, 100 s a 1500.
    let mut mv = vec![1380; 100 * SECONDO];
    mv.extend(vec![3000; 100 * SECONDO]);
    mv.extend(vec![1500; 100 * SECONDO]);
    let p = punti(mv);
    let r = riposo(&p, &trova(&p, &[]));
    assert_eq!((r.a(130_000), r.a(170_000)), (Some(1380), Some(1500)));
}

#[test]
fn senza_finestre_valide_il_riposo_manca() {
    // 29,99 s buoni non bastano, 30 s sì.
    let corti = punti(vec![1380; 2999]);
    let r = riposo(&corti, &[]);
    assert_eq!(r.a(0), None);
    assert!(corretti(&corti, &[], &r).iter().all(Option::is_none));
    assert_eq!(riposo(&punti(vec![1380; 3000]), &[]).a(0), Some(1380));
    assert_eq!(riposo(&[], &[]).a(0), None);
}

#[test]
fn i_corretti_sono_vuoti_nei_difetti() {
    let mut mv = vec![1380; 100 * SECONDO];
    (mv[10], mv[20]) = (1400, 1700);
    mv[5000] = 3100;
    let p = punti(mv);
    let difetti = trova(&p, &[(80_000, 80_000)]);
    let c = corretti(&p, &difetti, &riposo(&p, &difetti));
    assert_eq!((c[0], c[10], c[20]), (Some(0), Some(20), None));
    assert_eq!(
        (c[4900], c[5000], c[5100], c[5101]),
        (None, None, None, Some(0))
    );
    // Il campione dopo un indice saltato è buono.
    assert_eq!(c[8000], Some(0));
}
