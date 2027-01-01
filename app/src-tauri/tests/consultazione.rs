// La consultazione, su cartelle temporanee create come quelle vere e dati sintetici.
mod sintetico;

use emgpap::consultazione::{Campo, Consultazione, Famiglia, Genere, Grafico, Note, Rifiuto};
use emgpap::importazione::Quale;
use emgpap::sessione::{crea, impronta, Accensione, Esito, Originale, Origine, Sessione};
use jiff::tz::TimeZone;
use sintetico::*;
use std::fs;
use std::path::{Path, PathBuf};

/// 15 gennaio 2026 alle 18:59:30 a Roma: l'inizio della notte sintetica.
const INIZIO: i64 = 1_768_499_970_000;

/// Un'accensione: i suoi file e l'ora del primo campione.
type Gruppo = (Vec<(String, String)>, i64);

type Finestra = Option<(i64, i64)>;

const MINUTI: i64 = 600_000;
const SECONDI: i64 = 10_000;

/// La finestra larga `larga` attorno a `centro`.
fn attorno(centro: i64, larga: i64) -> Finestra {
    let da = centro.saturating_sub(larga / 2).min(i64::MAX - larga);
    Some((da, da + larga))
}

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
                "Notte tra il 16 e il 17 gennaio 2026",
                "18:59:30",
                "1 min",
                true,
                false,
                false
            ),
            (
                vecchia.as_str(),
                "Notte tra il 15 e il 16 gennaio 2026",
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
        ["sessione.json", "annotations.csv"]
            .into_iter()
            .map(String::from)
            .chain((0..3).map(|n| format!("originali/EMG{n:03}.CSV")))
            .map(|f| (dir.join(&f), fs::read(dir.join(&f)).unwrap()))
            .collect()
    };
    let prima = leggi();
    let mut c = roma();
    assert!(c.aperta().is_none());
    assert!(c.grafico(None, 1000).is_err());
    c.apri(&sessioni, &nome).unwrap();
    c.grafico(None, 1000).unwrap();
    assert_eq!(leggi(), prima);
    // Aprendo non nasce nessun file.
    assert_eq!(fs::read_dir(sessioni.join(&nome)).unwrap().count(), 3);
    let a = c.aperta().unwrap();
    assert_eq!(
        (a.titolo.as_str(), a.inizio.as_str(), a.durata.as_str()),
        ("Notte tra il 15 e il 16 gennaio 2026", "18:59", "43 min")
    );
    assert_eq!(c.elenco(Some(&sessioni)).sessioni[0].durata, "43 min");
    // Un'apertura fallita lascia quella di prima.
    assert!(c.apri(&sessioni, "../sessioni").is_err());
    assert_eq!(c.aperta().unwrap().durata, "43 min");
    c.chiudi();
    assert!(c.aperta().is_none() && c.grafico(None, 1000).is_err());
}

#[test]
fn le_tre_ampiezze_stanno_dentro_la_notte() {
    let c = aperta("cons_ampiezze", &la_notte());
    let tutta = c.grafico(None, 1000).unwrap();
    assert_eq!((tutta.da_ms, tutta.a_ms), (INIZIO, INIZIO + 2_630_000));
    assert_eq!((tutta.indietro, tutta.avanti), (None, None));
    assert_eq!(tutta.notte_ms, 2_630_000);
    assert_eq!(tutta.vedi, "Stai vedendo: dalle 18:59 alle 19:43.");
    assert_eq!(tutta.fuso.as_deref(), Some("Europe/Rome"));

    let centro = INIZIO + 900_000;
    let dieci = c.grafico(attorno(centro, MINUTI), 1000).unwrap();
    assert_eq!(
        (dieci.da_ms, dieci.a_ms),
        (INIZIO + 600_000, INIZIO + 1_200_000)
    );
    assert_eq!(dieci.vedi, "Stai vedendo: dalle 19:09 alle 19:19.");
    // L'80 per cento della vista avanti e indietro.
    assert_eq!(dieci.indietro, Some((INIZIO + 120_000, INIZIO + 720_000)));
    assert_eq!(dieci.avanti, Some((INIZIO + 1_080_000, INIZIO + 1_680_000)));

    let secondi = c.grafico(attorno(centro, SECONDI), 1000).unwrap();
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
    let primo = c.grafico(attorno(INIZIO, MINUTI), 1000).unwrap();
    assert_eq!((primo.da_ms, primo.indietro), (INIZIO, None));
    let dopo = c.grafico(primo.avanti, 1000).unwrap();
    assert_eq!(dopo.da_ms, INIZIO + 480_000);
    let ultimo = c.grafico(attorno(i64::MAX, MINUTI), 1000).unwrap();
    assert_eq!((ultimo.a_ms, ultimo.avanti), (INIZIO + 2_630_000, None));
    let prima = c.grafico(ultimo.indietro, 1000).unwrap();
    assert_eq!(prima.a_ms, INIZIO + 2_150_000);
    let presto = c.grafico(attorno(i64::MIN, SECONDI), 1000).unwrap();
    assert_eq!(presto.da_ms, INIZIO);
}

#[test]
fn una_notte_piu_corta_dell_ampiezza_spegne_il_pulsante() {
    let c = aperta(
        "cons_corta",
        &[un_file("EMG000.CSV", file(1, 1, 0..6000), INIZIO)],
    );
    let g = c.grafico(attorno(INIZIO + 30_000, MINUTI), 1000).unwrap();
    assert_eq!((g.da_ms, g.a_ms), (INIZIO, INIZIO + 60_000));
    // La pagina spegne le durate più lunghe di questa.
    assert_eq!(g.notte_ms, 60_000);
}

#[test]
fn una_notte_a_cavallo_del_cambio_d_ora() {
    // 02:59:30 dell'ora legale; un minuto dopo sono le 02:00:30 solari.
    let inizio = 1_792_889_970_000;
    let c = aperta(
        "cons_legale",
        &[un_file("EMG000.CSV", file(1, 1, 0..6000), inizio)],
    );
    let tutta = c.grafico(None, 1000).unwrap();
    assert_eq!(tutta.vedi, "Stai vedendo: dalle 02:59 alle 02:00.");
    let g = c.grafico(attorno(inizio + 30_000, SECONDI), 1000).unwrap();
    assert_eq!(g.vedi, "Stai vedendo: dalle 02:59:55 alle 02:00:05.");
}

#[test]
fn un_fuso_non_riconosciuto_usa_quello_del_computer() {
    let prova = cartella_di_prova("cons_fuso");
    let gruppi = [un_file("EMG000.CSV", file(1, 1, 0..6000), INIZIO)];
    let nome = salva(&prova, "Marte/Base", Origine::Mac, &gruppi);
    let mut c = roma();
    c.apri(&prova.join("sessioni"), &nome).unwrap();
    let g = c.grafico(None, 1000).unwrap();
    assert_eq!(g.fuso, None);
    assert_eq!(g.vedi, "Stai vedendo: dalle 18:59 alle 19:00.");
}

#[test]
fn i_buchi_separano_i_tratti_e_si_contano() {
    let c = aperta("cons_buchi", &la_notte());
    let secondo = c
        .grafico(attorno(INIZIO + 1_000_500, SECONDI), 1000)
        .unwrap();
    assert_eq!(secondo.tratti.len(), 2);
    // Nessun campione inventato e nessuno zero.
    assert_eq!(punti(&secondo).len(), 900);
    assert!(punti(&secondo).iter().all(|p| p[1] > 0.0));
    assert_eq!(
        secondo.buchi.as_deref(),
        Some("1 tratto senza campioni in quello che vedi, 1 s in tutto.")
    );
    // La riga delle scritte sopra il grafico le segna dove cominciano.
    assert_eq!(secondo.interruzioni.len(), 1);
    let tutta = c.grafico(None, 4000).unwrap();
    assert_eq!(tutta.tratti.len(), 3);
    assert_eq!(tutta.interruzioni.len(), 2);
    assert_eq!(
        tutta.buchi.as_deref(),
        Some("2 tratti senza campioni in quello che vedi, 3 min in tutto.")
    );
    // Dentro il riavvio non c'è niente da disegnare.
    let vuoto = c
        .grafico(attorno(INIZIO + 1_900_000, SECONDI), 1000)
        .unwrap();
    assert!(vuoto.tratti.is_empty() && vuoto.scala.is_empty());
    // Con inizio e fine, dentro la vista.
    assert_eq!(vuoto.interruzioni, [(vuoto.da_ms, vuoto.a_ms)]);
    assert_eq!(
        vuoto.buchi.as_deref(),
        Some("1 tratto senza campioni in quello che vedi, 10 s in tutto.")
    );
    let pieno = c.grafico(attorno(INIZIO + 500_000, SECONDI), 1000).unwrap();
    assert!(pieno.interruzioni.is_empty());
    assert_eq!((pieno.tratti.len(), pieno.buchi), (1, None));
}

#[test]
fn una_riga_scartata_lascia_un_buco() {
    let testo = valori([1380; 3000]).replace(&riga(1500, 1380), "1500,21000,x\n");
    let c = aperta("cons_scartata", &[un_file("EMG000.CSV", testo, INIZIO)]);
    let g = c.grafico(attorno(INIZIO + 15_000, SECONDI), 1000).unwrap();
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
    let tutta = c.grafico(None, 100).unwrap();
    assert_eq!((tutta.tratti.len(), punti(&tutta).len()), (1, 100));
    assert!(tutta.buchi.is_some());
    let vicino = c.grafico(attorno(INIZIO + 50_000, SECONDI), 100).unwrap();
    assert_eq!(vicino.tratti.len(), 2);
}

