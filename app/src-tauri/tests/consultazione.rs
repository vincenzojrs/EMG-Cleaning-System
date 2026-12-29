// La consultazione, su cartelle temporanee create come quelle vere e dati sintetici.
mod sintetico;

use emgpap::consultazione::{Ampiezza, Consultazione, Grafico};
use emgpap::sessione::{crea, impronta, Accensione, Esito, Originale, Origine, Sessione};
use jiff::tz::TimeZone;
use sintetico::*;
use std::fs;
use std::path::{Path, PathBuf};

/// 15 gennaio 2026 alle 18:59:30 a Roma: l'inizio della notte sintetica.
const INIZIO: i64 = 1_768_499_970_000;

/// Un'accensione: i suoi file e l'ora del primo campione.
type Gruppo = (Vec<(String, String)>, i64);

fn roma() -> Consultazione {
    Consultazione::new(TimeZone::get("Europe/Rome").unwrap())
}

/// Crea la sessione nella cartella `sessioni` di `prova` e ne restituisce il nome.
fn salva(prova: &Path, fuso: &str, origine: Origine, gruppi: &[Gruppo]) -> String {
    let (sorgenti, sessioni) = (prova.join("sd"), prova.join("sessioni"));
    fs::create_dir_all(&sorgenti).unwrap();
    fs::create_dir_all(&sessioni).unwrap();
    let mut s = Sessione {
        app: "0.1.0".into(),
        fuso: fuso.into(),
        originali: Vec::new(),
        accensioni: Vec::new(),
    };
    for (files, inizio) in gruppi {
        for (nome, testo) in files {
            let percorso = sorgenti.join(nome);
            fs::write(&percorso, testo).unwrap();
            s.originali.push(Originale {
                percorso,
                nome: nome.clone(),
                byte: testo.len() as u64,
                sha256: impronta(testo.as_bytes()),
            });
        }
        s.accensioni.push(Accensione {
            file: files.iter().map(|f| f.0.clone()).collect(),
            causa: Some(1),
            inizio_ms: Some(*inizio),
            origine: Some(origine),
        });
    }
    assert_eq!(crea(&sessioni, &s), Ok(Esito::Creata));
    s.nome().unwrap()
}

fn un_file(nome: &str, testo: String, inizio: i64) -> Gruppo {
    (vec![(nome.into(), testo)], inizio)
}

/// Salva e apre una sessione di Roma.
fn aperta(nome: &str, gruppi: &[Gruppo]) -> Consultazione {
    let prova = cartella_di_prova(nome);
    let sessione = salva(&prova, "Europe/Rome", Origine::Mac, gruppi);
    let mut c = roma();
    c.apri(&prova.join("sessioni"), &sessione).unwrap();
    c
}

/// La notte sintetica: mezz'ora con 1 s perso, poi un riavvio 230 s dopo, di 10 minuti.
fn la_notte() -> Vec<Gruppo> {
    let mut file = notte(1);
    let riavvio = file.split_off(2);
    vec![(file, INIZIO), (riavvio, INIZIO + 2_030_000)]
}

/// Un file con i valori dati, uno ogni 10 ms.
fn valori(mv: impl IntoIterator<Item = i16>) -> String {
    intestazione(0, 1) + &(0..).zip(mv).map(|(i, mv)| riga(i, mv)).collect::<String>()
}

fn punti(g: &Grafico) -> Vec<[f64; 3]> {
    g.tratti.concat()
}

#[test]
fn l_elenco_mette_la_piu_recente_in_alto() {
    let prova = cartella_di_prova("cons_elenco");
    let sessioni = prova.join("sessioni");
    let breve = |nome: &str, inizio| un_file(nome, file(1, 1, 0..6000), inizio);
    let vecchia = salva(
        &prova,
        "Europe/Rome",
        Origine::Mac,
        &[breve("EMG000.CSV", INIZIO)],
    );
    let a_mano = salva(
        &prova,
        "Europe/Rome",
        Origine::Mano,
        &[breve("EMG001.CSV", INIZIO + 86_400_000)],
    );
    fs::create_dir(sessioni.join("EMGPAP-rotta")).unwrap();
    fs::write(sessioni.join("EMGPAP-rotta/sessione.json"), "{").unwrap();
    let mut c = roma();
    c.apri(&sessioni, &vecchia).unwrap();
    let elenco = c.elenco(Some(&sessioni));
    assert_eq!(elenco.errore, None);
    let righe: Vec<_> = elenco
        .sessioni
        .iter()
        .map(|r| {
            (
                r.nome.as_str(),
                r.titolo.as_str(),
                r.inizio.as_str(),
                r.durata.as_str(),
                r.ora_a_mano,
                r.motivo.is_some(),
                r.aperta,
            )
        })
        .collect();
    assert_eq!(
        righe,
        [
            (
                a_mano.as_str(),
                "Notte tra 16 e 17 gennaio 2026",
                "18:59:30",
                "1 min",
                true,
                false,
                false
            ),
            (
                vecchia.as_str(),
                "Notte tra 15 e 16 gennaio 2026",
                "18:59:30",
                "1 min",
                false,
                false,
                true
            ),
            ("EMGPAP-rotta", "EMGPAP-rotta", "-", "-", false, true, false),
        ]
    );
}

