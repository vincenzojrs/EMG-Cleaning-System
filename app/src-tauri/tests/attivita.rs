// Segnaposti di attività su segnali sintetici: un campione ogni 10 ms.
use emgpap::attivita::{riposo, tipo, trova, Attivita, Tipo, DURATA_MS, SOGLIA_MV};
use emgpap::difetti::{self, Punto};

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

/// 10 s a 1380 mV con i tratti dati, ciascuno (primo campione, quanti, mV).
fn con(tratti: &[(usize, usize, i16)]) -> Vec<Punto> {
    let mut mv = vec![1380; 1000];
    for &(da, quanti, valore) in tratti {
        mv[da..da + quanti].fill(valore);
    }
    punti(mv)
}

fn attivita(da_ms: i64, a_ms: i64, picco_mv: i16, forza: f64) -> Attivita {
    Attivita {
        da_ms,
        a_ms,
        picco_mv,
        forza,
    }
}

/// Con il riposo fermo a 1380, soglia 40 mV e durata 250 ms.
fn trovate(p: &[Punto]) -> Vec<Attivita> {
    trova(p, &vec![Some(1380); p.len()], 40, 250)
}

#[test]
fn conta_quanto_si_sale_sopra_il_riposo() {
    assert_eq!(
        trovate(&con(&[(500, 100, 1420)])),
        [attivita(5000, 6000, 40, 40.0)]
    );
    assert_eq!(trovate(&con(&[(500, 100, 1419)])), []);
    // Un calo sotto il riposo non è attività.
    assert_eq!(trovate(&con(&[(500, 100, 1300)])), []);
    assert_eq!(
        trovate(&con(&[(500, 100, 1420), (550, 1, 1500)])),
        [attivita(5000, 6000, 120, 40.8)]
    );
}

#[test]
fn la_durata_minima_e_250_ms() {
    assert_eq!(
        trovate(&con(&[(500, 25, 1420)])),
        [attivita(5000, 5250, 40, 10.0)]
    );
    assert_eq!(trovate(&con(&[(500, 24, 1420)])), []);
    // Conta l'episodio unito: due scatti di 100 ms con 100 ms di pausa fanno 300 ms.
    assert_eq!(
        trovate(&con(&[(500, 10, 1420), (520, 10, 1420)])),
        [attivita(5000, 5300, 40, 8.0)]
    );
}

#[test]
fn le_pause_sotto_1_s_si_uniscono() {
    // Il primo tratto finisce a 3000: il secondo parte dopo 990 e poi dopo 1000 ms.
    assert_eq!(
        trovate(&con(&[(250, 50, 1420), (399, 50, 1420)])),
        [attivita(2500, 4490, 40, 40.0)]
    );
    assert_eq!(
        trovate(&con(&[(250, 50, 1420), (400, 50, 1420)])),
        [
            attivita(2500, 3000, 40, 20.0),
            attivita(4000, 4500, 40, 20.0)
        ]
    );
    // Dieci scatti di 50 ms ogni 500 ms: un segnaposto solo.
    let scatti: Vec<_> = (0..10).map(|i| (100 + i * 50, 5, 1420)).collect();
    assert_eq!(trovate(&con(&scatti)), [attivita(1000, 5550, 40, 20.0)]);
}

#[test]
fn un_difetto_o_un_buco_chiude_l_episodio() {
    // Due tratti di 150 ms a 100 ms l'uno dall'altro: uniti fanno 400 ms.
    let p = con(&[(500, 15, 1420), (525, 15, 1420)]);
    assert_eq!(trovate(&p), [attivita(5000, 5400, 40, 12.0)]);
    // Un campione difettoso nella pausa.
    let mut riposo = vec![Some(1380); p.len()];
    riposo[520] = None;
    assert_eq!(trova(&p, &riposo, 40, 250), []);
    // Un buco nella pausa.
    let mut a_cavallo = p.clone();
    a_cavallo[520..].iter_mut().for_each(|p| p.tratto = 1);
    assert_eq!(trovate(&a_cavallo), []);
}

/// Un secondo di campioni ogni 10 ms.
const SECONDO: usize = 100;

/// Difetti, riposo e attività come li calcola l'app, con soglia 40 mV e durata 250 ms.
fn calcolate(p: &[Punto], buchi: &[(i64, i64)], stacchi: &[i64]) -> Vec<Attivita> {
    let difetti = difetti::trova(p, buchi);
    trova(p, &riposo(p, &difetti, stacchi), 40, 250)
}