#[test]
fn la_curva_ridotta_non_perde_lo_scatto() {
    let mv = (0..10_000).map(|i| if i == 4321 { 3000 } else { 1380 });
    let c = aperta("cons_scatto", &[un_file("EMG000.CSV", valori(mv), INIZIO)]);
    let tutta = c.grafico(None, 100).unwrap();
    assert_eq!(punti(&tutta).len(), 100);
    assert_eq!(
        punti(&tutta)[43],
        [(INIZIO + 43_000) as f64, 1380.0, 3000.0]
    );
    // A 10 secondi ci sono tutti i campioni, anche con poche colonne.
    let vicino = c.grafico(attorno(INIZIO + 43_000, SECONDI), 100).unwrap();
    assert_eq!(punti(&vicino).len(), 1000);
}

#[test]
fn la_scala_ha_valori_tondi() {
    let mv = (0..6000).map(|i| 1000 + (i % 431) as i16);
    let c = aperta("cons_scala", &[un_file("EMG000.CSV", valori(mv), INIZIO)]);
    let g = c.grafico(None, 1000).unwrap();
    assert_eq!(g.scala, [1000, 1200, 1400, 1600]);
    let c = aperta(
        "cons_costante",
        &[un_file("EMG000.CSV", valori([1380; 6000]), INIZIO)],
    );
    let g = c.grafico(None, 1000).unwrap();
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
    let tutta = c.grafico(None, 1000).unwrap();
    assert_eq!(
        tutta.marcatori,
        [INIZIO + 20_000, INIZIO + 50_500, INIZIO + 201_000]
    );
    let vicino = c.grafico(attorno(INIZIO + 20_000, SECONDI), 1000).unwrap();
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
    let tutta = c.grafico(None, 1000).unwrap();
    assert_eq!(tutta.marcatori, attesi);
    let fine = c.grafico(attorno(i64::MAX, SECONDI), 1000).unwrap();
    assert_eq!(fine.marcatori, attesi);
    // Prima del primo campione, allo stesso modo.
    let testo = intestazione(500, 1) + &evento("marcatore", 100, 0) + &righe(1, 500..6500);
    let c = aperta(
        "cons_marcatore_prima",
        &[un_file("EMG000.CSV", testo, INIZIO)],
    );
    let tutta = c.grafico(None, 1000).unwrap();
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
    let tutta = c.grafico(None, 1000).unwrap();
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
    let meta = INIZIO + 14_400_000;
    let tempi: Vec<_> = [None, attorno(meta, MINUTI), attorno(meta, SECONDI)]
        .into_iter()
        .map(|finestra| {
            let inizio = std::time::Instant::now();
            c.grafico(finestra, 1200).unwrap();
            inizio.elapsed()
        })
        .collect();
    println!(
        "{byte} byte: elenco {elenco:?}, apertura {apertura:?}, grafico notte/10 min/10 s {tempi:?}"
    );
    fs::remove_dir_all(prova).unwrap();
}

const INTESTAZIONE: &str = "start_unix_ns,type,end_unix_ns,value,quality,segment\n";

/// La riga di una nota a `secondi` dall'inizio della notte, come la scrive l'app.
fn riga_nota(secondi: i64, fine: Option<i64>, testo: &str) -> String {
    let ns = |s: i64| (INIZIO + s * 1000) * 1_000_000;
    let fine = fine.map_or(String::new(), |s| ns(s).to_string());
    let testo = testo.replace('"', "\"\"");
    format!("{},manual,{fine},\"{testo}\",manual,\n", ns(secondi))
}

/// La sessione di 10 minuti aperta, con la sua cartella.
fn con_le_note(nome: &str, contenuto: Option<&[u8]>) -> (Consultazione, PathBuf) {
    let prova = cartella_di_prova(nome);
    let sessioni = prova.join("sessioni");
    let gruppi = [un_file("EMG000.CSV", file(1, 1, 0..60_000), INIZIO)];
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &gruppi);
    let dir = sessioni.join(&nome);
    if let Some(contenuto) = contenuto {
        fs::write(dir.join("annotations.csv"), contenuto).unwrap();
    }
    let mut c = roma();
    c.apri(&sessioni, &nome).unwrap();
    (c, dir)
}

fn annotazioni(dir: &Path) -> String {
    fs::read_to_string(dir.join("annotations.csv")).unwrap()
}

#[test]
fn le_note_del_file_si_leggono_e_si_rimuovono() {
    let altra = "1768499980000000000,noise,,,automatic,3\n";
    let contenuto = INTESTAZIONE.to_string()
        + &riga_nota(60, Some(90), "Sveglia, \"forse\" è così")
        + altra
        + &riga_nota(30, None, "Acqua");
    let (mut c, dir) = con_le_note("note_leggi", Some(contenuto.as_bytes()));
    let elenco = c.note().unwrap();
    assert_eq!(elenco.guasto, None);
    let viste: Vec<_> = elenco
        .note
        .iter()
        .map(|n| {
            (
                n.n.as_str(),
                n.inizio.as_str(),
                n.fine.as_str(),
                n.testo.as_str(),
            )
        })
        .collect();
    assert_eq!(
        viste,
        [
            ("N1", "19:00:00", "", "Acqua"),
            ("N2", "19:00:30", "19:01:00", "Sveglia, \"forse\" è così"),
        ]
    );
    let acqua = elenco.note[0].id;
    c.rimuovi_nota(acqua).unwrap();
    let dopo = c.note().unwrap();
    assert_eq!(dopo.note.len(), 1);
    // Le righe che non sono note restano identiche.
    let sveglia = riga_nota(60, Some(90), "Sveglia, \"forse\" è così");
    assert_eq!(
        annotazioni(&dir),
        INTESTAZIONE.to_string() + altra + &sveglia
    );
    assert_eq!(
        c.rimuovi_nota(acqua).unwrap_err(),
        "Questa nota non c'è più."
    );
}

#[test]
fn senza_il_file_non_ci_sono_note() {
    let (mut c, dir) = con_le_note("note_senza", None);
    fs::remove_file(dir.join("annotations.csv")).unwrap();
    let nome = dir.file_name().unwrap().to_str().unwrap();
    c.apri(dir.parent().unwrap(), nome).unwrap();
    let elenco = c.note().unwrap();
    assert!(elenco.note.is_empty() && elenco.guasto.is_none());
}

#[test]
fn un_file_rovinato_non_si_sovrascrive() {
    let nota = riga_nota(30, None, "Acqua");
    for (n, rovinato) in [
        String::new(),
        "altra,intestazione\n".into(),
        INTESTAZIONE.to_string() + &nota + "123,manual,,\"a metà",
        INTESTAZIONE.to_string() + "x,manual,,\"a\",manual,\n",
        INTESTAZIONE.to_string() + "1,manual,,\"a\"\n",
    ]
    .into_iter()
    .enumerate()
    {
        let (c, dir) = con_le_note(&format!("note_rovinato_{n}"), Some(rovinato.as_bytes()));
        let elenco = c.note().unwrap();
        assert!(elenco.note.is_empty() && elenco.guasto.is_some(), "{n}");
        assert_eq!(annotazioni(&dir), rovinato);
    }
}

#[test]
fn un_file_cambiato_da_fuori_o_non_scrivibile_resta_com_e() {
    let contenuto = INTESTAZIONE.to_string() + &riga_nota(30, None, "Acqua");
    let (mut c, dir) = con_le_note("note_cambiato", Some(contenuto.as_bytes()));
    let id = c.note().unwrap().note[0].id;
    // Il file temporaneo non si può creare: la scrittura fallisce.
    let provvisorio = dir.join(".annotations.csv.tmp");
    fs::create_dir(&provvisorio).unwrap();
    let errore = c.rimuovi_nota(id).unwrap_err();
    // La pagina mette davanti "La nota non è stata eliminata:": qui non si ripete.
    assert_eq!(
        errore,
        "Non riesco a scrivere annotations.csv. Controlla spazio e permessi, poi riprova."
    );
    assert_eq!(annotazioni(&dir), contenuto);
    assert_eq!(c.note().unwrap().note.len(), 1);
    fs::remove_dir(provvisorio).unwrap();
    let fuori = contenuto.clone() + &riga_nota(40, None, "Da fuori");
    fs::write(dir.join("annotations.csv"), &fuori).unwrap();
    let errore = c.rimuovi_nota(id).unwrap_err();
    assert!(errore.contains("è cambiato sul disco"), "{errore}");
    assert_eq!(annotazioni(&dir), fuori);
}

type Risposta = Result<Note, Rifiuto>;

fn scrivi(
    c: &mut Consultazione,
    id: Option<u64>,
    inizio: &str,
    fine: &str,
    testo: &str,
) -> Risposta {
    salva_nota(c, id, inizio, fine, testo, None, None)
}

/// Salva e rilegge le note.
fn salva_nota(
    c: &mut Consultazione,
    id: Option<u64>,
    inizio: &str,
    fine: &str,
    testo: &str,
    quale_inizio: Option<Quale>,
    quale_fine: Option<Quale>,
) -> Risposta {
    c.salva_nota(id, inizio, fine, testo, quale_inizio, quale_fine)?;
    Ok(c.note().unwrap())
}

