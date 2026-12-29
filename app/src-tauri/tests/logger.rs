// Lettura e ricomposizione dei file del logger, solo su dati sintetici.
mod sintetico;

use emgpap::logger::{leggi, proponi, ricomponi, Accensione, FileLogger};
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
    assert_eq!(
        (ultimo.campione, ultimo.tempo_ms, ultimo.mv),
        (2, 6020, mv(1, 2))
    );
    let tipi: Vec<_> = file
        .eventi
        .iter()
        .map(|e| (e.tipo.as_str(), e.campione, e.valore.as_str()))
        .collect();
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
        "1,6010\n",            // campi mancanti
        "2,6020,1380,7\n",     // un campo di troppo
        "3,6030,40000\n",      // fuori scala
        "-4,6040,1380\n",      // fuori scala
        "5,9999999999,1380\n", // fuori scala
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
    for testo in [
        "",
        "# commento\n",
        "a,b,c\n0,6000,1380\n",
        "campione,tempo_ms,mV,altro\n",
    ] {
        let errore = leggi("EMG001.CSV", &mut testo.as_bytes()).unwrap_err();
        assert!(
            errore.contains("EMG001.CSV") && errore.contains("campione,tempo_ms,mV"),
            "{errore}"
        );
    }
    let file = letto("EMG002.CSV", &intestazione(0, 1));
    assert!(file.campioni.is_empty());
    assert_eq!(file.scartate, 0);
}

#[test]
fn riga_singola_con_contatore_sbagliato_scartata() {
    let prima = intestazione(0, 1) + &righe(1, 0..3);
    for sbagliata in [
        "1,6010,1380\n",         // torna indietro
        "900000,9006000,1380\n", // salta avanti
        "3,100,1380\n",          // solo il tempo torna indietro
        "3,400000000,1380\n",    // solo il tempo salta avanti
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
        assert!(
            errore.contains("EMG003.CSV") && errore.contains("contatori non sono coerenti"),
            "{errore}"
        );
    }
}

fn una(file: &[&FileLogger]) -> Accensione {
    let mut a = ricomponi(file);
    assert_eq!(a.len(), 1, "attesa una sola accensione");
    a.remove(0)
}

fn marcatori(a: &Accensione) -> Vec<u32> {
    a.eventi
        .iter()
        .filter(|e| e.tipo == "marcatore")
        .map(|e| e.campione)
        .collect()
}

#[test]
fn microsd_ripartita_i_doppioni_identici_si_tolgono() {
    let (primo, secondo) = guasto(1, 1, 0..1000, 500);
    // L'evento sta nel blocco riscritto, quindi in tutti e due i file; l'ultimo è sul primo
    // campione del file dopo, scritto prima del campione.
    let blocco = letto("EMG001.CSV", &secondo).campioni[0].campione;
    assert!((401..500).contains(&blocco), "{blocco}");
    let doppio = evento("marcatore", 480, 0);
    let primo = letto(
        "EMG000.CSV",
        &primo.replacen("\n480,", &format!("\n{doppio}480,"), 1),
    );
    let secondo = letto(
        "EMG001.CSV",
        &(secondo + &doppio + &evento("marcatore", blocco, 0)),
    );
    let a = una(&[&primo, &secondo]);
    assert_eq!(indici(&a.campioni), (0..1000).collect::<Vec<_>>());
    assert_eq!(a.doppioni_identici, (500 - blocco) as usize);
    assert_eq!((a.doppioni_diversi, a.intervallo_diversi), (0, None));
    assert_eq!(marcatori(&a), [blocco, 480]);
    assert_eq!(a.causa, Some(1));
    assert_eq!(
        a.avvisi,
        ["EMG000.CSV: 1 riga illeggibile o tagliata a metà, scartata."]
    );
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
    assert!(
        a.avvisi[0].contains("valori diversi") && a.avvisi[0].contains("210"),
        "{}",
        a.avvisi[0]
    );
}

