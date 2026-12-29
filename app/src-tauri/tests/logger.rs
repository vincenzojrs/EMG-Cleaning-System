// Lettura e ricomposizione dei file del logger, solo su dati sintetici.
mod sintetico;

use emgpap::logger::{leggi, FileLogger};
use sintetico::*;

fn letto(nome: &str, testo: &str) -> FileLogger {
    leggi(nome, &mut testo.as_bytes()).unwrap()
}

#[test]
fn campioni_ed_eventi_per_indice_anche_se_scritti_prima() {
    let testo = intestazione(0, 1) + &evento("marcatore", 2, 0) + &righe(1, 0..3);
    let file = letto("EMG000.CSV", &testo);
    assert_eq!(file.nome, "EMG000.CSV");
    assert_eq!(file.campioni.len(), 3);
    let ultimo = file.campioni[2];
    assert_eq!((ultimo.campione, ultimo.tempo_ms, ultimo.mv), (2, 6020, mv(1, 2)));
    let tipi: Vec<_> = file.eventi.iter().map(|e| (e.tipo.as_str(), e.campione, e.valore.as_str())).collect();
    assert_eq!(tipi, [("avvio", 0, "1"), ("marcatore", 2, "0")]);
    assert_eq!(file.scartate, 0);
}