#[test]
fn senza_cartella_o_senza_sessioni_l_elenco_e_vuoto() {
    let prova = cartella_di_prova("cons_vuoto");
    for cartella in [None, Some(prova.clone()), Some(prova.join("manca"))] {
        let elenco = roma().elenco(cartella.as_deref());
        assert!(elenco.sessioni.is_empty() && elenco.errore.is_none());
    }
    fs::write(prova.join("file"), "x").unwrap();
    assert!(roma().elenco(Some(&prova.join("file"))).errore.is_some());
}

#[test]
fn aprendo_la_notte_si_leggono_soltanto_gli_originali() {
    let prova = cartella_di_prova("cons_apre");
    let sessioni = prova.join("sessioni");
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &la_notte());
    let leggi = || -> Vec<(PathBuf, Vec<u8>)> {
        let dir = sessioni.join(&nome);
        ["sessione.json", "annotations.csv", "decisioni.json"]
            .into_iter()
            .map(String::from)
            .chain((0..3).map(|n| format!("originali/EMG{n:03}.CSV")))
            .map(|f| (dir.join(&f), fs::read(dir.join(&f)).unwrap()))
            .collect()
    };
    let prima = leggi();
    let mut c = roma();
    assert!(c.aperta().is_none());
    assert!(c.grafico(Ampiezza::Notte, None, 1000).is_err());
    c.apri(&sessioni, &nome).unwrap();
    c.grafico(Ampiezza::Notte, None, 1000).unwrap();
    assert_eq!(leggi(), prima);
    let a = c.aperta().unwrap();
    assert_eq!(
        (a.titolo.as_str(), a.inizio.as_str(), a.durata.as_str()),
        ("Notte tra 15 e 16 gennaio 2026", "18:59", "43 min")
    );
    assert_eq!(c.elenco(Some(&sessioni)).sessioni[0].durata, "43 min");
    // Un'apertura fallita lascia quella di prima.
    assert!(c.apri(&sessioni, "../sessioni").is_err());
    assert_eq!(c.aperta().unwrap().durata, "43 min");
    c.chiudi();
    assert!(c.aperta().is_none() && c.grafico(Ampiezza::Notte, None, 1000).is_err());
}

#[test]
fn le_tre_ampiezze_stanno_dentro_la_notte() {
    let c = aperta("cons_ampiezze", &la_notte());
    let tutta = c.grafico(Ampiezza::Notte, None, 1000).unwrap();
    assert_eq!((tutta.da_ms, tutta.a_ms), (INIZIO, INIZIO + 2_630_000));
    assert_eq!((tutta.indietro, tutta.avanti), (None, None));
    assert!(tutta.dieci_minuti && tutta.dieci_secondi);
    assert_eq!(tutta.vedi, "Stai vedendo: dalle 18:59 alle 19:43.");
    assert_eq!(tutta.fuso.as_deref(), Some("Europe/Rome"));

    let centro = Some(INIZIO + 900_000);
    let dieci = c.grafico(Ampiezza::Minuti, centro, 1000).unwrap();
    assert_eq!(
        (dieci.da_ms, dieci.a_ms),
        (INIZIO + 600_000, INIZIO + 1_200_000)
    );
    assert_eq!(dieci.vedi, "Stai vedendo: dalle 19:09 alle 19:19.");
    // Mezza schermata avanti e indietro.
    assert_eq!(dieci.indietro, Some(INIZIO + 600_000));
    assert_eq!(dieci.avanti, Some(INIZIO + 1_200_000));

    let secondi = c.grafico(Ampiezza::Secondi, centro, 1000).unwrap();
    assert_eq!(
        (secondi.da_ms, secondi.a_ms),
        (INIZIO + 895_000, INIZIO + 905_000)
    );
    assert_eq!(secondi.vedi, "Stai vedendo: dalle 19:14:25 alle 19:14:35.");
    assert!(secondi.tacche.iter().any(|t| t.testo == "19:14:30"));
}