#[test]
fn buco_tra_i_file_e_nomi_in_ordine_inverso() {
    // Il secondo file ha il nome più basso: il logger ha riusato un numero libero.
    let primo = letto("EMG007.CSV", &file(1, 1, 0..300));
    let terzo = letto("EMG003.CSV", &file(1, 1, 60_000..60_300));
    let secondo = letto("EMG002.CSV", &file(1, 1, 30_000..30_300));
    // Nessun campione ripetuto: causa e tempi non bastano, restano tre accensioni.
    let a = ricomponi(&[&secondo, &terzo, &primo]);
    let inizi: Vec<u32> = a.iter().map(|a| a.campioni[0].campione).collect();
    assert_eq!(inizi, [30_000, 60_000, 0]);
    assert!(a.iter().all(|a| a.campioni.len() == 300));
}

#[test]
fn errore_nel_primo_blocco() {
    let (primo, secondo) = guasto(1, 1, 0..1000, 50);
    let primo = letto("EMG000.CSV", &primo);
    let secondo = letto("EMG001.CSV", &secondo);
    assert_eq!(secondo.campioni[0].campione, 0);
    let a = una(&[&primo, &secondo]);
    assert_eq!(
        (a.campioni.len(), a.doppioni_identici, a.doppioni_diversi),
        (1000, 50, 0)
    );
}

#[test]
fn contatori_da_zero_con_valori_diversi_sono_un_riavvio() {
    let primo = letto("EMG000.CSV", &file(1, 1, 0..300));
    let secondo = letto("EMG001.CSV", &file(2, 1, 0..300));
    let a = ricomponi(&[&primo, &secondo]);
    assert_eq!(a.len(), 2);
    assert_eq!((a[0].campioni.len(), a[1].campioni.len()), (300, 300));
    assert_eq!(a[1].campioni[0].mv, mv(2, 0));
    assert_eq!(a[0].doppioni_diversi + a[1].doppioni_diversi, 0);
}

#[test]
fn una_ripartenza_con_causa_o_tempi_diversi_non_si_unisce() {
    let primo = letto("EMG000.CSV", &file(1, 1, 0..300));
    let altra_causa = letto("EMG001.CSV", &file(1, 5, 1000..1300));
    assert_eq!(ricomponi(&[&primo, &altra_causa]).len(), 2);
    // Stessa causa, ma il tempo non segue il campione (oltre 1 s di scarto).
    let tempi = |ritardo: u32| {
        let mut testo = intestazione(1000, 1);
        for i in 1000..1300 {
            testo += &format!("{i},{},{}\n", tempo(i) + ritardo, mv(1, i));
        }
        letto("EMG001.CSV", &testo)
    };
    assert_eq!(ricomponi(&[&primo, &tempi(1001)]).len(), 2);
    assert_eq!(ricomponi(&[&primo, &tempi(1000)]).len(), 2);
}

#[test]
fn tra_due_accensioni_uguali_vale_quella_che_il_file_ripete() {
    // Due accensioni con la stessa causa hanno tempi compatibili: decidono i campioni ripetuti.
    let prima = letto("EMG000.CSV", &file(1, 5, 0..600));
    let dopo = letto("EMG001.CSV", &file(2, 5, 0..560));
    let ripresa = letto("EMG002.CSV", &file(1, 5, 550..900));
    let a = ricomponi(&[&prima, &dopo, &ripresa]);
    assert_eq!(a.len(), 2);
    assert_eq!((a[0].campioni.len(), a[0].doppioni_identici), (900, 50));
    // Senza campioni in comune non si indovina: la ripresa resta a sé.
    let ripresa = letto("EMG002.CSV", &file(1, 5, 620..900));
    let a = ricomponi(&[&prima, &dopo, &ripresa]);
    let lunghezze: Vec<usize> = a.iter().map(|a| a.campioni.len()).collect();
    assert_eq!(lunghezze, [600, 560, 280]);
}

#[test]
fn avvio_assente_accensione_a_se_con_avviso() {
    let primo = letto("EMG000.CSV", &file(1, 1, 0..300));
    let muto = file(1, 1, 300..600).replace(&evento("avvio", 300, 1), "");
    let muto = letto("EMG001.CSV", &muto);
    let a = ricomponi(&[&primo, &muto]);
    assert_eq!(a.len(), 2);
    assert_eq!(a[1].causa, None);
    assert!(a[1].avvisi[0].contains("EMG001.CSV") && a[1].avvisi[0].contains("avvio"));
}