fn ore(note: &Note) -> Vec<(&str, &str, &str)> {
    note.note
        .iter()
        .map(|n| (n.inizio.as_str(), n.fine.as_str(), n.testo.as_str()))
        .collect()
}

fn riapri(c: &mut Consultazione, dir: &Path) {
    c.chiudi();
    let nome = dir.file_name().unwrap().to_str().unwrap();
    c.apri(dir.parent().unwrap(), nome).unwrap();
}

#[test]
fn si_creano_e_si_modificano_note_in_ordine_di_ora() {
    let (mut c, dir) = con_le_note("note_crea", None);
    let impronte = || impronta(&fs::read(dir.join("originali/EMG000.CSV")).unwrap());
    let prima = impronte();
    scrivi(&mut c, None, "19:05:00", "", "Acqua").unwrap();
    let due = scrivi(
        &mut c,
        None,
        "19:01:00",
        "19:02:30",
        "  Sveglia, \"forse\": così  ",
    )
    .unwrap();
    assert_eq!(
        ore(&due),
        [
            ("19:01:00", "19:02:30", "Sveglia, \"forse\": così"),
            ("19:05:00", "", "Acqua"),
        ]
    );
    assert_eq!(
        (due.note[0].n.as_str(), due.note[1].n.as_str()),
        ("N1", "N2")
    );
    assert_eq!(
        annotazioni(&dir),
        INTESTAZIONE.to_string()
            + &riga_nota(90, Some(180), "Sveglia, \"forse\": così")
            + &riga_nota(330, None, "Acqua")
    );
    // Spostata in fondo: cambia il numero, non l'identificativo.
    let id = due.note[0].id;
    let dopo = scrivi(&mut c, Some(id), "19:06:00", "", "Sveglia").unwrap();
    assert_eq!(
        ore(&dopo),
        [("19:05:00", "", "Acqua"), ("19:06:00", "", "Sveglia")]
    );
    assert_eq!(dopo.note[1].id, id);
    riapri(&mut c, &dir);
    assert_eq!(ore(&c.note().unwrap()), ore(&dopo));
    assert_eq!(impronte(), prima);
    // Gli identificativi di prima non valgono più.
    assert_eq!(
        scrivi(&mut c, Some(id), "19:06:00", "", "x")
            .unwrap_err()
            .testo,
        "Questa nota non c'è più."
    );
}

#[test]
fn testi_e_ore_che_non_vanno_si_rifiutano() {
    let (mut c, dir) = con_le_note("note_rifiuti", None);
    let lungo = "è".repeat(201);
    for (inizio, fine, testo, atteso) in [
        ("19:05:00", "", "   ", "Scrivi il testo"),
        ("19:05:00", "", "una\nriga", "una riga sola"),
        ("19:05:00", "", &lungo, "200 caratteri"),
        ("", "", "x", "hh:mm:ss"),
        ("19:5:00", "", "x", "hh:mm:ss"),
        ("19:05:00", "25:00:00", "x", "hh:mm:ss"),
        ("18:59:29", "", "x", "non è nella notte"),
        ("19:09:30", "", "x", "non è nella notte"),
        ("19:05:00", "19:09:31", "x", "non è nella notte"),
        ("19:05:00", "19:04:59", "x", "prima dell'inizio"),
        ("19:05:00", "19:05:00", "x", "uguale all'inizio"),
    ] {
        let errore = scrivi(&mut c, None, inizio, fine, testo).unwrap_err();
        assert!(errore.testo.contains(atteso), "{inizio} {fine}: {errore:?}");
        assert_eq!(errore.chiedi, None);
    }
    assert_eq!(annotazioni(&dir), INTESTAZIONE);
    // I bordi della notte valgono, anche senza i secondi.
    let note = scrivi(&mut c, None, "18:59:30", "19:09:30", &"è".repeat(200)).unwrap();
    assert_eq!(note.note[0].inizio_ms, INIZIO);
    let note = scrivi(&mut c, None, "19:00", "", "senza secondi").unwrap();
    assert_eq!(note.note[1].inizio, "19:00:00");
}

#[test]
fn una_notte_a_cavallo_di_mezzanotte() {
    // 23:59:00 a Roma, per dieci minuti.
    let inizio = INIZIO + 17_970_000;
    let mut c = aperta(
        "note_mezzanotte",
        &[un_file("EMG000.CSV", file(1, 1, 0..60_000), inizio)],
    );
    let note = scrivi(&mut c, None, "23:59:30", "00:01:00", "x").unwrap();
    assert_eq!(
        (note.note[0].inizio_ms, note.note[0].fine_ms),
        (inizio + 30_000, Some(inizio + 120_000))
    );
}

#[test]
fn nell_ora_doppia_l_app_chiede_quale() {
    let inizio = 1_792_889_970_000 - 3_600_000 + 60_000;
    // Dalle 02:00:30 dell'ora legale, per 70 minuti: le 02:05 ci sono due volte.
    let mut c = aperta(
        "note_doppia",
        &[un_file("EMG000.CSV", file(1, 1, 0..420_000), inizio)],
    );
    let chiesta = scrivi(&mut c, None, "02:05:00", "", "x").unwrap_err();
    assert_eq!(chiesta.chiedi, Some(Campo::Inizio));
    assert!(chiesta.testo.contains("due volte"), "{chiesta:?}");
    let chiesta = salva_nota(
        &mut c,
        None,
        "02:05:00",
        "02:06:00",
        "x",
        Some(Quale::Prima),
        None,
    )
    .unwrap_err();
    assert_eq!(chiesta.chiedi, Some(Campo::Fine));
    let note = salva_nota(
        &mut c,
        None,
        "02:05:00",
        "02:06:00",
        "x",
        Some(Quale::Prima),
        Some(Quale::Seconda),
    )
    .unwrap();
    let (primo, fine) = (note.note[0].inizio_ms, note.note[0].fine_ms.unwrap());
    assert_eq!(fine - primo, 3_660_000);
    // Dopo la seconda 02:05, la fine è una sola: non si chiede.
    let note = salva_nota(
        &mut c,
        None,
        "02:05:00",
        "02:06:00",
        "y",
        Some(Quale::Seconda),
        None,
    )
    .unwrap();
    assert_eq!(note.note[1].inizio_ms - primo, 3_600_000);
    assert_eq!(note.note[1].fine_ms, Some(note.note[1].inizio_ms + 60_000));
    // Modificando il solo testo le ore restano quelle, senza domande.
    let id = note.note[1].id;
    let dopo = scrivi(&mut c, Some(id), "02:05:00", "02:06:00", "z").unwrap();
    assert_eq!(dopo.note[1].inizio_ms, note.note[1].inizio_ms);
    // Il campo dell'ora può omettere i secondi a zero: l'ora è la stessa.
    let dopo = scrivi(&mut c, Some(id), "02:05", "02:06", "w").unwrap();
    assert_eq!(dopo.note[1].inizio_ms, note.note[1].inizio_ms);
}

#[test]
fn un_ora_saltata_non_esiste() {
    // 01:59:30 del 29 marzo 2026 a Roma: un minuto dopo sono le 03:00:30.
    let inizio = 1_774_745_970_000;
    let mut c = aperta(
        "note_inesistente",
        &[un_file("EMG000.CSV", file(1, 1, 0..60_000), inizio)],
    );
    let errore = scrivi(&mut c, None, "02:00:10", "", "x").unwrap_err();
    assert!(errore.testo.contains("non esiste"), "{errore:?}");
    let note = scrivi(&mut c, None, "01:59:40", "03:00:10", "x").unwrap();
    assert_eq!(note.note[0].fine_ms, Some(inizio + 40_000));
}

#[test]
fn il_grafico_porta_le_note_in_vista() {
    let (mut c, dir) = con_le_note("note_grafico", None);
    scrivi(&mut c, None, "19:00:00", "19:03:00", "a").unwrap();
    scrivi(&mut c, None, "19:05:00", "", "b").unwrap();
    let segni = |c: &Consultazione, finestra: Finestra| -> Vec<(String, i64, Option<i64>)> {
        let g = c.grafico(finestra, 1000).unwrap();
        g.note
            .into_iter()
            .map(|s| (s.n, s.da_ms - INIZIO, s.a_ms.map(|a| a - INIZIO)))
            .collect()
    };
    let tutte = [
        ("N1".to_string(), 30_000, Some(210_000)),
        ("N2".to_string(), 330_000, None),
    ];
    assert_eq!(segni(&c, None), tutte);
    // A metà dell'intervallo si vede solo lui.
    assert_eq!(segni(&c, attorno(INIZIO + 100_000, SECONDI)), tutte[..1]);
    assert_eq!(segni(&c, attorno(INIZIO + 330_000, SECONDI)), tutte[1..]);
    assert!(segni(&c, attorno(INIZIO + 400_000, SECONDI)).is_empty());
    fs::write(dir.join("annotations.csv"), "rotto").unwrap();
    riapri(&mut c, &dir);
    assert!(segni(&c, None).is_empty());
    let errore = scrivi(&mut c, None, "19:00:00", "", "x").unwrap_err();
    assert!(errore.testo.contains("non si può leggere"), "{errore:?}");
}

