// Normalizzazione, su valori corretti scritti a mano.
use emgpap::difetti::Punto;
use emgpap::normalizza::{massimo, metodo, unita, Metodo};

/// Un campione ogni 10 ms in un solo tratto.
fn punti(quanti: usize) -> Vec<Punto> {
    (0..quanti)
        .map(|i| Punto {
            ms: 10 * i as i64,
            mv: 0,
            tratto: 0,
        })
        .collect()
}

#[test]
fn l_unita_e_la_mediana_dei_corretti_e_mai_meno_di_3_mv() {
    let corretti = [Some(-2), Some(4), Some(10), None, Some(12), Some(100)];
    assert_eq!(unita(&corretti), 10.0);
    // Mediana 1 mV, o negativa, o nessun valore: vale il minimo.
    assert_eq!(unita(&[Some(0), Some(1), Some(2)]), 3.0);
    assert_eq!(unita(&[Some(-9), Some(-8), Some(1)]), 3.0);
    assert_eq!(unita(&[None]), 3.0);
}

#[test]
fn il_massimo_e_la_media_piu_alta_su_500_ms() {
    let punti = punti(300);
    // 100 mV per 500 ms, 40 mV attorno, e un picco isolato di 1000 mV che non lo diventa.
    let mut corretti = vec![Some(40); 300];
    corretti[100..150].fill(Some(100));
    corretti[250] = Some(1000);
    // Il picco sta in una finestra: (49 * 40 + 1000) / 50.
    assert_eq!(massimo(&punti, &corretti, (0, 3000)), Ok(100.0));
    assert_eq!(massimo(&punti, &corretti, (2000, 3000)), Ok(59.2));
    // Solo i campioni del tratto scelto: metà a 100 e metà a 40.
    assert_eq!(massimo(&punti, &corretti, (750, 1250)), Ok(70.0));
}

#[test]
fn un_tratto_senza_500_ms_buoni_o_sotto_il_riposo_si_rifiuta() {
    let mut punti = punti(300);
    let mut corretti = vec![Some(40); 300];
    let corto = Err("non ha 500 ms di segnale buono di fila");
    assert_eq!(massimo(&punti, &corretti, (0, 490)), corto);
    assert_eq!(massimo(&punti, &corretti, (0, 500)), Ok(40.0));
    // Un campione difettoso, o un buco, interrompono.
    corretti[30] = None;
    assert_eq!(massimo(&punti, &corretti, (0, 800)), corto);
    for p in &mut punti[130..] {
        p.tratto = 1;
    }
    assert_eq!(massimo(&punti, &corretti, (1000, 1600)), corto);
    assert_eq!(
        massimo(&punti, &corretti, (9000, 9600)),
        Err("è fuori dalla notte registrata")
    );
    corretti.fill(Some(0));
    assert_eq!(
        massimo(&punti, &corretti, (0, 1000)),
        Err("non supera il riposo")
    );
    corretti.fill(None);
    assert_eq!(massimo(&punti, &corretti, (0, 1000)), corto);
}

#[test]
fn il_metodo_e_il_massimo_se_un_tratto_vale_altrimenti_il_riposo() {
    let punti = punti(300);
    let mut corretti = vec![Some(10); 300];
    corretti[100..150].fill(Some(200));
    corretti[200..250].fill(Some(400));
    // Senza tratti: diviso l'unità. Il divisore porta 200 mV a 20 volte il riposo.
    assert_eq!(metodo(&punti, &corretti, &[]), (Metodo::Riposo, 10.0));
    // Più tratti: vale il più alto, 400 mV = 100 %. Quello troppo corto si ignora.
    let tratti = [(0, 100), (1000, 1500), (2000, 2500)];
    assert_eq!(metodo(&punti, &corretti, &tratti), (Metodo::Massimo, 4.0));
    assert_eq!(
        metodo(&punti, &corretti, &tratti[..1]),
        (Metodo::Riposo, 10.0)
    );
}