#[test]
fn il_riposo_e_la_mediana_di_60_secondi_ogni_secondo() {
    // 100 s in salita di 1 mV ogni 10 campioni, da 100 mV.
    let p = punti((0..100 * SECONDO as i32).map(|i| 100 + (i / 10) as i16));
    let r = riposo(&p, &[], &[]);
    // A 50 s la finestra ha i campioni 2000..8000: il posto (6000-1)*50/100 = 2999 è il
    // campione 4999. Un secondo dopo tutto si sposta di 100 campioni.
    assert_eq!(
        (r[5000], r[5099], r[5100]),
        (Some(599), Some(599), Some(609))
    );
    // All'inizio c'è solo mezza finestra, 0..3000: posto 1499.
    assert_eq!(r[0], Some(249));
}

#[test]
fn il_riposo_segue_la_deriva_lenta() {
    // Un'ora con il riposo che sale da 1380 a 1480 mV.
    let p = punti((0..3600 * SECONDO as i32).map(|i| 1380 + (i / 3600) as i16));
    let r = riposo(&p, &[], &[]);
    assert!(p
        .iter()
        .zip(&r)
        .all(|(p, r)| r.is_some_and(|r| (p.mv - r).abs() <= 2)));
}

#[test]
fn una_stretta_di_10_s_si_vede_per_intero() {
    let mut mv = vec![1380; 120 * SECONDO];
    mv[50 * SECONDO..60 * SECONDO].fill(1500);
    assert_eq!(
        calcolate(&punti(mv), &[], &[]),
        [attivita(50_000, 60_000, 120, 1200.0)]
    );
}

#[test]
fn servono_5_s_buoni_nello_stesso_pezzo() {
    let corti = punti(vec![1380; 499]);
    assert!(riposo(&corti, &[], &[]).iter().all(Option::is_none));
    let bastano = punti(vec![1380; 500]);
    assert!(riposo(&bastano, &[], &[]).iter().all(|&r| r == Some(1380)));
    assert_eq!(riposo(&[], &[], &[]), []);
}

#[test]
fn il_gradino_del_wifi_non_e_attivita() {
    // Due minuti: a 60 s si spegne il Wi-Fi e tutto sale di 40 mV.
    let mut mv = vec![1380; 120 * SECONDO];
    mv[60 * SECONDO..].fill(1420);
    let p = punti(mv);
    assert_eq!(calcolate(&p, &[], &[60_000]), []);
    assert_eq!(calcolate(&p, &[], &[]), [attivita(60_000, 61_000, 40, 40.0)]);
}

#[test]
fn il_riposo_piu_vicino_non_viene_da_un_altro_pezzo() {
    // Dopo lo stacco a 60 s restano 4 s: non bastano, e il riposo di prima non vale.
    let p = punti(vec![1380; 64 * SECONDO]);
    let r = riposo(&p, &[], &[60_000]);
    assert_eq!((r[5999], r[6000], r[6399]), (Some(1380), None, None));
}

#[test]
fn nulla_dentro_o_a_cavallo_di_un_difetto() {
    // Il distacco a 30 s si allarga di 1 s: gli scatti accanto ci finiscono dentro.
    let mut mv = vec![1380; 60 * SECONDO];
    mv[29 * SECONDO + 20..29 * SECONDO + 70].fill(1500);
    mv[30 * SECONDO] = 2600;
    mv[30 * SECONDO + 30..30 * SECONDO + 80].fill(1500);
    assert_eq!(calcolate(&punti(mv), &[], &[]), []);
    // Due tratti di 150 ms con in mezzo un campione saturo, un salto o un buco.
    let mut mv = vec![1380; 60 * SECONDO];
    mv[1000..1015].fill(1420);
    mv[1025..1040].fill(1420);
    let interi = [attivita(10_000, 10_400, 40, 12.0)];
    assert_eq!(calcolate(&punti(mv.clone()), &[], &[]), interi);
    for difettoso in [3100, 1700] {
        let mut con_difetto = mv.clone();
        con_difetto[1020] = difettoso;
        assert_eq!(calcolate(&punti(con_difetto), &[], &[]), [], "{difettoso}");
    }
    let mut a_cavallo = punti(mv);
    a_cavallo[1020..].iter_mut().for_each(|p| p.tratto = 1);
    assert_eq!(calcolate(&a_cavallo, &[(10_200, 10_200)], &[]), []);
}