/// La pagina capisce da qui se la sessione aperta è ancora quella.
#[test]
fn ogni_apertura_riuscita_ha_un_numero_nuovo() {
    let (mut c, dir) = con_le_note("apertura", None);
    let numero = |c: &Consultazione| c.aperta().unwrap().apertura;
    let prima = numero(&c);
    assert!(c.apri(dir.parent().unwrap(), "manca").is_err());
    assert_eq!(numero(&c), prima);
    riapri(&mut c, &dir);
    assert_ne!(numero(&c), prima);
}

/// Due minuti a riposo con un salto a 20 s, gli elettrodi staccati da 60 a 90 s e il
/// secondo da 100 a 101 s perso.
fn con_difetti() -> Vec<Gruppo> {
    let testo = valori((0..12_000).map(|i| match i {
        2000 => 1700,
        6000..9000 => 2750,
        _ => 1380,
    }));
    let da = testo.find("\n10000,").unwrap() + 1;
    let a = testo.find("\n10100,").unwrap() + 1;
    let testo = testo[..da].to_string() + &testo[a..];
    vec![un_file("EMG000.CSV", testo, INIZIO)]
}

#[test]
fn in_tabella_difetti_e_interruzioni_hanno_la_loro_famiglia() {
    let mut c = aperta("cons_difetti", &con_difetti());
    let elenco = c.voci().unwrap();
    let righe: Vec<_> = elenco
        .voci
        .iter()
        .map(|v| {
            assert_eq!((v.genere, v.id), (Genere::Difetto, None));
            (
                v.famiglia,
                v.voce.as_str(),
                v.inizio.as_str(),
                v.fine.as_str(),
                v.dettaglio.as_str(),
                (v.inizio_ms - INIZIO, v.fine_ms.map(|a| a - INIZIO)),
            )
        })
        .collect();
    assert_eq!(
        righe,
        [
            (
                Famiglia::Sospetto,
                "Salto isolato",
                "18:59:50",
                "18:59:50",
                "meno di 1 s",
                (20_000, Some(20_010))
            ),
            (
                Famiglia::Assente,
                "Elettrodi staccati",
                "19:00:29",
                "19:01:01",
                "32 s",
                (59_000, Some(91_000))
            ),
            (
                Famiglia::Assente,
                "Interruzione",
                "19:01:10",
                "19:01:11",
                "1 s di campioni persi",
                (100_000, Some(101_000))
            ),
        ]
    );
    // Sul grafico ogni difetto ha nome e famiglia.
    let g = c.grafico(None, 1000).unwrap();
    let difetti: Vec<_> = g.difetti.iter().map(|d| (d.famiglia, d.nome)).collect();
    assert_eq!(
        difetti,
        [
            (Famiglia::Sospetto, Some("Salto isolato")),
            (Famiglia::Assente, Some("Elettrodi staccati")),
            (Famiglia::Assente, Some("Campioni persi")),
        ]
    );
    c.chiudi();
    assert!(c.voci().is_err());
}

#[test]
fn il_grafico_porta_i_difetti_in_vista_e_il_riposo() {
    let c = aperta("cons_grafico_difetti", &con_difetti());
    let in_vista = |g: &Grafico| -> Vec<(String, i64, Option<i64>)> {
        g.difetti
            .iter()
            .map(|d| (d.n.clone(), d.da_ms - INIZIO, d.a_ms.map(|a| a - INIZIO)))
            .collect()
    };
    let tutta = c.grafico(None, 100).unwrap();
    assert_eq!(
        in_vista(&tutta),
        [
            ("D1".into(), 20_000, Some(20_010)),
            ("D2".into(), 59_000, Some(91_000)),
            ("D3".into(), 100_000, Some(101_000)),
        ]
    );
    let riposo = tutta.riposo.concat();
    assert!(!riposo.is_empty() && riposo.len() <= 100);
    assert!(riposo.iter().all(|p| p[1] == 1380.0 && p[2] == 1380.0));
    assert_eq!(tutta.senza_riposo, None);
    // Nel distacco il riposo non c'è: la linea si interrompe.
    let dentro = c.grafico(attorno(INIZIO + 75_000, SECONDI), 1000).unwrap();
    assert_eq!(in_vista(&dentro), [("D2".into(), 59_000, Some(91_000))]);
    assert!(dentro.riposo.is_empty());
    let bordo = c.grafico(attorno(INIZIO + 20_000, SECONDI), 1000).unwrap();
    assert_eq!(bordo.riposo.len(), 2);
}

/// La scala dell'originale a 10 secondi attorno a `secondo`.
fn scala_a(c: &Consultazione, secondo: i64) -> Vec<i32> {
    let centro = INIZIO + secondo * 1000;
    let g = c.grafico(attorno(centro, SECONDI), 1000).unwrap();
    g.scala
}

#[test]
fn un_tratto_staccato_non_alza_la_scala() {
    let c = aperta("cons_scala_staccato", &con_difetti());
    // A cavallo del distacco (da 59 s): i 2750 escono dal bordo.
    assert_eq!(scala_a(&c, 62), [1379, 1380, 1381]);
    let tutta = c.grafico(None, 1000).unwrap();
    assert_eq!(tutta.scala, [1379, 1380, 1381]);
    assert!(punti(&tutta).iter().any(|p| p[2] == 2750.0));
}

#[test]
fn se_e_tutto_staccato_la_scala_lo_comprende() {
    let c = aperta("cons_scala_tutto", &con_difetti());
    // Nessun campione buono in vista: ci stanno i 2750.
    let scala = scala_a(&c, 75);
    assert_eq!(scala, [2749, 2750, 2751]);
}

#[test]
fn saturazione_e_salto_isolato_restano_fuori_scala() {
    let mv = (0..6000).map(|i| match i {
        2000 => 3,
        4000 => 1700,
        _ => 1380,
    });
    let c = aperta(
        "cons_scala_fuori",
        &[un_file("EMG000.CSV", valori(mv), INIZIO)],
    );
    let g = c.grafico(None, 1000).unwrap();
    assert_eq!(g.scala, [1379, 1380, 1381]);
}

/// Le voci come `(n, inizio, durata, dettaglio, stato)`.
fn voci(c: &Consultazione) -> Vec<[String; 5]> {
    let voci = c.voci().unwrap().voci.into_iter();
    voci.map(|v| [v.n, v.inizio, v.durata, v.dettaglio, v.stato.into()])
        .collect()
}

fn voce(campi: [&str; 5]) -> [String; 5] {
    campi.map(String::from)
}

#[test]
fn segnaposti_note_e_marcatori_stanno_in_un_elenco_in_ordine_di_ora() {
    // Uno scatto a 10 s, distacco da 59 a 91 s; marcatori a 10, 59 e 100 s.
    let testo = valori((0..12_000).map(|i| match i {
        1000..1050 => 1430,
        6000..9000 => 2750,
        _ => 1380,
    })) + &evento("marcatore", 1000, 0)
        + &evento("marcatore", 5900, 0)
        + &evento("marcatore", 10_000, 0)
        // Un indice rovinato non è una voce.
        + &evento("marcatore", 4_000_000_000, 0);
    let mut c = aperta("cons_voci", &[un_file("EMG000.CSV", testo, INIZIO)]);
    // La stessa ora del segnaposto e del marcatore: S, N, M.
    scrivi(&mut c, None, "18:59:40", "", "Acqua").unwrap();
    scrivi(&mut c, None, "19:00:29", "19:00:44", "Sveglia").unwrap();
    assert_eq!(
        voci(&c),
        [
            voce([
                "S1",
                "18:59:40",
                "0,5 s",
                "0,5 s, +50 mV, forza 25",
                "Automatico"
            ]),
            voce(["N1", "18:59:40", "-", "Acqua", "A mano"]),
            voce([
                "M1",
                "18:59:40",
                "-",
                "Pulsante dell'apparecchio",
                "Marcatore"
            ]),
            voce(["N2", "19:00:29", "15 s", "Sveglia", "A mano"]),
            voce([
                "M2",
                "19:00:29",
                "-",
                "Pulsante dell'apparecchio",
                "Marcatore"
            ]),
            voce(["D1", "19:00:29", "32 s", "32 s", "Sistema"]),
            voce([
                "M3",
                "19:01:10",
                "-",
                "Pulsante dell'apparecchio",
                "Marcatore"
            ]),
        ]
    );
    let elenco = c.voci().unwrap();
    assert_eq!(elenco.guasto, None);
    let nota = &elenco.voci[3];
    assert_eq!(nota.genere, Genere::Nota);
    assert_eq!(nota.id, Some(c.note().unwrap().note[1].id));
    assert_eq!(
        (nota.fine.as_str(), nota.inizio_ms),
        ("19:00:44", INIZIO + 59_000)
    );
    assert_eq!(
        (
            elenco.voci[0].genere,
            elenco.voci[0].id,
            elenco.voci[0].tratto,
            elenco.voci[2].genere
        ),
        (
            Genere::Segnaposto,
            None,
            Some((INIZIO + 10_000, INIZIO + 10_500)),
            Genere::Marcatore
        )
    );
}