#[test]
fn file_con_la_sola_intestazione_valido_con_avviso() {
    let vuoto = letto("EMG001.CSV", &intestazione(0, 1));
    let a = una(&[&vuoto]);
    assert!(a.campioni.is_empty());
    assert_eq!(a.avvisi, ["EMG001.CSV: nessun campione."]);
    // Senza campioni in comune non si può dire che sia la stessa accensione.
    let pieno = letto("EMG000.CSV", &file(1, 1, 0..300));
    assert_eq!(ricomponi(&[&pieno, &vuoto]).len(), 2);
}

fn proposta(file: &[(&str, String)]) -> Vec<Vec<usize>> {
    let file: Vec<FileLogger> = file.iter().map(|(n, t)| letto(n, t)).collect();
    proponi(&file)
}

#[test]
fn riavvio_con_causa_1_propone_una_registrazione_nuova() {
    let file = [
        ("EMG000.CSV", file(1, 1, 0..300)),
        ("EMG001.CSV", file(2, 1, 0..300)),
    ];
    assert_eq!(proposta(&file), [vec![0], vec![1]]);
}

#[test]
fn riavvio_con_altre_cause_propone_la_stessa_notte() {
    let file = [
        ("EMG002.CSV", file(3, 9, 0..300)),
        ("EMG000.CSV", file(1, 1, 0..300)),
        ("EMG001.CSV", file(2, 5, 0..300)),
        ("EMG1000.CSV", file(4, 1, 0..300)),
    ];
    // I gruppi seguono i nomi, anche oltre 999.
    assert_eq!(proposta(&file), [vec![1, 2, 0], vec![3]]);
}

#[test]
fn stessa_accensione_in_una_registrazione_anche_con_nomi_inversi_e_un_riavvio_in_mezzo() {
    // La ripresa riscrive il blocco fallito: è così che si riconosce tra accensioni uguali.
    let (primo, ripresa) = guasto(1, 1, 0..600, 400);
    assert!(
        letto("EMG002.CSV", &ripresa).campioni[0].campione < 400,
        "serve un campione ripetuto"
    );
    let file = [
        ("EMG009.CSV", primo),
        ("EMG002.CSV", ripresa),
        ("EMG005.CSV", file(2, 1, 0..300)),
    ];
    assert_eq!(proposta(&file), [vec![1, 0], vec![2]]);
}

#[test]
fn avvio_assente_propone_una_registrazione_nuova() {
    let muto = file(2, 5, 0..300).replace(&evento("avvio", 0, 5), "");
    let file = [("EMG000.CSV", file(1, 1, 0..300)), ("EMG001.CSV", muto)];
    assert_eq!(proposta(&file), [vec![0], vec![1]]);
    assert_eq!(proposta(&[]), Vec::<Vec<usize>>::new());
}

#[test]
fn file_spostato_a_mano_e_ricomposto() {
    let primo = letto("EMG000.CSV", &file(1, 1, 0..300));
    let ripresa = letto("EMG001.CSV", &file(1, 1, 250..600));
    let altro = letto("EMG002.CSV", &file(2, 9, 0..300));
    // Tolto il primo file, la ripresa resta leggibile da sola o accanto a un altro avvio.
    assert_eq!(una(&[&ripresa]).campioni.len(), 350);
    assert_eq!(ricomponi(&[&ripresa, &altro]).len(), 2);
    assert_eq!(una(&[&ripresa, &primo]).campioni.len(), 600);
}

const ORA: i64 = 1_768_500_000_000;

/// Inizio e scostamento di un'accensione con questi campioni e questi `ora_mac`.
fn ora_di(campioni: &[std::ops::Range<u32>], ora_mac: &[(u32, i64)]) -> (Option<i64>, Option<i64>) {
    let mut testo = intestazione(0, 1);
    for &(campione, ora) in ora_mac {
        testo += &evento("ora_mac", campione, ora);
    }
    for tratto in campioni {
        testo += &righe(1, tratto.clone());
    }
    let file = letto("EMG000.CSV", &testo);
    let a = una(&[&file]);
    (a.inizio_ms, a.scostamento_ms)
}