#[test]
fn ai_bordi_l_intervallo_si_ferma_e_i_comandi_si_spengono() {
    let c = aperta("cons_bordi", &la_notte());
    let primo = c.grafico(Ampiezza::Minuti, Some(INIZIO), 1000).unwrap();
    assert_eq!((primo.da_ms, primo.indietro), (INIZIO, None));
    let dopo = c.grafico(Ampiezza::Minuti, primo.avanti, 1000).unwrap();
    assert_eq!(dopo.da_ms, INIZIO + 300_000);
    let ultimo = c.grafico(Ampiezza::Minuti, Some(i64::MAX), 1000).unwrap();
    assert_eq!((ultimo.a_ms, ultimo.avanti), (INIZIO + 2_630_000, None));
    let prima = c.grafico(Ampiezza::Minuti, ultimo.indietro, 1000).unwrap();
    assert_eq!(prima.a_ms, INIZIO + 2_330_000);
    let presto = c.grafico(Ampiezza::Secondi, Some(i64::MIN), 1000).unwrap();
    assert_eq!(presto.da_ms, INIZIO);
}

#[test]
fn una_notte_piu_corta_dell_ampiezza_spegne_il_pulsante() {
    let c = aperta(
        "cons_corta",
        &[un_file("EMG000.CSV", file(1, 1, 0..6000), INIZIO)],
    );
    let g = c.grafico(Ampiezza::Minuti, None, 1000).unwrap();
    assert_eq!(g.ampiezza, Ampiezza::Notte);
    assert_eq!((g.da_ms, g.a_ms), (INIZIO, INIZIO + 60_000));
    assert!(!g.dieci_minuti && g.dieci_secondi);
}

#[test]
fn una_notte_a_cavallo_del_cambio_d_ora() {
    // 02:59:30 dell'ora legale; un minuto dopo sono le 02:00:30 solari.
    let inizio = 1_792_889_970_000;
    let c = aperta(
        "cons_legale",
        &[un_file("EMG000.CSV", file(1, 1, 0..6000), inizio)],
    );
    let tutta = c.grafico(Ampiezza::Notte, None, 1000).unwrap();
    assert_eq!(tutta.vedi, "Stai vedendo: dalle 02:59 alle 02:00.");
    let g = c
        .grafico(Ampiezza::Secondi, Some(inizio + 30_000), 1000)
        .unwrap();
    assert_eq!(g.vedi, "Stai vedendo: dalle 02:59:55 alle 02:00:05.");
}

#[test]
fn un_fuso_non_riconosciuto_usa_quello_del_computer() {
    let prova = cartella_di_prova("cons_fuso");
    let gruppi = [un_file("EMG000.CSV", file(1, 1, 0..6000), INIZIO)];
    let nome = salva(&prova, "Marte/Base", Origine::Mac, &gruppi);
    let mut c = roma();
    c.apri(&prova.join("sessioni"), &nome).unwrap();
    let g = c.grafico(Ampiezza::Notte, None, 1000).unwrap();
    assert_eq!(g.fuso, None);
    assert_eq!(g.vedi, "Stai vedendo: dalle 18:59 alle 19:00.");
}

#[test]
fn i_buchi_separano_i_tratti_e_si_contano() {
    let c = aperta("cons_buchi", &la_notte());
    let secondo = c
        .grafico(Ampiezza::Secondi, Some(INIZIO + 1_000_500), 1000)
        .unwrap();
    assert_eq!(secondo.tratti.len(), 2);
    // Nessun campione inventato e nessuno zero.
    assert_eq!(punti(&secondo).len(), 900);
    assert!(punti(&secondo).iter().all(|p| p[1] > 0.0));
    assert_eq!(
        secondo.buchi.as_deref(),
        Some("1 tratto senza campioni in quello che vedi, 1 s in tutto.")
    );
    let tutta = c.grafico(Ampiezza::Notte, None, 4000).unwrap();
    assert_eq!(tutta.tratti.len(), 3);
    assert_eq!(
        tutta.buchi.as_deref(),
        Some("2 tratti senza campioni in quello che vedi, 3 min in tutto.")
    );
    // Dentro il riavvio non c'è niente da disegnare.
    let vuoto = c
        .grafico(Ampiezza::Secondi, Some(INIZIO + 1_900_000), 1000)
        .unwrap();
    assert!(vuoto.tratti.is_empty() && vuoto.scala.is_empty());
    assert_eq!(
        vuoto.buchi.as_deref(),
        Some("1 tratto senza campioni in quello che vedi, 10 s in tutto.")
    );
    let pieno = c
        .grafico(Ampiezza::Secondi, Some(INIZIO + 500_000), 1000)
        .unwrap();
    assert_eq!((pieno.tratti.len(), pieno.buchi), (1, None));
}