#[test]
fn una_notte_senza_voci_e_le_note_illeggibili() {
    let gruppi = [un_file("EMG000.CSV", valori([1380; 6000]), INIZIO)];
    let c = aperta("cons_voci_vuote", &gruppi);
    assert!(voci(&c).is_empty());
    // Con le note illeggibili restano i marcatori e ciò che viene dal sistema.
    let testo =
        valori((0..6000).map(|i| if i == 3000 { 3 } else { 1380 })) + &evento("marcatore", 1000, 0);
    let prova = cartella_di_prova("cons_voci_guaste");
    let gruppi = [un_file("EMG000.CSV", testo, INIZIO)];
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &gruppi);
    let dir = prova.join("sessioni").join(nome);
    let mut c = roma();
    fs::write(dir.join("annotations.csv"), "rotto").unwrap();
    riapri(&mut c, &dir);
    let elenco = c.voci().unwrap();
    assert!(elenco.guasto.is_some());
    let n: Vec<_> = elenco.voci.iter().map(|v| v.n.as_str()).collect();
    assert_eq!(n, ["M1", "D1"]);
}

#[test]
fn i_dati_e_i_totali_della_notte() {
    let prova = cartella_di_prova("cons_dati");
    let sessioni = prova.join("sessioni");
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &con_difetti());
    let mut c = roma();
    assert!(c.dati().is_err());
    c.apri(&sessioni, &nome).unwrap();
    let d = c.dati().unwrap();
    assert_eq!(
        (d.inizio.as_str(), d.origine.as_str(), d.fuso.as_str()),
        ("18:59:30", "Presa dall'ora del Mac", "Europe/Rome")
    );
    assert_eq!(d.originali, ["EMG000.CSV"]);
    assert_eq!(d.cartella, nome);
    // Un campione, 32 s di distacco e 1 s perso.
    assert_eq!((d.difetti, d.non_usabile.as_str()), (3, "33 s"));

    // Distacco e saturazione sullo stesso tratto contano una volta sola.
    let gruppi = [un_file("EMG000.CSV", valori([3100; 6000]), INIZIO)];
    let d = aperta("cons_totali_uniti", &gruppi).dati().unwrap();
    assert_eq!((d.difetti, d.non_usabile.as_str()), (2, "1 min"));
    let gruppi = [un_file("EMG000.CSV", valori([1380; 6000]), INIZIO)];
    let d = aperta("cons_totali_zero", &gruppi).dati().unwrap();
    assert_eq!((d.difetti, d.non_usabile.as_str()), (0, "0 s"));
}

#[test]
fn una_sessione_tutta_staccata_si_apre() {
    let c = aperta(
        "cons_staccata",
        &[un_file("EMG000.CSV", valori([2750; 6000]), INIZIO)],
    );
    let g = c.grafico(None, 1000).unwrap();
    assert_eq!(g.difetti.len(), 1);
    assert_eq!(g.difetti[0].nome, Some("Elettrodi staccati"));
    // Il margine non esce dalla registrazione: inizia e finisce con lei.
    assert_eq!(
        (g.difetti[0].da_ms, g.difetti[0].a_ms),
        (INIZIO, Some(INIZIO + 60_000))
    );
    assert_eq!(c.dati().unwrap().non_usabile, "1 min");
    assert!(g.riposo.is_empty() && !g.tratti.is_empty() && !g.scala.is_empty());
    let righe: Vec<_> = c.voci().unwrap().voci.into_iter().map(|v| v.voce).collect();
    assert_eq!(righe, ["Elettrodi staccati"]);
}

#[test]
fn i_difetti_non_toccano_i_file() {
    let prova = cartella_di_prova("cons_difetti_file");
    let sessioni = prova.join("sessioni");
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &con_difetti());
    let impronte = || -> Vec<(PathBuf, String)> {
        let dir = sessioni.join(&nome);
        let mut file: Vec<PathBuf> = [dir.clone(), dir.join("originali")]
            .iter()
            .flat_map(|d| fs::read_dir(d).unwrap())
            .map(|f| f.unwrap().path())
            .filter(|f| f.is_file())
            .collect();
        file.sort();
        file.into_iter()
            .map(|f| (f.clone(), impronta(&fs::read(f).unwrap())))
            .collect()
    };
    let prima = impronte();
    let mut c = roma();
    c.apri(&sessioni, &nome).unwrap();
    c.voci().unwrap();
    c.grafico(None, 1000).unwrap();
    assert_eq!(impronte(), prima);
}

#[test]
fn senza_riposo_non_ci_sono_segnaposti_e_si_dice_perche() {
    // 4 s: meno dei 5 s che servono al riposo.
    let testo = valori((0..400).map(|i| if i < 100 { 1500 } else { 1380 }));
    let c = aperta("senza_riposo", &[un_file("EMG000.CSV", testo, INIZIO)]);
    let g = c.grafico(None, 1000).unwrap();
    assert!(g.riposo.is_empty() && g.segnaposti.quanti == 0);
    assert!(g.senza_riposo.unwrap().contains("5 s"));
    assert_eq!(c.valore(INIZIO).unwrap().unwrap().sopra, None);
}

/// Inizio e durata, dall'inizio della notte sintetica.
fn vista(c: &Consultazione, finestra: Finestra) -> (i64, i64) {
    let g = c.grafico(finestra, 1000).unwrap();
    (g.da_ms - INIZIO, g.a_ms - g.da_ms)
}

#[test]
fn la_finestra_chiesta_resta_dentro_la_notte() {
    const TUTTA: (i64, i64) = (0, 2_630_000);
    let c = aperta("cons_finestra", &la_notte());
    let da = |uno: i64, altro: i64| vista(&c, Some((INIZIO + uno, INIZIO + altro)));
    assert_eq!(vista(&c, None), TUTTA);
    assert_eq!(da(100_000, 177_000), (100_000, 77_000));
    // Sotto i 10 secondi diventa 10 secondi, dallo stesso inizio.
    assert_eq!(da(100_000, 103_000), (100_000, 10_000));
    assert_eq!(da(100_000, 100_000), (100_000, 10_000));
    assert_eq!(da(-5_000, 9_000_000), TUTTA);
    // Oltre un bordo si sposta dentro, con la stessa durata.
    assert_eq!(da(-50_000, 10_000), (0, 60_000));
    assert_eq!(da(2_600_000, 2_660_000), (2_570_000, 60_000));
    assert_eq!(da(177_000, 100_000), (100_000, 77_000));
    assert_eq!(vista(&c, Some((i64::MIN, i64::MAX))), TUTTA);
    assert_eq!(vista(&c, Some((i64::MAX, i64::MIN))), TUTTA);
    assert_eq!(
        vista(&c, Some((i64::MAX - 5, i64::MAX))),
        (2_620_000, 10_000)
    );
    assert_eq!(vista(&c, Some((i64::MIN, i64::MIN))), (0, 10_000));
    // Una notte più corta di 10 secondi si vede solo intera.
    let c = aperta(
        "cons_finestra_corta",
        &[un_file("EMG000.CSV", file(1, 1, 0..500), INIZIO)],
    );
    assert_eq!(
        vista(&c, Some((INIZIO + 1_000, INIZIO + 2_000))),
        (0, 5_000)
    );
}

#[test]
fn indietro_e_avanti_spostano_dell_80_per_cento() {
    let c = aperta("cons_spostamento", &la_notte());
    let in_vista = |finestra| {
        let g = c.grafico(finestra, 1000).unwrap();
        let da = |f: Finestra| f.map(|(da, a)| (da - INIZIO, a - INIZIO));
        (da(g.indietro), da(g.avanti))
    };
    assert_eq!(in_vista(None), (None, None));
    assert_eq!(
        in_vista(Some((INIZIO + 100_000, INIZIO + 200_000))),
        (Some((20_000, 120_000)), Some((180_000, 280_000)))
    );
    // Vicino ai bordi il passo si accorcia; sul bordo non c'è.
    assert_eq!(
        in_vista(Some((INIZIO + 30_000, INIZIO + 130_000))),
        (Some((0, 100_000)), Some((110_000, 210_000)))
    );
    assert_eq!(
        in_vista(Some((INIZIO, INIZIO + 100_000))),
        (None, Some((80_000, 180_000)))
    );
    assert_eq!(
        in_vista(Some((INIZIO + 2_530_000, INIZIO + 2_630_000))),
        (Some((2_450_000, 2_550_000)), None)
    );
}

#[test]
fn fino_a_30_secondi_ci_sono_tutti_i_campioni() {
    let c = aperta("cons_dettaglio", &la_notte());
    let largo = |larga| c.grafico(Some((INIZIO, INIZIO + larga)), 100).unwrap();
    assert_eq!(punti(&largo(30_000)).len(), 3000);
    assert_eq!(punti(&largo(30_010)).len(), 100);
    // Sotto i 10 minuti gli estremi hanno i secondi.
    assert_eq!(
        largo(599_000).vedi,
        "Stai vedendo: dalle 18:59:30 alle 19:09:29."
    );
    assert_eq!(largo(600_000).vedi, "Stai vedendo: dalle 18:59 alle 19:09.");
}