#[test]
#[allow(clippy::single_range_in_vec_init)] // è un elenco di tratti
fn ora_mac_assente_e_ripetuta() {
    let tutti = [0..3000];
    assert_eq!(ora_di(&tutti, &[]), (None, None));
    assert_eq!(ora_di(&tutti, &[(1000, ORA)]), (Some(ORA - 10_000), None));
    // Vale la prima; l'ultima dice solo di quanto si discosta.
    let ripetute = [(2000, ORA + 9_000), (1000, ORA), (2500, ORA + 16_800)];
    assert_eq!(ora_di(&tutti, &ripetute), (Some(ORA - 10_000), Some(1_800)));
    assert_eq!(
        ora_di(&tutti, &[(1000, ORA), (2000, ORA + 9_500)]).1,
        Some(-500)
    );
}

#[test]
#[allow(clippy::single_range_in_vec_init)] // è un elenco di tratti
fn ora_mac_su_un_campione_che_manca() {
    // Perso: vale il successivo (il 200), con 500 ms in più.
    let con_buco = [0..100, 200..300];
    assert_eq!(ora_di(&con_buco, &[(150, ORA)]), (Some(ORA - 1_500), None));
    // Oltre l'ultimo: vale l'ultimo presente (il 99), con 510 ms in meno.
    assert_eq!(ora_di(&[0..100], &[(150, ORA)]), (Some(ORA - 1_500), None));
    assert_eq!(ora_di(&[], &[(150, ORA)]), (None, None));
}

#[test]
fn ora_mac_nel_secondo_file_vale_per_l_accensione_e_non_per_il_riavvio() {
    let primo = letto("EMG000.CSV", &file(1, 1, 0..300));
    let secondo = letto(
        "EMG001.CSV",
        &(file(1, 1, 250..600) + &evento("ora_mac", 500, ORA)),
    );
    let riavvio = letto("EMG002.CSV", &file(2, 5, 0..300));
    let a = ricomponi(&[&primo, &secondo, &riavvio]);
    assert_eq!(a[0].inizio_ms, Some(ORA - 5_000));
    assert_eq!(a[1].inizio_ms, None);
}

#[test]
fn ora_ntp_vale_al_posto_di_ora_mac() {
    let con = |eventi: &str| {
        let testo = intestazione(0, 1) + eventi + &righe(1, 0..3000);
        una(&[&letto("EMG000.CSV", &testo)])
    };
    let a = con(&evento("ora_ntp", 1000, ORA));
    assert_eq!((a.inizio_ms, a.scostamento_ms), (Some(ORA - 10_000), None));
    // `ora_mac` viene prima e non conta, nemmeno per lo scostamento.
    let a = con(&(evento("ora_mac", 0, ORA + 50_000)
        + &evento("ora_ntp", 2000, ORA + 11_800)
        + &evento("ora_ntp", 1000, ORA)
        + &evento("ora_mac", 2500, ORA + 90_000)));
    assert_eq!(
        (a.inizio_ms, a.scostamento_ms),
        (Some(ORA - 10_000), Some(1_800))
    );
}

#[test]
fn elettrodi_staccati_per_ore_e_cambio_ora_legale() {
    // Due ore a 2750 mV a cavallo del cambio d'ora (25/10/2026, 01:00 UTC): nessun buco,
    // nessun campione tolto.
    const CAMBIO: i64 = 1_792_890_000_000;
    let mut testo = intestazione(0, 1) + &evento("ora_mac", 0, CAMBIO - 3_600_000);
    testo += &evento("segnale_perso", 0, 2750);
    for i in 0..720_000 {
        testo += &riga(i, 2750);
    }
    let file = letto("EMG000.CSV", &testo);
    let a = una(&[&file]);
    assert_eq!(a.campioni.len(), 720_000);
    assert!(a.campioni.iter().all(|c| c.mv == 2750));
    assert!(a
        .campioni
        .windows(2)
        .all(|c| c[1].tempo_ms - c[0].tempo_ms == 10));
    assert_eq!(a.inizio_ms, Some(CAMBIO - 3_600_000));
    assert_eq!(
        a.eventi
            .iter()
            .filter(|e| e.tipo == "segnale_perso")
            .count(),
        1
    );
    assert!(a.avvisi.is_empty());
}