#[test]
fn una_riga_scartata_lascia_un_buco() {
    let testo = valori([1380; 3000]).replace(&riga(1500, 1380), "1500,21000,x\n");
    let c = aperta("cons_scartata", &[un_file("EMG000.CSV", testo, INIZIO)]);
    let g = c
        .grafico(Ampiezza::Secondi, Some(INIZIO + 15_000), 1000)
        .unwrap();
    assert_eq!(g.tratti.len(), 2);
    assert_eq!(
        g.buchi.as_deref(),
        Some("1 tratto senza campioni in quello che vedi, meno di 1 s in tutto.")
    );
}

#[test]
fn un_buco_dentro_una_colonna_non_spezza_la_linea() {
    let testo = intestazione(0, 1) + &righe(1, 0..5020) + &righe(1, 5070..10_000);
    let c = aperta("cons_colonna", &[un_file("EMG000.CSV", testo, INIZIO)]);
    // 100 colonne da 1 s: il mezzo secondo mancante sta tutto nella cinquantunesima.
    let tutta = c.grafico(Ampiezza::Notte, None, 100).unwrap();
    assert_eq!((tutta.tratti.len(), punti(&tutta).len()), (1, 100));
    assert!(tutta.buchi.is_some());
    let vicino = c
        .grafico(Ampiezza::Secondi, Some(INIZIO + 50_000), 100)
        .unwrap();
    assert_eq!(vicino.tratti.len(), 2);
}

#[test]
fn la_curva_ridotta_non_perde_lo_scatto() {
    let mv = (0..10_000).map(|i| if i == 4321 { 3000 } else { 1380 });
    let c = aperta("cons_scatto", &[un_file("EMG000.CSV", valori(mv), INIZIO)]);
    let tutta = c.grafico(Ampiezza::Notte, None, 100).unwrap();
    assert_eq!(punti(&tutta).len(), 100);
    assert_eq!(
        punti(&tutta)[43],
        [(INIZIO + 43_000) as f64, 1380.0, 3000.0]
    );
    // A 10 secondi ci sono tutti i campioni, anche con poche colonne.
    let vicino = c
        .grafico(Ampiezza::Secondi, Some(INIZIO + 43_000), 100)
        .unwrap();
    assert_eq!(punti(&vicino).len(), 1000);
}

#[test]
fn la_scala_ha_valori_tondi() {
    let mv = (0..6000).map(|i| 1000 + (i % 431) as i16);
    let c = aperta("cons_scala", &[un_file("EMG000.CSV", valori(mv), INIZIO)]);
    let g = c.grafico(Ampiezza::Notte, None, 1000).unwrap();
    assert_eq!(g.scala, [1000, 1200, 1400, 1600]);
    let c = aperta(
        "cons_costante",
        &[un_file("EMG000.CSV", valori([1380; 6000]), INIZIO)],
    );
    let g = c.grafico(Ampiezza::Notte, None, 1000).unwrap();
    assert_eq!(g.scala, [1379, 1380, 1381]);
}

#[test]
fn i_marcatori_hanno_la_loro_ora() {
    // Il campione 5050 manca: vale l'ora calcolata. Il secondo marcatore è dopo un riavvio.
    let primo = intestazione(0, 1)
        + &evento("marcatore", 2000, 0)
        + &righe(1, 0..5000)
        + &evento("marcatore", 5050, 0)
        + &righe(1, 5100..10_000);
    let secondo = file(2, 5, 0..6000) + &evento("marcatore", 100, 0);
    let c = aperta(
        "cons_marcatori",
        &[
            un_file("EMG000.CSV", primo, INIZIO),
            un_file("EMG001.CSV", secondo, INIZIO + 200_000),
        ],
    );
    let tutta = c.grafico(Ampiezza::Notte, None, 1000).unwrap();
    assert_eq!(
        tutta.marcatori,
        [INIZIO + 20_000, INIZIO + 50_500, INIZIO + 201_000]
    );
    let vicino = c
        .grafico(Ampiezza::Secondi, Some(INIZIO + 20_000), 1000)
        .unwrap();
    assert_eq!(vicino.marcatori, [INIZIO + 20_000]);
}