#[test]
fn senza_riposo_nessun_segnaposto() {
    let mut mv = vec![1380; 4 * SECONDO];
    mv[100..200].fill(1500);
    assert_eq!(calcolate(&punti(mv), &[], &[]), []);
}

#[test]
#[ignore = "tempi: cargo test --release --test attivita -- --ignored --nocapture"]
fn trova_in_meno_di_100_ms_su_8_ore() {
    // 2,88 milioni di campioni, con uno scatto di 0,5 s ogni 10 s.
    let p = punti((0..8 * 3600 * SECONDO as i32).map(|i| if i % 1000 < 50 { 1500 } else { 1380 }));
    let r = riposo(&p, &[], &[]);
    let prima = std::time::Instant::now();
    let trovate = trova(std::hint::black_box(&p), &r, 40, 250);
    let tempo = prima.elapsed();
    println!("trova su 8 ore: {tempo:?}");
    assert_eq!(trovate.len(), 2880);
    assert!(tempo.as_millis() < 100, "{tempo:?}");
}

#[test]
fn una_stretta_accanto_a_un_bordo_si_vede_per_intero() {
    // Due minuti, con strette di 10 s subito a inizio registrazione e subito dopo lo stacco.
    let mut mv = vec![1380; 120 * SECONDO];
    mv[..10 * SECONDO].fill(1500);
    mv[60 * SECONDO..70 * SECONDO].fill(1500);
    assert_eq!(
        calcolate(&punti(mv), &[], &[60_000]),
        [
            attivita(0, 10_000, 120, 1200.0),
            attivita(60_000, 70_000, 120, 1200.0)
        ]
    );
}

#[test]
fn i_difetti_non_entrano_nel_riposo() {
    // Dieci minuti staccati.
    let mut mv = vec![1380; 1200 * SECONDO];
    mv[300 * SECONDO..900 * SECONDO].fill(2750);
    let p = punti(mv);
    let r = riposo(&p, &difetti::trova(&p, &[]), &[]);
    let in_secondi = [0, 298, 600, 902, 1199].map(|s| r[s * SECONDO]);
    assert_eq!(
        in_secondi,
        [Some(1380), Some(1380), None, Some(1380), Some(1380)]
    );
}

#[test]
fn con_pochi_campioni_buoni_vale_il_riposo_piu_vicino() {
    // 100 s a 1380, 100 s saturi in basso, 2 s buoni a 1500 e altri 100 s saturi.
    let mut mv = vec![1380; 100 * SECONDO];
    mv.extend(vec![3; 100 * SECONDO]);
    mv.extend(vec![1500; 2 * SECONDO]);
    mv.extend(vec![3; 100 * SECONDO]);
    let p = punti(mv);
    let r = riposo(&p, &difetti::trova(&p, &[]), &[]);
    assert_eq!(r[201 * SECONDO], Some(1380));
}

#[test]
fn il_tipo_dipende_solo_dalla_durata() {
    for (durata, atteso) in [
        (50, Tipo::Punta),
        (240, Tipo::Punta),
        (250, Tipo::Breve),
        (2000, Tipo::Breve),
        (2010, Tipo::Lunga),
    ] {
        assert_eq!(tipo(durata), atteso, "{durata}");
    }
}

#[test]
fn la_forza_somma_i_mv_dei_soli_campioni_sopra_soglia() {
    // Un gradino di +20 mV per 1 s.
    let p = con(&[(500, 100, 1400)]);
    let riposo = vec![Some(1380); p.len()];
    assert_eq!(
        trova(&p, &riposo, 5, 50),
        [attivita(5000, 6000, 20, 20.0)]
    );
    // Due scatti di 0,5 s: la pausa, 4 mV sopra il riposo, sta sotto soglia e non conta.
    let p = con(&[(500, 50, 1400), (550, 50, 1384), (600, 50, 1400)]);
    assert_eq!(
        trova(&p, &riposo, 5, 50),
        [attivita(5000, 6500, 20, 20.0)]
    );
}

#[test]
fn la_regola_fissa_e_5_mv_per_50_ms() {
    let riposo = vec![Some(1380); 1000];
    let regola = |p: &[Punto]| trova(p, &riposo, SOGLIA_MV, DURATA_MS);
    assert_eq!(
        regola(&con(&[(500, 5, 1385)])),
        [attivita(5000, 5050, 5, 0.25)]
    );
    assert_eq!(regola(&con(&[(500, 5, 1384)])), []);
    assert_eq!(regola(&con(&[(500, 4, 1385)])), []);
}