#[test]
fn evento_scritto_nel_file_prima_del_suo_campione() {
    let primo = letto(
        "EMG000.CSV",
        &(file(1, 1, 0..300) + &evento("marcatore", 300, 0)),
    );
    // Senza campioni ripetuti l'evento resta col suo indice nel file in cui è scritto.
    let secondo = letto("EMG001.CSV", &file(1, 1, 300..600));
    let a = ricomponi(&[&primo, &secondo]);
    assert_eq!(a.len(), 2);
    assert_eq!(marcatori(&a[0]), [300]);
    // Con un campione ripetuto l'evento si trova sul suo campione.
    let secondo = letto("EMG001.CSV", &file(1, 1, 299..600));
    let a = una(&[&primo, &secondo]);
    assert_eq!(marcatori(&a), [300]);
    assert_eq!(a.campioni.len(), 600);
}

#[test]
fn notte_sintetica_completa() {
    let file = notte(7);
    let letti: Vec<FileLogger> = file.iter().map(|(n, t)| letto(n, t)).collect();
    assert_eq!(proponi(&letti), [vec![0, 1, 2]]);
    let a = ricomponi(&letti.iter().collect::<Vec<_>>());
    assert_eq!(a.len(), 2);
    assert!(a[0].doppioni_identici > 0 && a[0].doppioni_diversi == 0);
    // Mezz'ora, meno il secondo di campioni persi.
    assert_eq!(
        (a[0].campioni.len(), a[1].campioni.len()),
        (179_900, 60_000)
    );
    assert!(a[0].inizio_ms.is_some() && a[1].inizio_ms.is_none());
    for tipo in [
        "marcatore",
        "persi",
        "segnale_perso",
        "segnale_ok",
        "ora_mac",
    ] {
        assert!(a[0].eventi.iter().any(|e| e.tipo == tipo), "{tipo}");
    }
    assert!(a[0].campioni.iter().any(|c| c.mv >= 2700));
}

/// Solo a mano: `cargo test --release --locked --test logger -- --ignored --nocapture`.
#[test]
#[ignore]
fn tempo_di_lettura_di_otto_ore() {
    let testo = file(1, 1, 0..2_880_000);
    let inizio = std::time::Instant::now();
    let letti = [letto("EMG000.CSV", &testo)];
    let lettura = inizio.elapsed();
    assert_eq!(proponi(&letti), [vec![0]]);
    let a = una(&[&letti[0]]);
    assert_eq!(a.campioni.len(), 2_880_000);
    println!(
        "lettura {lettura:?}, con proposta e ricomposizione {:?}",
        inizio.elapsed()
    );
}

#[test]
fn ripresa_con_campioni_in_maggioranza_diversi_non_si_unisce() {
    // Una notte intera e la sola ripresa di un'altra, con la stessa causa: qualche valore
    // coincide per caso, ma la maggior parte no.
    assert!((2000..3000).any(|i| mv(1, i) == mv(2, i)));
    let notte_1 = ("EMG000.CSV", file(1, 1, 0..3000));
    let ripresa = ("EMG001.CSV", file(2, 1, 2000..3000));
    assert_eq!(proposta(&[notte_1, ripresa]), [vec![0], vec![1]]);
    // La ripresa va alla seconda notte, anche se la prima finisce più vicino.
    let prima = letto("EMG000.CSV", &file(1, 1, 0..2050));
    let seconda = letto("EMG001.CSV", &file(2, 1, 0..1000));
    let ripresa = letto("EMG002.CSV", &file(2, 1, 2000..3000));
    let a = ricomponi(&[&prima, &seconda, &ripresa]);
    // Non ripete nulla della seconda notte: resta a sé.
    let lunghezze: Vec<usize> = a.iter().map(|a| a.campioni.len()).collect();
    assert_eq!(lunghezze, [2050, 1000, 1000]);
    // Con un blocco ripetuto va alla seconda notte, non alla prima.
    let ripresa = letto("EMG002.CSV", &file(2, 1, 950..3000));
    let a = ricomponi(&[&prima, &seconda, &ripresa]);
    assert_eq!(a.len(), 2);
    assert_eq!((a[0].campioni.len(), a[1].campioni.len()), (2050, 3000));
    assert_eq!(a[0].doppioni_diversi + a[1].doppioni_diversi, 0);
}