#[test]
fn il_valore_e_quello_del_campione_piu_vicino() {
    let c = aperta("cons_valore", &con_difetti());
    let valore = |ms: i64| c.valore(INIZIO + ms).unwrap();
    let mv = |ms: i64| valore(ms).map(|v| v.mv);
    // Il salto isolato sta a 20 s: il campione più vicino, senza medie.
    assert_eq!(mv(20_000), Some(1700));
    assert_eq!(mv(20_004), Some(1700));
    assert_eq!(mv(20_006), Some(1380));
    assert_eq!(mv(19_996), Some(1700));
    // Il secondo da 100 a 101 s è perso, e fuori dalla notte non c'è niente.
    for ms in [100_000, 100_500, 100_999, -1, 120_000, i64::MAX - INIZIO] {
        assert_eq!(mv(ms), None, "{ms}");
    }
    assert_eq!(c.valore(i64::MIN).unwrap().map(|v| v.mv), None);
    assert_eq!((mv(99_990), mv(101_000)), (Some(1380), Some(1380)));
    // Quanto sta sopra il riposo, che manca nei difetti.
    assert_eq!(valore(10_000).unwrap().sopra, Some(0));
    assert_eq!(valore(20_000).unwrap().sopra, None);
    assert_eq!(valore(75_000).unwrap().sopra, None);
    assert_eq!(mv(75_000), Some(2750));
    assert!(roma().valore(INIZIO).is_err());
}

#[test]
fn il_valore_coincide_con_la_curva_a_30_e_10_secondi() {
    let c = aperta(
        "cons_valore_curva",
        &[un_file("EMG000.CSV", attivi(), INIZIO)],
    );
    for larga in [30_000, 10_000] {
        let g = c.grafico(Some((INIZIO, INIZIO + larga)), 100).unwrap();
        for p in punti(&g) {
            let valore = c.valore(p[0] as i64).unwrap().unwrap();
            assert_eq!(f64::from(valore.mv), p[1]);
        }
        for p in g.riposo.concat() {
            let valore = c.valore(p[0] as i64).unwrap().unwrap();
            let sopra = valore.sopra.unwrap();
            assert_eq!(f64::from(valore.mv - sopra), p[1]);
        }
    }
}

/// Gli elettrodi staccati detti dal logger, anche dove i mV sembrano buoni.
#[test]
fn segnale_perso_fa_una_zona_grigia_fino_a_segnale_ok() {
    // Il primo file perde il segnale da 30 a 40 s e poi da 100 s fino alla fine.
    let primo = valori([1380; 12_000])
        + &evento("segnale_perso", 3000, 2750)
        + &evento("segnale_ok", 4000, 1380)
        + &evento("segnale_perso", 10_000, 2750);
    let secondo = file(2, 5, 0..6000);
    let c = aperta(
        "cons_segnale_perso",
        &[
            un_file("EMG000.CSV", primo, INIZIO),
            un_file("EMG001.CSV", secondo, INIZIO + 200_000),
        ],
    );
    let zone: Vec<_> = c
        .grafico(None, 1000)
        .unwrap()
        .difetti
        .iter()
        .filter(|d| d.nome == Some("Elettrodi staccati"))
        .map(|d| (d.da_ms - INIZIO, d.a_ms.unwrap() - INIZIO))
        .collect();
    assert_eq!(zone, [(29_000, 41_000), (99_000, 120_000)]);
}

// Segnaposti di attività.

/// Due minuti a 1380 mV, con quattro tratti sopra il riposo: 2,3 s da 19 s, 0,3 s da 50 s,
/// 3 s da 68 s e 2 s da 80 s.
fn attivi() -> String {
    valori((0..12_000).map(|i| match i {
        1900..2000 | 6800..7000 | 8000..8200 => 1410,
        2000..2130 | 7000..7100 => 1473,
        5000..5030 => 1430,
        _ => 1380,
    }))
}

/// Le righe dei segnaposti: numero, ora, durata, dettaglio e stato.
fn segnaposti(c: &Consultazione) -> Vec<[String; 5]> {
    let voci = c.voci().unwrap().voci.into_iter();
    voci.filter(|v| v.genere == Genere::Segnaposto)
        .map(|v| [v.n, v.inizio, v.durata, v.dettaglio, v.stato.into()])
        .collect()
}

/// La sessione con i quattro tratti, in una cartella di lavoro.
fn con_attivita(nome: &str) -> (Consultazione, PathBuf) {
    let prova = cartella_di_prova(nome);
    let sessioni = prova.join("sessioni");
    let gruppi = [un_file("EMG000.CSV", attivi(), INIZIO)];
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &gruppi);
    let mut c = roma();
    c.apri(&sessioni, &nome).unwrap();
    (c, sessioni.join(nome))
}

/// Il campo `attivita` come lo scriveva EP-18, con soglia e durata del pad.
fn di_ep_18(c: &mut Consultazione, dir: &Path, cancellati: &[(i64, i64)]) {
    let ns = |ms: i64| ((INIZIO + ms) * 1_000_000).to_string();
    let cancellati: Vec<_> = cancellati
        .iter()
        .map(|&(da, a)| serde_json::json!({"inizio_unix_ns": ns(da), "fine_unix_ns": ns(a)}))
        .collect();
    let file = dir.join("sessione.json");
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    json["attivita"] =
        serde_json::json!({"soglia_mv": 25, "durata_ms": 500, "cancellati": cancellati});
    fs::write(&file, json.to_string()).unwrap();
    riapri(c, dir);
}

/// Le fasce della notte intera, in ms dall'inizio.
fn fasce(c: &Consultazione) -> Vec<(String, i64, i64)> {
    let g = c.grafico(None, 1000).unwrap();
    let fasce = g.segnaposti.fasce.into_iter();
    fasce
        .map(|f| (f.n, f.da_ms - INIZIO, f.a_ms - INIZIO))
        .collect()
}

/// La colonna a fianco del grafico legge le fasce, complete nella vista: ognuna porta ciò che
/// la riga e l'etichetta mostrano.
#[test]
fn le_fasce_portano_tipo_durata_e_dettaglio() {
    let (c, _) = con_attivita("att_fasce");
    let fasce = c.grafico(None, 1000).unwrap().segnaposti.fasce;
    let lette: Vec<_> = fasce
        .iter()
        .map(|f| {
            (
                f.inizio.as_str(),
                f.tipo,
                f.durata.as_str(),
                f.dettaglio.as_str(),
            )
        })
        .collect();
    assert_eq!(
        lette,
        [
            ("18:59:49", "lunga", "2,3 s", "2,3 s, +93 mV, forza 150,9"),
            ("19:00:20", "breve", "0,3 s", "0,3 s, +50 mV, forza 15"),
            ("19:00:38", "lunga", "3 s", "3 s, +93 mV, forza 153"),
            ("19:00:50", "breve", "2 s", "2 s, +30 mV, forza 60"),
        ]
    );
}

#[test]
fn i_segnaposti_stanno_in_tabella_e_sul_grafico() {
    let (c, _) = con_attivita("att_tabella");
    assert_eq!(
        segnaposti(&c),
        [
            voce([
                "S1",
                "18:59:49",
                "2,3 s",
                "2,3 s, +93 mV, forza 150,9",
                "Automatico"
            ]),
            voce([
                "S2",
                "19:00:20",
                "0,3 s",
                "0,3 s, +50 mV, forza 15",
                "Automatico"
            ]),
            voce([
                "S3",
                "19:00:38",
                "3 s",
                "3 s, +93 mV, forza 153",
                "Automatico"
            ]),
            voce([
                "S4",
                "19:00:50",
                "2 s",
                "2 s, +30 mV, forza 60",
                "Automatico"
            ]),
        ]
    );
    let voci = c.voci().unwrap();
    assert_eq!(voci.tipi, [0, 2, 2]);
    // La voce dice il tipo, l'intervallo ha inizio e fine.
    let prima = &voci.voci[0];
    assert_eq!(
        (prima.famiglia, prima.voce.as_str(), prima.fine.as_str()),
        (Famiglia::Rilevati, "Lunga", "18:59:51")
    );
    let tipi: Vec<_> = voci.voci.iter().map(|v| v.tipo).collect();
    assert_eq!(
        tipi,
        [Some("lunga"), Some("breve"), Some("lunga"), Some("breve")]
    );
    let g = c.grafico(None, 1000).unwrap();
    assert_eq!((g.segnaposti.soglia_mv, g.segnaposti.quanti), (5, 4));
    assert_eq!(
        fasce(&c),
        [
            ("S1".into(), 19_000, 21_300),
            ("S2".into(), 50_000, 50_300),
            ("S3".into(), 68_000, 71_000),
            ("S4".into(), 80_000, 82_000)
        ]
    );
    // In una vista ci sono solo le sue fasce, ma il conteggio è di tutta la notte.
    let g = c.grafico(attorno(INIZIO + 50_000, SECONDI), 1000).unwrap();
    assert_eq!((g.segnaposti.quanti, g.segnaposti.fasce.len()), (4, 1));
    assert_eq!(g.segnaposti.fasce[0].n, "S2");
}

