// La regola delle contrazioni, su segnali sintetici di cui si sa tutto.

use emgpap::contrazioni::{proposte, Episodio, Regola, Tipo};
use emgpap::difetti::Punto;

/// Un campione ogni 10 ms per `secondi`, a zero tranne nei tratti `[da, a)` in ms, a 100.
fn segnale(secondi: i64, attivi: &[(i64, i64)]) -> (Vec<Punto>, Vec<Option<i16>>) {
    (0..secondi * 100)
        .map(|i| {
            let ms = i * 10;
            let attivo = attivi.iter().any(|&(da, a)| (da..a).contains(&ms));
            let punto = Punto {
                ms,
                mv: 1380,
                tratto: 0,
            };
            (punto, Some(if attivo { 100 } else { 0 }))
        })
        .unzip()
}

/// Con unità 10 il segnale attivo vale 10 "volte il riposo".
fn trova(attivi: &[(i64, i64)]) -> Vec<Episodio> {
    let (punti, corretti) = segnale(60, attivi);
    proposte(&punti, &corretti, 10.0, 3.0, &Regola::default())
}

fn episodio(da_ms: i64, a_ms: i64, tipo: Tipo) -> Episodio {
    Episodio { da_ms, a_ms, tipo }
}

#[test]
fn serie_stretta_e_mista_si_ritrovano() {
    let trovati = trova(&[
        (1_000, 1_500),
        (2_000, 2_500),
        (3_000, 3_500),
        (10_000, 14_000),
        (20_000, 20_500),
        (21_000, 24_000),
    ]);
    assert_eq!(
        trovati,
        [
            episodio(1_000, 3_500, Tipo::Scatti),
            episodio(10_000, 14_000, Tipo::Stretta),
            episodio(20_000, 24_000, Tipo::Mista),
        ]
    );
}

#[test]
fn due_scatti_non_bastano_e_uno_troppo_breve_non_conta() {
    assert_eq!(trova(&[(1_000, 1_500), (2_000, 2_500)]), []);
    // 240 ms: sotto il minimo di 250.
    assert_eq!(trova(&[(1_000, 1_500), (2_000, 2_500), (3_000, 3_240)]), []);
    assert_eq!(
        trova(&[(1_000, 1_500), (2_000, 2_500), (3_000, 3_250)]),
        [episodio(1_000, 3_250, Tipo::Scatti)]
    );
}

#[test]
fn a_due_secondi_e_uno_scatto_oltre_e_una_stretta() {
    assert_eq!(trova(&[(1_000, 3_000)]), []);
    assert_eq!(
        trova(&[(1_000, 3_010)]),
        [episodio(1_000, 3_010, Tipo::Stretta)]
    );
}

#[test]
fn con_una_pausa_di_tre_secondi_l_episodio_finisce() {
    let tre = |terzo: i64| trova(&[(1_000, 1_500), (2_000, 2_500), (terzo, terzo + 500)]);
    assert_eq!(tre(5_490), [episodio(1_000, 5_990, Tipo::Scatti)]);
    assert_eq!(tre(5_500), []);
}

#[test]
fn un_calo_sotto_un_decimo_di_secondo_non_divide() {
    assert_eq!(
        trova(&[(1_000, 2_200), (2_290, 3_500)]),
        [episodio(1_000, 3_500, Tipo::Stretta)]
    );
    // 100 ms: due scatti, non una stretta.
    assert_eq!(trova(&[(1_000, 2_200), (2_300, 3_500)]), []);
}

#[test]
fn la_soglia_si_supera_nell_unita_del_divisore() {
    let (punti, corretti) = segnale(60, &[(1_000, 4_000)]);
    let con =
        |divisore, soglia| proposte(&punti, &corretti, divisore, soglia, &Regola::default()).len();
    // Volte il riposo: 100 / 10 = 10.
    assert_eq!((con(10.0, 9.9), con(10.0, 10.0)), (1, 0));
    // % del massimo: con un massimo di 800, 100 è il 12,5 %.
    assert_eq!((con(8.0, 10.0), con(8.0, 12.5)), (1, 0));
}

#[test]
fn un_episodio_non_attraversa_buchi_ne_campioni_senza_valore() {
    let (mut punti, mut corretti) = segnale(60, &[(1_000, 4_000)]);
    // 2,5 s nel tratto dopo il buco, 0,5 s prima.
    for p in punti.iter_mut().filter(|p| p.ms >= 1_500) {
        p.tratto = 1;
    }
    let trovati = proposte(&punti, &corretti, 10.0, 3.0, &Regola::default());
    assert_eq!(trovati, [episodio(1_500, 4_000, Tipo::Stretta)]);
    corretti[200] = None;
    let trovati = proposte(&punti, &corretti, 10.0, 3.0, &Regola::default());
    assert_eq!(trovati, []);
}
