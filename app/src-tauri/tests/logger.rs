// Lettura e ricomposizione dei file del logger, solo su dati sintetici.
mod sintetico;

use emgpap::logger::{leggi, ricomponi, Accensione, FileLogger};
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

fn indici(campioni: &[emgpap::logger::Campione]) -> Vec<u32> {
    campioni.iter().map(|c| c.campione).collect()
}

#[test]
fn righe_illeggibili_scartate_e_contate() {
    let mut testo = intestazione(0, 1).into_bytes();
    for riga in [
        "0,6000,1380\n",
        "1,6010\n",             // campi mancanti
        "2,6020,1380,7\n",      // un campo di troppo
        "3,6030,40000\n",       // fuori scala
        "-4,6040,1380\n",       // fuori scala
        "5,9999999999,1380\n",  // fuori scala
        "# evento,ora_mac,5,domani\n",
        "# evento,avvio,x,1\n",
        "# evento,persi,5\n",
        "# evento,nuovo_tipo,5,testo\n", // sconosciuto: si conserva
    ] {
        testo.extend_from_slice(riga.as_bytes());
    }
    testo.extend_from_slice(b"6,60\xff\xfe,1380\n7,6070,1381\r\n8,6080,13"); // non UTF-8, CRLF, troncata
    let file = leggi("EMG000.CSV", &mut testo.as_slice()).unwrap();
    assert_eq!(indici(&file.campioni), [0, 7]);
    assert_eq!(file.scartate, 10);
    assert_eq!(file.eventi.last().unwrap().tipo, "nuovo_tipo");
}

#[test]
fn intestazione_diversa_rifiutata_e_sola_intestazione_valida() {
    for testo in ["", "# commento\n", "a,b,c\n0,6000,1380\n", "campione,tempo_ms,mV,altro\n"] {
        let errore = leggi("EMG001.CSV", &mut testo.as_bytes()).unwrap_err();
        assert!(errore.contains("EMG001.CSV") && errore.contains("campione,tempo_ms,mV"), "{errore}");
    }
    let file = letto("EMG002.CSV", &intestazione(0, 1));
    assert!(file.campioni.is_empty());
    assert_eq!(file.scartate, 0);
}

#[test]
fn riga_singola_con_contatore_sbagliato_scartata() {
    let prima = intestazione(0, 1) + &righe(1, 0..3);
    for sbagliata in [
        "1,6010,1380\n",           // torna indietro
        "900000,9006000,1380\n",   // salta avanti
        "3,100,1380\n",            // solo il tempo torna indietro
        "3,400000000,1380\n",      // solo il tempo salta avanti
    ] {
        let file = letto("EMG000.CSV", &(prima.clone() + sbagliata + &righe(1, 3..6)));
        assert_eq!(indici(&file.campioni), [0, 1, 2, 3, 4, 5], "{sbagliata}");
        assert_eq!(file.scartate, 1, "{sbagliata}");
    }
    // La prima riga del file è quella sbagliata.
    let testo = intestazione(0, 1) + "500,11000,1380\n" + &righe(1, 0..3);
    let file = letto("EMG000.CSV", &testo);
    assert_eq!(indici(&file.campioni), [0, 1, 2]);
    assert_eq!(file.scartate, 1);
}

#[test]
fn contatori_che_restano_indietro_fanno_rifiutare_il_file() {
    for dopo in [0..3, 500..503] {
        let testo = intestazione(0, 1) + &righe(1, 0..1000) + &righe(1, dopo);
        let errore = leggi("EMG003.CSV", &mut testo.as_bytes()).unwrap_err();
        assert!(errore.contains("EMG003.CSV") && errore.contains("tornano indietro"), "{errore}");
    }
}

fn ricomposte(file: &[&FileLogger]) -> Vec<Accensione> {
    ricomponi(file)
}

fn una(file: &[&FileLogger]) -> Accensione {
    let mut a = ricomposte(file);
    assert_eq!(a.len(), 1, "attesa una sola accensione");
    a.remove(0)
}

fn marcatori(a: &Accensione) -> Vec<u32> {
    a.eventi.iter().filter(|e| e.tipo == "marcatore").map(|e| e.campione).collect()
}

#[test]
fn microsd_ripartita_i_doppioni_identici_si_tolgono() {
    let (primo, secondo) = guasto(1, 1, 0..1000, 500);
    // L'evento sta nel blocco riscritto, quindi in tutti e due i file; l'ultimo è sul primo
    // campione del file dopo, scritto prima del campione.
    let blocco = letto("EMG001.CSV", &secondo).campioni[0].campione;
    assert!((401..500).contains(&blocco), "{blocco}");
    let doppio = evento("marcatore", 480, 0);
    let primo = letto("EMG000.CSV", &primo.replacen("\n480,", &format!("\n{doppio}480,"), 1));
    let secondo = letto("EMG001.CSV", &(secondo + &doppio + &evento("marcatore", blocco, 0)));
    let a = una(&[&primo, &secondo]);
    assert_eq!(indici(&a.campioni), (0..1000).collect::<Vec<_>>());
    assert_eq!(a.doppioni_identici, (500 - blocco) as usize);
    assert_eq!((a.doppioni_diversi, a.intervallo_diversi), (0, None));
    assert_eq!(marcatori(&a), [blocco, 480]);
    assert_eq!(a.causa, Some(1));
    assert_eq!(a.avvisi, ["EMG000.CSV: 1 righe illeggibili o tagliate a metà, scartate."]);
}

#[test]
fn doppioni_diversi_vale_il_file_successivo() {
    let primo = letto("EMG000.CSV", &file(1, 1, 0..300));
    let cambiato = file(1, 1, 200..400)
        .replace(&riga(210, mv(1, 210)), &riga(210, 1000))
        .replace(&riga(220, mv(1, 220)), &riga(220, 1001));
    let secondo = letto("EMG001.CSV", &cambiato);
    // L'ordine con cui si passano i file non conta.
    let a = una(&[&secondo, &primo]);
    assert_eq!(a.campioni.len(), 400);
    assert_eq!((a.campioni[210].mv, a.campioni[220].mv), (1000, 1001));
    assert_eq!((a.doppioni_identici, a.doppioni_diversi), (98, 2));
    assert_eq!(a.intervallo_diversi, Some((210, 220)));
    assert_eq!(a.avvisi.len(), 1);
    assert!(a.avvisi[0].contains("valori diversi") && a.avvisi[0].contains("210"), "{}", a.avvisi[0]);
}