#[test]
fn il_riposo_riparte_dopo_wifi_spento_e_a_ogni_accensione() {
    // A 60 s si spegne il Wi-Fi e tutto sale di 40 mV: non è attività.
    let gradino = || valori((0..12_000).map(|i| if i < 6000 { 1380 } else { 1420 }));
    let spento = gradino() + &evento("wifi_spento", 6000, 0);
    let c = aperta("att_wifi", &[un_file("EMG000.CSV", spento, INIZIO)]);
    assert_eq!(segnaposti(&c).len(), 0);
    let c = aperta(
        "att_senza_wifi",
        &[un_file("EMG000.CSV", gradino(), INIZIO)],
    );
    assert_eq!(segnaposti(&c).len(), 1);
    // Lo stesso tra due accensioni attaccate.
    let c = aperta(
        "att_accensioni",
        &[
            un_file("EMG000.CSV", valori([1380; 6000]), INIZIO),
            un_file("EMG001.CSV", valori([1420; 6000]), INIZIO + 60_000),
        ],
    );
    assert_eq!(segnaposti(&c).len(), 0);
}

#[test]
fn col_wifi_acceso_e_zona_grigia_e_non_ci_sono_segnaposti() {
    // Il Wi-Fi si spegne a 30 s: la stretta di 20 s sta prima.
    let testo = attivi() + &evento("wifi_spento", 3000, 0);
    let c = aperta("att_wifi_acceso", &[un_file("EMG000.CSV", testo, INIZIO)]);
    let g = c.grafico(None, 1000).unwrap();
    let zone: Vec<_> = g
        .difetti
        .iter()
        .map(|d| (d.da_ms - INIZIO, d.a_ms.unwrap() - INIZIO, d.nome))
        .collect();
    assert_eq!(zone, [(0, 30_000, Some("Wi-Fi acceso"))]);
    assert!(!g.segnaposti.fasce.is_empty());
    assert!(g
        .segnaposti
        .fasce
        .iter()
        .all(|f| f.da_ms >= INIZIO + 30_000));
    // Senza `wifi_spento` non si esclude nulla.
    let c = aperta("att_wifi_mai", &[un_file("EMG000.CSV", attivi(), INIZIO)]);
    let g = c.grafico(None, 1000).unwrap();
    assert!(g.difetti.is_empty());
    assert_eq!(g.segnaposti.fasce[0].da_ms, INIZIO + 19_000);
}

#[test]
fn un_wifi_spento_oltre_i_campioni_non_esclude_nulla() {
    // I campioni vanno da 0 a 11.999.
    for (nome, indice) in [("att_wifi_oltre", 12_000), ("att_wifi_lontano", 1_000_000)] {
        let testo = attivi() + &evento("wifi_spento", indice, 0);
        let c = aperta(nome, &[un_file("EMG000.CSV", testo, INIZIO)]);
        let g = c.grafico(None, 1000).unwrap();
        assert!(g.difetti.is_empty(), "{indice}");
        assert_eq!(g.segnaposti.quanti, 4, "{indice}");
        assert_eq!(g.senza_riposo, None, "{indice}");
    }
}

#[test]
fn di_ogni_accensione_vale_il_primo_wifi_spento() {
    let spento = |campione| evento("wifi_spento", campione, 0);
    let c = aperta(
        "att_wifi_primo",
        &[
            un_file("EMG000.CSV", valori([1380; 6000]) + &spento(500), INIZIO),
            un_file(
                "EMG001.CSV",
                valori([1380; 6000]) + &spento(1000) + &spento(4000),
                INIZIO + 60_000,
            ),
        ],
    );
    let zone: Vec<_> = c
        .grafico(None, 1000)
        .unwrap()
        .difetti
        .iter()
        .filter(|d| d.nome == Some("Wi-Fi acceso"))
        .map(|d| (d.da_ms - INIZIO, d.a_ms.unwrap() - INIZIO))
        .collect();
    assert_eq!(zone, [(0, 5_000), (60_000, 70_000)]);
}

#[test]
fn dove_il_segnale_e_perso_non_ci_sono_segnaposti() {
    let testo = attivi() + &evento("segnale_perso", 1800, 2750) + &evento("segnale_ok", 2300, 1380);
    let c = aperta("att_persi", &[un_file("EMG000.CSV", testo, INIZIO)]);
    let ore: Vec<_> = segnaposti(&c).into_iter().map(|v| v[1].clone()).collect();
    assert_eq!(ore, ["19:00:20", "19:00:38", "19:00:50"]);
}

#[test]
fn ripristinare_riporta_solo_il_segnaposto_scelto() {
    // Tre picchi di +100 mV a 10, 14 e 18 s, cancellati da un tratto solo di un file di EP-18.
    let testo = valori((0..6000).map(|i| match i {
        1000..1050 | 1400..1450 | 1800..1850 => 1480,
        _ => 1380,
    }));
    let prova = cartella_di_prova("att_ripristina_uno");
    let gruppi = [un_file("EMG000.CSV", testo, INIZIO)];
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &gruppi);
    let dir = prova.join("sessioni").join(&nome);
    let mut c = roma();
    c.apri(&prova.join("sessioni"), &nome).unwrap();
    di_ep_18(&mut c, &dir, &[(10_000, 18_500)]);
    assert_eq!(c.voci().unwrap().cancellati, 3);
    let voci = c.ripristina((INIZIO + 14_000, INIZIO + 14_500)).unwrap();
    assert_eq!((voci.segnaposti, voci.cancellati), (1, 2));
    riapri(&mut c, &dir);
    let voci = c.voci().unwrap();
    assert_eq!((voci.segnaposti, voci.cancellati), (1, 2));
    assert_eq!(fasce(&c), [("S1".into(), 14_000, 14_500)]);
    // La prima scrittura toglie soglia e durata del pad.
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join("sessione.json")).unwrap()).unwrap();
    assert_eq!(json["attivita"]["regola"], 1);
    assert_eq!(json["attivita"].as_object().unwrap().len(), 2);
}

fn tre_righe(c: &Consultazione) -> Vec<(String, &'static str)> {
    let voci = c.voci().unwrap().voci.into_iter();
    voci.filter(|v| v.genere == Genere::Segnaposto)
        .map(|v| (v.inizio, v.stato))
        .collect()
}