#[test]
fn senza_campioni_ripetuti_non_si_unisce() {
    let primo = letto("EMG000.CSV", &file(1, 1, 0..300));
    let dopo_un_buco = letto("EMG001.CSV", &file(1, 1, 1000..1300));
    assert_eq!(ricomponi(&[&primo, &dopo_un_buco]).len(), 2);
    // Con un campione ripetuto identico l'unione è provata.
    let ripresa = letto("EMG001.CSV", &file(1, 1, 299..600));
    assert!(una(&[&primo, &ripresa]).avvisi.is_empty());
}

#[test]
fn seconda_riga_sbagliata_non_fa_perdere_la_prima() {
    let testo = intestazione(500, 1) + &righe(1, 500..501) + "5,6050,1380\n" + &righe(1, 502..504);
    let file = letto("EMG000.CSV", &testo);
    assert_eq!(indici(&file.campioni), [500, 502, 503]);
    assert_eq!(file.scartate, 1);
}

#[test]
fn un_file_senza_campioni_non_sposta_la_notte_del_riavvio() {
    let file = [
        ("EMG000.CSV", file(1, 1, 0..300)),
        ("EMG001.CSV", intestazione(0, 1)),
        ("EMG002.CSV", file(3, 5, 0..300)),
    ];
    assert_eq!(proposta(&file), [vec![0, 2], vec![1]]);
}

#[test]
fn ora_mac_lontano_dai_campioni_avvisa() {
    let avvisi = |campione: u32| {
        let testo =
            intestazione(0, 1) + &righe(1, 10_000..10_300) + &evento("ora_mac", campione, ORA);
        una(&[&letto("EMG000.CSV", &testo)]).avvisi
    };
    // Il buffer del logger è di 4096 campioni: fino al doppio non si avvisa.
    assert!(avvisi(10_299 + 8192).is_empty());
    assert!(avvisi(10_000 - 8192).is_empty());
    for campione in [10_299 + 8193, 10_000 - 8193] {
        let a = avvisi(campione);
        assert_eq!(a.len(), 1, "{a:?}");
        assert!(
            a[0].contains("ora del Mac") && a[0].contains(&campione.to_string()),
            "{a:?}"
        );
    }
}

#[test]
fn ora_ntp_non_valida_scartata_e_lontana_avvisa() {
    // Un valore non valido si scarta e si conta: resta l'ora del Mac.
    for valore in ["domani", "-1", "100000000000000"] {
        let testo = intestazione(0, 1)
            + &evento("ora_mac", 0, ORA)
            + &format!("# evento,ora_ntp,0,{valore}\n")
            + &righe(1, 0..300);
        let file = letto("EMG000.CSV", &testo);
        assert_eq!(file.scartate, 1, "{valore}");
        assert_eq!(una(&[&file]).inizio_ms, Some(ORA), "{valore}");
    }
    // L'avviso vale per gli eventi usati e nomina la fonte.
    let testo = intestazione(0, 1)
        + &righe(1, 10_000..10_300)
        + &evento("ora_mac", 0, ORA)
        + &evento("ora_ntp", 30_000, ORA);
    let a = una(&[&letto("EMG000.CSV", &testo)]).avvisi;
    assert_eq!(a.len(), 1, "{a:?}");
    assert!(
        a[0].contains("ora da internet") && a[0].contains("30000"),
        "{a:?}"
    );
}