#[test]
fn un_marcatore_oltre_i_campioni_letti_si_vede() {
    let testo = file(1, 1, 0..6000) + &evento("marcatore", 6000, 0) + &evento("marcatore", 6500, 0);
    let c = aperta(
        "cons_marcatori_oltre",
        &[un_file("EMG000.CSV", testo, INIZIO)],
    );
    let attesi = [INIZIO + 60_000, INIZIO + 65_000];
    let tutta = c.grafico(Ampiezza::Notte, None, 1000).unwrap();
    assert_eq!(tutta.marcatori, attesi);
    let fine = c.grafico(Ampiezza::Secondi, Some(i64::MAX), 1000).unwrap();
    assert_eq!(fine.marcatori, attesi);
    // Prima del primo campione, allo stesso modo.
    let testo = intestazione(500, 1) + &evento("marcatore", 100, 0) + &righe(1, 500..6500);
    let c = aperta(
        "cons_marcatore_prima",
        &[un_file("EMG000.CSV", testo, INIZIO)],
    );
    let tutta = c.grafico(Ampiezza::Notte, None, 1000).unwrap();
    assert_eq!(
        (tutta.da_ms, tutta.marcatori),
        (INIZIO - 4000, vec![INIZIO - 4000])
    );
}

/// Un indice rovinato non deve allungare la notte di ore.
#[test]
fn un_marcatore_lontanissimo_non_allunga_la_notte() {
    let testo = file(1, 1, 0..6000) + &evento("marcatore", 4_000_000_000, 0);
    let c = aperta(
        "cons_marcatore_lontano",
        &[un_file("EMG000.CSV", testo, INIZIO)],
    );
    let tutta = c.grafico(Ampiezza::Notte, None, 1000).unwrap();
    assert_eq!((tutta.a_ms, tutta.marcatori), (INIZIO + 60_000, vec![]));
}

#[test]
fn la_prima_creata_si_riapre_dalla_sua_cartella() {
    let (a, b) = (
        cartella_di_prova("cons_creata"),
        cartella_di_prova("cons_altra"),
    );
    let creata = salva(
        &a,
        "Europe/Rome",
        Origine::Mac,
        &[un_file("EMG000.CSV", file(1, 1, 0..6000), INIZIO)],
    );
    let altra = salva(
        &b,
        "Europe/Rome",
        Origine::Mac,
        &[un_file("EMG001.CSV", file(1, 1, 0..12_000), INIZIO)],
    );
    let mut c = roma();
    assert!(c.riapri_creata().is_err());
    c.apri_creata(&a.join("sessioni"), &creata).unwrap();
    // Cambiata la cartella di lavoro, se ne apre un'altra.
    c.apri(&b.join("sessioni"), &altra).unwrap();
    c.riapri_creata().unwrap();
    assert_eq!(c.aperta().unwrap().durata, "1 min");
    // Con il controllo delle impronte, e la sessione di prima resta.
    c.apri(&b.join("sessioni"), &altra).unwrap();
    let originale = a
        .join("sessioni")
        .join(&creata)
        .join("originali/EMG000.CSV");
    fs::write(originale, "altro").unwrap();
    assert!(c
        .riapri_creata()
        .unwrap_err()
        .starts_with("EMG000.CSV è diverso"));
    assert_eq!(c.aperta().unwrap().durata, "2 min");
}

#[test]
#[ignore = "misura i tempi: cargo test --release --locked otto_ore -- --ignored --nocapture"]
fn otto_ore_in_consultazione() {
    let prova = cartella_di_prova("cons_otto_ore");
    let testo = intestazione(0, 1) + &righe(1, 0..2_880_000);
    let byte = testo.len();
    let nome = salva(
        &prova,
        "Europe/Rome",
        Origine::Mac,
        &[un_file("EMG000.CSV", testo, INIZIO)],
    );
    let sessioni = prova.join("sessioni");
    let mut c = roma();
    let inizio = std::time::Instant::now();
    assert_eq!(c.elenco(Some(&sessioni)).sessioni[0].durata, "8 h 00 min");
    let elenco = inizio.elapsed();
    let inizio = std::time::Instant::now();
    c.apri(&sessioni, &nome).unwrap();
    let apertura = inizio.elapsed();
    let tempi: Vec<_> = [Ampiezza::Notte, Ampiezza::Minuti, Ampiezza::Secondi]
        .into_iter()
        .map(|ampiezza| {
            let inizio = std::time::Instant::now();
            c.grafico(ampiezza, None, 1200).unwrap();
            inizio.elapsed()
        })
        .collect();
    println!(
        "{byte} byte: elenco {elenco:?}, apertura {apertura:?}, grafico notte/10 min/10 s {tempi:?}"
    );
    fs::remove_dir_all(prova).unwrap();
}