fn righe_attese(stati: [(&str, &'static str); 4]) -> Vec<(String, &'static str)> {
    stati.map(|(ora, stato)| (ora.into(), stato)).into()
}

#[test]
fn si_cancella_e_si_ripristina() {
    let (mut c, dir) = con_attivita("att_cancella");
    let prima = (INIZIO + 19_000, INIZIO + 21_300);
    let terza = (INIZIO + 68_000, INIZIO + 71_000);
    let voci = c.cancella(prima).unwrap();
    assert_eq!((voci.segnaposti, voci.cancellati), (3, 1));
    let voci = c.cancella(terza).unwrap();
    assert_eq!((voci.segnaposti, voci.cancellati), (2, 2));
    assert_eq!(voci.tipi, [0, 2, 0]);
    assert_eq!(
        tre_righe(&c),
        righe_attese([
            ("18:59:49", "Eliminato"),
            ("19:00:20", "Automatico"),
            ("19:00:38", "Eliminato"),
            ("19:00:50", "Automatico")
        ])
    );
    let numeri: Vec<_> = fasce(&c).into_iter().map(|f| f.0).collect();
    assert_eq!(numeri, ["S1", "S2"]);
    // Ciò che non c'è non si cancella e non si ripristina.
    let scritto = fs::read_to_string(dir.join("sessione.json")).unwrap();
    assert!(c.cancella(prima).is_err());
    assert!(c.ripristina((INIZIO + 50_000, INIZIO + 50_300)).is_err());
    assert_eq!(
        fs::read_to_string(dir.join("sessione.json")).unwrap(),
        scritto
    );
    // Riaprendo resta cancellata.
    riapri(&mut c, &dir);
    assert_eq!(c.voci().unwrap().cancellati, 2);
    let voci = c.ripristina(prima).unwrap();
    assert_eq!((voci.segnaposti, voci.cancellati), (3, 1));
    riapri(&mut c, &dir);
    assert_eq!(
        tre_righe(&c),
        righe_attese([
            ("18:59:49", "Automatico"),
            ("19:00:20", "Automatico"),
            ("19:00:38", "Eliminato"),
            ("19:00:50", "Automatico")
        ])
    );
}

/// La colonna barra i cancellati al loro posto: il grafico li porta a parte, solo quelli in
/// vista, e il disegno resta quello dei soli segnaposti.
#[test]
fn il_grafico_porta_anche_i_cancellati_in_vista() {
    let (mut c, _) = con_attivita("att_cancellati_vista");
    let prima = (INIZIO + 19_000, INIZIO + 21_300);
    c.cancella(prima).unwrap();
    let g = c.grafico(None, 1000).unwrap().segnaposti;
    assert_eq!((g.fasce.len(), g.quanti), (3, 3));
    let cancellate: Vec<_> = g
        .cancellate
        .iter()
        .map(|f| (f.da_ms, f.a_ms, f.tipo, f.inizio.as_str()))
        .collect();
    assert_eq!(cancellate, [(prima.0, prima.1, "lunga", "18:59:49")]);
    let dopo = c.grafico(attorno(INIZIO + 80_000, SECONDI), 1000).unwrap();
    assert!(dopo.segnaposti.cancellate.is_empty());
}

#[test]
fn gli_istanti_saltano_i_cancellati() {
    let (mut c, _) = con_attivita("att_istanti");
    let voci = c.cancella((INIZIO + 19_000, INIZIO + 21_300)).unwrap();
    let istanti: Vec<_> = voci
        .istanti
        .iter()
        .map(|&(ms, tipo)| (ms - INIZIO, tipo))
        .collect();
    assert_eq!(
        istanti,
        [(50_000, "breve"), (68_000, "lunga"), (80_000, "breve")]
    );
}

#[test]
fn i_cancellati_di_ep_18_valgono_se_coprono_almeno_meta() {
    let (mut c, dir) = con_attivita("att_ep_18");
    // Tratti cancellati con la soglia di prima, a 40 mV. La prima ora dura 2,3 s, di cui 1,3
    // cancellati: resta nascosta. La terza dura 3 s, di cui 1 solo cancellato: torna.
    di_ep_18(&mut c, &dir, &[(20_000, 21_300), (70_000, 71_000)]);
    let voci = c.voci().unwrap();
    assert_eq!(voci.attivita_guasto, None);
    assert_eq!((voci.segnaposti, voci.cancellati), (3, 1));
    let da: Vec<_> = fasce(&c).into_iter().map(|f| f.1).collect();
    assert_eq!(da, [50_000, 68_000, 80_000]);
}

#[test]
fn se_non_si_scrive_o_il_file_e_cambiato_non_cambia_nulla() {
    let (mut c, dir) = con_attivita("att_scrittura");
    let file = dir.join("sessione.json");
    let letto = fs::read_to_string(&file).unwrap();
    let prima = (INIZIO + 19_000, INIZIO + 21_300);
    fs::create_dir(dir.join(".sessione.json.tmp")).unwrap();
    let errore = c.cancella(prima).unwrap_err();
    assert!(errore.starts_with("Non riesco a scrivere"), "{errore}");
    assert_eq!((c.voci().unwrap().cancellati, segnaposti(&c).len()), (0, 4));
    assert_eq!(fs::read_to_string(&file).unwrap(), letto);
    fs::remove_dir(dir.join(".sessione.json.tmp")).unwrap();
    fs::write(&file, format!("{letto} ")).unwrap();
    assert!(c
        .cancella(prima)
        .unwrap_err()
        .contains("cambiato sul disco"));
    assert_eq!(c.voci().unwrap().cancellati, 0);
    assert_eq!(fs::read_to_string(&file).unwrap(), format!("{letto} "));
}

#[test]
fn un_campo_attivita_illeggibile_si_avvisa_e_non_si_sovrascrive() {
    let (mut c, dir) = con_attivita("att_illeggibile");
    assert_eq!(c.voci().unwrap().attivita_guasto, None);
    assert!(c.grafico(None, 100).unwrap().segnaposti.cancellabili);
    let file = dir.join("sessione.json");
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    json["attivita"] = serde_json::json!("rotto");
    fs::write(&file, json.to_string()).unwrap();
    riapri(&mut c, &dir);
    assert!(c
        .voci()
        .unwrap()
        .attivita_guasto
        .unwrap()
        .contains("avvenimenti eliminati"));
    // Sul grafico non si offre di cancellare.
    assert!(!c.grafico(None, 100).unwrap().segnaposti.cancellabili);
    // Si guarda lo stesso, ma non si cancella.
    assert_eq!(fasce(&c).len(), 4);
    assert!(c.cancella((INIZIO + 19_000, INIZIO + 21_300)).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), json.to_string());
}

#[test]
fn in_tabella_al_massimo_500_segnaposti() {
    // 520 scatti di 0,3 s, uno ogni 1,5 s.
    let testo = valori((0..78_000).map(|i| if i % 150 < 30 { 1430 } else { 1380 }));
    let c = aperta("att_tante", &[un_file("EMG000.CSV", testo, INIZIO)]);
    let voci = c.voci().unwrap();
    assert_eq!((voci.segnaposti, voci.voci.len()), (520, 500));
    assert_eq!(voci.voci[499].n, "S500");
    assert_eq!(c.grafico(None, 100).unwrap().segnaposti.quanti, 520);
    // Il navigatore arriva anche oltre le 500 righe: gli istanti ci sono tutti, con il tipo.
    assert_eq!(voci.istanti.len(), 520);
    assert_eq!(voci.istanti[519], (INIZIO + 778_500, "breve"));
}

#[test]
fn oltre_le_500_righe_ogni_tipo_ha_le_sue() {
    // 520 scatti di 0,3 s e in coda uno di 0,1 s: nel filtro "Punte" si deve vedere.
    let testo = valori((0..78_200).map(|i| match i {
        78_100..78_110 => 1430,
        ..78_000 if i % 150 < 30 => 1430,
        _ => 1380,
    }));
    let c = aperta("att_tipi_tanti", &[un_file("EMG000.CSV", testo, INIZIO)]);
    let voci = c.voci().unwrap();
    assert_eq!(voci.tipi, [1, 520, 0]);
    assert_eq!(voci.segnaposti, 521);
    assert_eq!(voci.voci.len(), 501);
    assert_eq!(voci.voci[500].n, "S521");
    assert_eq!(voci.voci[500].tipo, Some("punta"));
}

#[test]
#[ignore = "misura i tempi: cargo test --release --locked otto_ore -- --ignored --nocapture"]
fn otto_ore_con_tanti_segnaposti() {
    let prova = cartella_di_prova("att_otto_ore");
    // Il caso peggiore: uno scatto di 50 ms ogni 1,06 s, ognuno un segnaposto.
    let testo = valori((0..2_880_000).map(|i| if i % 106 < 5 { 1500 } else { 1380 }));
    let gruppi = [un_file("EMG000.CSV", testo, INIZIO)];
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &gruppi);
    let mut c = roma();
    c.apri(&prova.join("sessioni"), &nome).unwrap();
    let inizio = std::time::Instant::now();
    let g = c.grafico(None, 1200).unwrap();
    let voci = c.voci().unwrap();
    let tempo = inizio.elapsed();
    println!(
        "grafico e tabella: {tempo:?}, {} segnaposti",
        voci.segnaposti
    );
    assert_eq!(
        (voci.segnaposti, g.segnaposti.fasce.len()),
        (27_170, 27_170)
    );
    assert!(tempo.as_millis() < 100, "{tempo:?}");
    fs::remove_dir_all(prova).unwrap();
}

// Media mobile.

/// Trenta secondi: 1300 mV, da 5 s 1500, saturo (0 mV) da 7 s a 7,1 s, un buco da 9 s a
/// 9,5 s e dopo 1700.
fn per_la_media() -> String {
    let riga_di = |i: u32| {
        let mv = match i {
            0..500 => 1300,
            700..710 => 0,
            500..900 => 1500,
            _ => 1700,
        };
        riga(i, mv)
    };
    intestazione(0, 1) + &(0..900).chain(950..3000).map(riga_di).collect::<String>()
}

#[test]
fn la_media_mobile_non_usa_i_difetti_e_non_attraversa_i_buchi() {
    let gruppi = [un_file("EMG000.CSV", per_la_media(), INIZIO)];
    let c = aperta("media_mobile", &gruppi);
    let vista = attorno(INIZIO + 5_000, SECONDI);
    assert!(c.grafico(vista, 1000).unwrap().media.is_none());

    let media = c.grafico_con_media(vista, 1000, Some(1)).unwrap().media;
    let media = media.unwrap();
    // Tre tratti: si ferma nel difetto e nel buco.
    let estremi: Vec<(i64, i64)> = media
        .iter()
        .map(|t| {
            (
                t[0][0] as i64 - INIZIO,
                t.last().unwrap()[0] as i64 - INIZIO,
            )
        })
        .collect();
    assert_eq!(estremi, [(0, 6990), (7100, 8990), (9500, 9990)]);
    let alle = |ms: i64| {
        let p = media.iter().flatten().find(|p| p[0] as i64 == INIZIO + ms);
        p.unwrap()[1]
    };
    // Mezzo secondo per lato: 51 campioni a 1300 e 50 a 1500.
    assert_eq!(alle(4990), (51.0 * 1300.0 + 50.0 * 1500.0) / 101.0);
    // Accanto al difetto e al buco contano solo i campioni buoni del proprio tratto.
    assert_eq!(alle(6990), 1500.0);
    assert_eq!(alle(7100), 1500.0);
    assert_eq!(alle(8990), 1500.0);
    assert_eq!(alle(9500), 1700.0);

    // Al bordo della vista entrano anche i campioni appena fuori.
    let dopo = c
        .grafico_con_media(attorno(INIZIO + 10_000, SECONDI), 1000, Some(1))
        .unwrap();
    let prima = dopo.media.unwrap()[0][0];
    assert_eq!(prima[0] as i64, INIZIO + 5_000);
    assert_eq!(prima[1], (50.0 * 1300.0 + 51.0 * 1500.0) / 101.0);
}

/// "Mostra nella cartella": il percorso è quello della sessione aperta, deciso in Rust.
#[test]
fn la_cartella_da_mostrare_e_quella_della_sessione_aperta() {
    assert!(roma().cartella_sessione().is_err());
    let prova = cartella_di_prova("cons_mostra");
    let sessione = salva(&prova, "Europe/Rome", Origine::Mac, &la_notte());
    let mut c = roma();
    c.apri(&prova.join("sessioni"), &sessione).unwrap();
    let cartella = prova.join("sessioni").join(&sessione);
    assert_eq!(c.cartella_sessione().unwrap(), cartella);
    std::fs::rename(&cartella, prova.join("spostata")).unwrap();
    assert_eq!(
        c.cartella_sessione().unwrap_err(),
        "La cartella della sessione non c'è più."
    );
}