#[test]
fn evento_con_il_commento_rovinato_contato() {
    let testo = file(1, 1, 0..3) + "# evemto,ora_mac,2,1768500000000\n";
    let letto = letto("EMG000.CSV", &testo);
    // Le righe di intestazione, vere, non si contano.
    assert_eq!(letto.scartate, 1);
    assert_eq!(letto.campioni.len(), 3);
}

#[test]
fn oltre_230_campioni_in_comune_non_e_una_riscrittura() {
    let quante = |a: String, b: String| {
        ricomponi(&[&letto("EMG000.CSV", &a), &letto("EMG001.CSV", &b)]).len()
    };
    // In 2048 byte non stanno più di 230 righe.
    let primo = file(1, 1, 0..1000);
    assert_eq!(quante(primo.clone(), file(1, 1, 770..1200)), 1);
    assert_eq!(quante(primo, file(1, 1, 769..1200)), 2);
    // Anche quando il file nuovo riparte da zero.
    assert_eq!(quante(file(1, 1, 0..230), file(1, 1, 0..600)), 1);
    assert_eq!(quante(file(1, 1, 0..231), file(1, 1, 0..600)), 2);
}

#[test]
fn errori_ripetuti_nel_primo_blocco_contano_ogni_campione_una_volta() {
    let file = [
        letto("EMG000.CSV", &file(1, 1, 0..140)),
        letto("EMG001.CSV", &file(1, 1, 0..150)),
        letto("EMG002.CSV", &file(1, 1, 0..600)),
    ];
    let a = una(&[&file[0], &file[1], &file[2]]);
    assert_eq!(a.campioni.len(), 600);
}

#[test]
fn la_copia_di_un_file_si_unisce_anche_se_lunga() {
    for inizio in [0, 5000] {
        let primo = letto("EMG000.CSV", &file(1, 1, inizio..inizio + 1000));
        let copia = letto("EMG001.CSV", &file(1, 1, inizio..inizio + 1000));
        let a = una(&[&primo, &copia]);
        assert_eq!((a.campioni.len(), a.doppioni_identici), (1000, 1000));
    }
}

#[test]
fn accensione_senza_inizio_avvisa() {
    let primo = letto("EMG000.CSV", &file(1, 1, 0..300));
    let senza_prova = letto("EMG001.CSV", &file(1, 1, 1000..1300));
    let a = ricomponi(&[&primo, &senza_prova]);
    assert!(a[0].avvisi.is_empty());
    assert_eq!(a[1].avvisi.len(), 1, "{:?}", a[1].avvisi);
    let avviso = &a[1].avvisi[0];
    assert!(
        avviso.contains("EMG001.CSV") && avviso.contains("inizio") && avviso.contains("controll"),
        "{avviso}"
    );
}

/// Solo a mano, come sopra: la proposta con molti file.
#[test]
#[ignore]
fn tempo_della_proposta_con_molti_file() {
    let misura = |cosa: &str, file: Vec<FileLogger>, attese: usize| {
        let inizio = std::time::Instant::now();
        let gruppi = proponi(&file);
        println!("{cosa}: proponi {:?}", inizio.elapsed());
        assert_eq!(gruppi.len(), attese);
    };
    let molti = |quanti: u64, campioni: std::ops::Range<u32>| -> Vec<FileLogger> {
        (0..quanti)
            .map(|n| {
                let testo = file(n + 1, 1, campioni.clone());
                letto(&format!("EMG{n:03}.CSV"), &testo)
            })
            .collect()
    };
    misura("10 notti di 8 ore", molti(10, 0..2_880_000), 10);
    misura("1000 file da zero", molti(1000, 0..300), 1000);
    // Il caso peggiore: riprese sugli stessi indici, tutte da confrontare tra loro.
    misura("1000 riprese", molti(1000, 1000..1300), 1000);
}

/// Quante accensioni dà una notte 0..300 (causa 1) con un secondo file.
fn con_la_notte(secondo: String) -> usize {
    let primo = letto("EMG000.CSV", &file(1, 1, 0..300));
    ricomponi(&[&primo, &letto("EMG001.CSV", &secondo)]).len()
}

#[test]
fn campioni_ripetuti_con_causa_diversa_non_si_uniscono() {
    assert_eq!(con_la_notte(file(1, 1, 250..600)), 1);
    assert_eq!(con_la_notte(file(1, 5, 250..600)), 2);
}

#[test]
fn campioni_ripetuti_per_lo_piu_diversi_non_si_uniscono() {
    // Qualcuno coincide, meno di 230 in comune: decide solo la maggioranza.
    assert!((250..300).any(|i| mv(1, i) == mv(2, i)));
    assert_eq!(con_la_notte(file(2, 1, 250..600)), 2);
}

#[test]
fn ripartendo_da_zero_i_campioni_in_comune_devono_essere_tutti_identici() {
    assert_eq!(con_la_notte(file(1, 1, 0..200)), 1);
    let diverso = file(1, 1, 0..200).replace(&riga(10, mv(1, 10)), &riga(10, 1000));
    assert_eq!(con_la_notte(diverso), 2);
}

#[test]
fn tra_due_accensioni_provate_vale_quella_con_piu_campioni_identici() {
    // La prima notte coincide per caso nel solo campione 950, la seconda in 50.
    let prima = file(1, 1, 0..951).replace(&riga(950, mv(1, 950)), &riga(950, mv(2, 950)));
    let prima = letto("EMG000.CSV", &prima);
    let seconda = letto("EMG001.CSV", &file(2, 1, 0..1000));
    let ripresa = letto("EMG002.CSV", &file(2, 1, 950..1300));
    let lunghezze =
        |a: Vec<Accensione>| -> Vec<usize> { a.iter().map(|a| a.campioni.len()).collect() };
    assert_eq!(
        lunghezze(ricomponi(&[&prima, &seconda, &ripresa])),
        [951, 1300]
    );
    // A pari campioni identici vale quella senza campioni diversi.
    let rovinata = file(2, 1, 0..1000).replace(&riga(960, mv(2, 960)), &riga(960, 1000));
    let intera = file(2, 1, 0..1000).replace(&riga(960, mv(2, 960)), "");
    let a = ricomponi(&[
        &letto(
            "EMG000.CSV",
            &rovinata.replace(&riga(5, mv(2, 5)), &riga(5, 1000)),
        ),
        &letto("EMG001.CSV", &intera),
        &ripresa,
    ]);
    assert_eq!(lunghezze(a), [1000, 1300]);
}

#[test]
fn copia_incompleta_di_un_file_avvisa_senza_unire() {
    let avvisi = |altro: String| {
        let intero = letto("EMG000.CSV", &file(1, 1, 0..1000));
        let a = ricomponi(&[&intero, &letto("EMG001.CSV", &altro)]);
        assert_eq!(a.len(), 2);
        assert!(a[0].avvisi.is_empty(), "{:?}", a[0].avvisi);
        a[1].avvisi.clone()
    };
    let copia = avvisi(file(1, 1, 0..500));
    assert_eq!(copia.len(), 1, "{copia:?}");
    assert!(copia[0].contains("EMG001.CSV") && copia[0].contains("copia incompleta"));
    // Un'altra causa, un valore diverso o nessun campione: non è una copia.
    assert!(avvisi(file(1, 5, 0..500)).is_empty());
    let diverso = file(1, 1, 0..500).replace(&riga(400, mv(1, 400)), &riga(400, 1000));
    assert!(avvisi(diverso).is_empty());
    assert_eq!(avvisi(intestazione(0, 1)), ["EMG001.CSV: nessun campione."]);
}

#[test]
fn ogni_accensione_dice_da_quali_file_viene() {
    let letti: Vec<_> = notte(1).iter().map(|(n, t)| letto(n, t)).collect();
    let a = ricomponi(&letti.iter().rev().collect::<Vec<_>>());
    let file: Vec<_> = a.iter().map(|a| a.file.clone()).collect();
    assert_eq!(file, [vec!["EMG000.CSV", "EMG001.CSV"], vec!["EMG002.CSV"]]);
}
