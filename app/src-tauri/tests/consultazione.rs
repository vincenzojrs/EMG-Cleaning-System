// La consultazione, su cartelle temporanee create come quelle vere e dati sintetici.
mod sintetico;

use emgpap::consultazione::{Campo, Consultazione, Genere, Grafico, Note, Rifiuto, Voce};
use emgpap::contrazioni::{Esito as Parere, Regola, Tipo};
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

/// Una sessione già aperta una volta, senza contrazioni: riaprendola `decisioni.json` resta.
fn gia_vista(dir: &Path) {
    let testo = "{\"da_rivedere\":0,\"decisioni\":[],\"versione\":1}\n";
    fs::write(dir.join("decisioni.json"), testo).unwrap();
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

/// Le voci dei difetti.
fn difetti(c: &Consultazione) -> Vec<Voce> {
    let voci = c.voci().unwrap().voci.into_iter();
    voci.filter(|v| v.genere == Genere::Difetto).collect()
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
    gia_vista(&sessioni.join(&nome));
    let prima = leggi();
    let mut c = roma();
    assert!(c.aperta().is_none());
    assert!(c.grafico(None, 1000).is_err());
    c.apri(&sessioni, &nome).unwrap();
    c.grafico(None, 1000).unwrap();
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
    let tutta = c.grafico(None, 4000).unwrap();
    assert_eq!(tutta.tratti.len(), 3);
    assert_eq!(
        tutta.buchi.as_deref(),
        Some("2 tratti senza campioni in quello che vedi, 3 min in tutto.")
    );
    // Dentro il riavvio non c'è niente da disegnare.
    let vuoto = c
        .grafico(attorno(INIZIO + 1_900_000, SECONDI), 1000)
        .unwrap();
    assert!(vuoto.tratti.is_empty() && vuoto.scala.is_empty());
    assert_eq!(
        vuoto.buchi.as_deref(),
        Some("1 tratto senza campioni in quello che vedi, 10 s in tutto.")
    );
    let pieno = c.grafico(attorno(INIZIO + 500_000, SECONDI), 1000).unwrap();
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
    assert!(
        errore.starts_with("Non riesco a scrivere annotations.csv"),
        "{errore}"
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
fn la_tabella_dei_difetti_ha_tipo_ora_e_durata() {
    let mut c = aperta("cons_difetti", &con_difetti());
    let righe = difetti(&c);
    let righe: Vec<_> = righe
        .iter()
        .map(|r| {
            (
                r.n.as_str(),
                r.dettaglio.as_str(),
                r.inizio.as_str(),
                r.durata.as_str(),
                r.inizio_ms - INIZIO,
            )
        })
        .collect();
    assert_eq!(
        righe,
        [
            ("D1", "Salto isolato", "18:59:50", "un campione", 20_000),
            ("D2", "Elettrodi staccati", "19:00:29", "32 s", 59_000),
            ("D3", "Campioni persi", "19:01:10", "1 s", 100_000),
        ]
    );
    c.chiudi();
    assert!(c.voci().is_err());
    // Sotto il secondo, e la saturazione.
    let testo = valori((0..3000).map(|i| if i == 1500 { 3 } else { 1380 }));
    let c = aperta(
        "cons_difetti_brevi",
        &[un_file("EMG000.CSV", testo, INIZIO)],
    );
    let righe = difetti(&c);
    let saturo = righe.iter().find(|r| r.dettaglio == "Saturazione").unwrap();
    assert_eq!(saturo.durata, "meno di 1 s");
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
    assert!(!tutta.riposo.is_empty() && tutta.riposo.len() <= 100);
    assert!(tutta.riposo.iter().all(|p| p[1] == 1380.0));
    // I punti del riposo stanno dove la curva ha campioni: i buchi restano buchi.
    let ms: Vec<f64> = punti(&tutta).iter().map(|p| p[0]).collect();
    assert_eq!(tutta.riposo.iter().map(|p| p[0]).collect::<Vec<_>>(), ms);
    let dentro = c.grafico(attorno(INIZIO + 75_000, SECONDI), 1000).unwrap();
    assert_eq!(in_vista(&dentro), [("D2".into(), 59_000, Some(91_000))]);
    assert_eq!(dentro.riposo.len(), 1000);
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
    // Nessun campione buono in vista: ci stanno i 2750 e il riposo.
    let scala = scala_a(&c, 75);
    assert!(scala[0] <= 1380 && scala[scala.len() - 1] >= 2750);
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

#[test]
fn sul_grafico_il_distacco_ha_il_suo_nome() {
    let c = aperta("cons_nome_distacco", &con_difetti());
    let g = c.grafico(None, 1000).unwrap();
    let nomi: Vec<_> = g.difetti.iter().map(|d| d.nome).collect();
    assert_eq!(nomi, [None, Some("Elettrodi staccati"), None]);
    assert_eq!(g.normalizzato.metodo, "volte il riposo");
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
fn difetti_note_e_marcatori_stanno_in_un_elenco_in_ordine_di_ora() {
    // Distacco da 59 a 91 s; marcatori a 10, 59 e 100 s.
    let testo = valori((0..12_000).map(|i| if (6000..9000).contains(&i) { 2750 } else { 1380 }))
        + &evento("marcatore", 1000, 0)
        + &evento("marcatore", 5900, 0)
        + &evento("marcatore", 10_000, 0)
        // Un indice rovinato non è una voce.
        + &evento("marcatore", 4_000_000_000, 0);
    let mut c = aperta("cons_voci", &[un_file("EMG000.CSV", testo, INIZIO)]);
    // La stessa ora del difetto e del marcatore: D, N, M.
    scrivi(&mut c, None, "19:00:29", "19:00:44", "Sveglia").unwrap();
    scrivi(&mut c, None, "19:00:40", "", "Acqua").unwrap();
    assert_eq!(
        voci(&c),
        [
            voce([
                "M1",
                "18:59:40",
                "-",
                "Pulsante dell'apparecchio",
                "Marcatore"
            ]),
            voce(["D1", "19:00:29", "32 s", "Elettrodi staccati", "Automatico"]),
            voce(["N1", "19:00:29", "15 s", "Sveglia", "A mano"]),
            voce([
                "M2",
                "19:00:29",
                "-",
                "Pulsante dell'apparecchio",
                "Marcatore"
            ]),
            voce(["N2", "19:00:40", "-", "Acqua", "A mano"]),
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
    let nota = &elenco.voci[2];
    assert_eq!(nota.genere, Genere::Nota);
    assert_eq!(nota.id, Some(c.note().unwrap().note[0].id));
    assert_eq!(
        (nota.fine.as_str(), nota.inizio_ms),
        ("19:00:44", INIZIO + 59_000)
    );
    assert_eq!(
        (
            elenco.voci[0].genere,
            elenco.voci[1].genere,
            elenco.voci[1].id
        ),
        (Genere::Marcatore, Genere::Difetto, None)
    );
}

#[test]
fn una_notte_senza_voci_e_le_note_illeggibili() {
    let gruppi = [un_file("EMG000.CSV", valori([1380; 6000]), INIZIO)];
    let c = aperta("cons_voci_vuote", &gruppi);
    assert!(voci(&c).is_empty());
    // Con le note illeggibili restano difetti e marcatori.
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
    let righe = difetti(&c);
    assert_eq!(righe.len(), 1);
    assert_eq!(righe[0].dettaglio, "Elettrodi staccati");
    // Il margine non esce dalla registrazione: inizia e finisce con lei.
    assert_eq!(
        (righe[0].inizio.as_str(), righe[0].durata.as_str()),
        ("18:59:30", "1 min")
    );
    assert_eq!(righe[0].inizio_ms, INIZIO);
    let g = c.grafico(None, 1000).unwrap();
    assert_eq!(g.difetti[0].a_ms, Some(INIZIO + 60_000));
    assert!(g.riposo.is_empty() && !g.tratti.is_empty() && !g.scala.is_empty());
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
    gia_vista(&sessioni.join(&nome));
    let prima = impronte();
    let mut c = roma();
    c.apri(&sessioni, &nome).unwrap();
    c.voci().unwrap();
    c.grafico(None, 1000).unwrap();
    assert_eq!(impronte(), prima);
}

#[test]
fn i_salti_uniti_dicono_la_durata_vera() {
    let durate = |nome, da: u32, a: u32| -> Vec<(String, String)> {
        let testo = valori((0..12_000).map(|i| {
            if (da..a).contains(&i) && i % 2 == 1 {
                1700
            } else {
                1380
            }
        }));
        let c = aperta(nome, &[un_file("EMG000.CSV", testo, INIZIO)]);
        let righe = difetti(&c).into_iter();
        righe.map(|r| (r.dettaglio, r.durata)).collect()
    };
    let salto = |durata: &str| [("Salto isolato".to_string(), durata.to_string())];
    // 1380 e 1700 alternati per un minuto, per tre campioni e un campione solo.
    assert_eq!(durate("cons_salti_minuto", 1000, 7000), salto("59 s"));
    assert_eq!(durate("cons_salti_tre", 1001, 1004), salto("meno di 1 s"));
    assert_eq!(durate("cons_salto_solo", 1001, 1002), salto("un campione"));
}

/// Un minuto a 1380 mV con 1 s a 1480 (da 20 s) e a 1580 (da 40 s), poi gli elettrodi
/// staccati dal secondo 50.
fn con_strette() -> Vec<Gruppo> {
    let testo = valori((0..6000).map(|i| match i {
        2000..2100 => 1480,
        4000..4100 => 1580,
        5000.. => 2750,
        _ => 1380,
    }));
    vec![un_file("EMG000.CSV", testo, INIZIO)]
}

/// La sessione delle strette aperta, con la sua cartella.
fn strette_aperte(nome: &str) -> (Consultazione, PathBuf) {
    let prova = cartella_di_prova(nome);
    let sessioni = prova.join("sessioni");
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &con_strette());
    let mut c = roma();
    c.apri(&sessioni, &nome).unwrap();
    (c, sessioni.join(nome))
}

/// Il valore normalizzato a `secondo` dall'inizio, se c'è.
fn normalizzato(c: &Consultazione, secondo: i64) -> Option<f64> {
    let centro = INIZIO + secondo * 1000;
    let g = c.grafico(attorno(centro, SECONDI), 1000).unwrap();
    let punti = g.normalizzato.tratti.concat();
    let ms = (INIZIO + secondo * 1000) as f64;
    punti.iter().find(|p| p[0] == ms).map(|p| p[1])
}

fn colonna(c: &Consultazione, dir: &Path) -> &'static str {
    c.elenco(dir.parent()).sessioni[0].normalizzazione
}

const RIPOSO: &str = "Segnale normalizzato - metodo: volte il riposo";
const MASSIMO: &str = "Segnale normalizzato - metodo: % del massimo volontario";

fn titolo(c: &Consultazione) -> String {
    let g = c.grafico(None, 1000).unwrap();
    g.normalizzato.titolo
}

#[test]
fn senza_prova_si_vedono_le_volte_il_riposo() {
    let (c, dir) = strette_aperte("norm_riposo");
    assert_eq!(titolo(&c), RIPOSO);
    assert_eq!(colonna(&c, &dir), "Volte il riposo");
    // La mediana è 0: l'unità è il minimo di 3 mV. 0 = riposo.
    assert_eq!(normalizzato(&c, 10), Some(0.0));
    assert_eq!(normalizzato(&c, 20), Some(100.0 / 3.0));
    // Elettrodi staccati: vuoto, non zero.
    assert_eq!(normalizzato(&c, 55), None);
    let g = c.grafico(None, 100).unwrap();
    let n = &g.normalizzato;
    assert_eq!((n.unita, n.vuoto.as_deref(), n.avviso), ("x", None, None));
    assert_eq!(n.scala, [0, 20, 40, 60, 80]);
    assert!(n
        .tratti
        .concat()
        .iter()
        .all(|p| p[0] < (INIZIO + 49_000) as f64));
    assert!(!g.tratti.concat().is_empty());
}

#[test]
fn con_la_prova_si_vede_la_percentuale_del_massimo() {
    let (mut c, dir) = strette_aperte("norm_massimo");
    let uno = (INIZIO + 19_000, INIZIO + 22_000);
    // I due clic vanno in qualsiasi ordine.
    let due = c
        .controlla_tratto(INIZIO + 42_000, INIZIO + 39_000)
        .unwrap();
    assert_eq!(due, (INIZIO + 39_000, INIZIO + 42_000));
    c.salva_prova(&[uno]).unwrap();
    assert_eq!(titolo(&c), MASSIMO);
    assert_eq!(normalizzato(&c, 20), Some(100.0));
    assert_eq!(normalizzato(&c, 40), Some(200.0));
    // Con due tratti vale il più alto; in ordine di inizio.
    c.salva_prova(&[due, uno]).unwrap();
    assert_eq!(normalizzato(&c, 20), Some(50.0));
    assert_eq!(c.prova().unwrap().tratti, [uno, due]);
    assert_eq!(c.grafico(None, 1000).unwrap().normalizzato.unita, "%");
    assert_eq!(colonna(&c, &dir), "% del massimo");
    // Riaprendo è uguale.
    let mut altra = roma();
    altra
        .apri(
            dir.parent().unwrap(),
            dir.file_name().unwrap().to_str().unwrap(),
        )
        .unwrap();
    assert_eq!(altra.prova().unwrap().tratti, [uno, due]);
    assert_eq!(normalizzato(&altra, 20), Some(50.0));
    // Salvare senza tratti toglie la prova.
    c.salva_prova(&[]).unwrap();
    assert_eq!(
        (titolo(&c), colonna(&c, &dir)),
        (RIPOSO.into(), "Volte il riposo")
    );
    let json = fs::read_to_string(dir.join("sessione.json")).unwrap();
    assert!(!json.contains("prova_massimo"), "{json}");
}

#[test]
fn un_tratto_che_non_vale_si_rifiuta_con_il_motivo() {
    let (mut c, dir) = strette_aperte("norm_rifiuti");
    let prima = fs::read(dir.join("sessione.json")).unwrap();
    let motivo = |da: i64, a: i64| c.controlla_tratto(INIZIO + da, INIZIO + a).unwrap_err();
    let corto = "Il tratto non ha 500 ms di segnale buono di fila.";
    assert_eq!(motivo(20_000, 20_400), corto);
    assert_eq!(motivo(20_000, 20_000), corto);
    assert_eq!(motivo(52_000, 55_000), corto);
    assert_eq!(
        motivo(90_000, 95_000),
        "Il tratto è fuori dalla notte registrata."
    );
    assert_eq!(motivo(5000, 8000), "Il tratto non supera il riposo.");
    let buono = (INIZIO + 19_000, INIZIO + 22_000);
    let storto = (INIZIO + 52_000, INIZIO + 55_000);
    assert_eq!(
        c.salva_prova(&[storto, buono]).unwrap_err(),
        "P2 non ha 500 ms di segnale buono di fila."
    );
    assert_eq!(fs::read(dir.join("sessione.json")).unwrap(), prima);
    assert_eq!(titolo(&c), RIPOSO);
}

#[test]
fn un_tratto_salvato_che_non_vale_piu_si_ignora() {
    let (mut c, dir) = strette_aperte("norm_ignorato");
    let file = dir.join("sessione.json");
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    let ns = |ms: i64| ((INIZIO + ms) * 1_000_000).to_string();
    let tratto = |da, a| serde_json::json!({"inizio_unix_ns": ns(da), "fine_unix_ns": ns(a)});
    json["prova_massimo"] = serde_json::json!([tratto(52_000, 55_000)]);
    fs::write(&file, json.to_string()).unwrap();
    riapri(&mut c, &dir);
    assert_eq!(titolo(&c), RIPOSO);
    assert_eq!(c.prova().unwrap().tratti.len(), 1);
    // La colonna dice che la prova è salvata.
    assert_eq!(colonna(&c, &dir), "% del massimo");

    // Un campo illeggibile: si apre, si vede il motivo e non si sovrascrive.
    json["prova_massimo"] = serde_json::json!("rotto");
    fs::write(&file, json.to_string()).unwrap();
    riapri(&mut c, &dir);
    let g = c.grafico(None, 1000).unwrap();
    assert_eq!(g.normalizzato.titolo, RIPOSO);
    assert!(g.normalizzato.avviso.unwrap().contains("prova_massimo"));
    assert!(c.prova().unwrap().guasto.is_some());
    assert_eq!(colonna(&c, &dir), "Volte il riposo");
    assert!(c.salva_prova(&[]).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), json.to_string());
}

#[test]
fn salvare_la_prova_non_tocca_gli_originali_e_la_notte_resta_la_stessa() {
    let prova = cartella_di_prova("norm_originali");
    let sessioni = prova.join("sessioni");
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &con_strette());
    let dir = sessioni.join(&nome);
    let impronte = || -> Vec<String> {
        ["originali/EMG000.CSV", "annotations.csv", "decisioni.json"]
            .iter()
            .map(|f| impronta(&fs::read(dir.join(f)).unwrap()))
            .collect()
    };
    gia_vista(&dir);
    let prima = impronte();
    let mut c = roma();
    c.apri(&sessioni, &nome).unwrap();
    let tratto = [(INIZIO + 19_000, INIZIO + 22_000)];
    c.salva_prova(&tratto).unwrap();
    assert_eq!(impronte(), prima);
    // Reimportando la stessa notte risulta già presente.
    let (files, inizio) = con_strette().remove(0);
    let testo = &files[0].1;
    let sessione = Sessione {
        app: "0.1.0".into(),
        fuso: "Europe/Rome".into(),
        originali: vec![Originale {
            percorso: prova.join("sd/EMG000.CSV"),
            nome: files[0].0.clone(),
            byte: testo.len() as u64,
            sha256: impronta(testo.as_bytes()),
        }],
        accensioni: vec![Accensione {
            file: vec![files[0].0.clone()],
            causa: Some(1),
            inizio_ms: Some(inizio),
            origine: Some(Origine::Mac),
        }],
    };
    assert_eq!(crea(&sessioni, &sessione), Ok(Esito::GiaPresente));
    // Un secondo salvataggio parte dal file scritto; una modifica da fuori lo ferma.
    c.salva_prova(&tratto).unwrap();
    fs::write(dir.join("sessione.json"), "{}").unwrap();
    assert!(c
        .salva_prova(&[])
        .unwrap_err()
        .contains("cambiato sul disco"));
    assert_eq!(c.prova().unwrap().tratti, tratto);
}

#[test]
fn senza_riposo_il_normalizzato_e_vuoto_e_dice_perche() {
    // 20 s: meno dei 30 s che servono al riposo.
    let gruppi = [un_file("EMG000.CSV", valori([1380; 2000]), INIZIO)];
    let c = aperta("norm_senza_riposo", &gruppi);
    let g = c.grafico(None, 1000).unwrap();
    assert!(g.normalizzato.tratti.is_empty() && g.normalizzato.scala.is_empty());
    assert!(g.normalizzato.vuoto.unwrap().contains("30 s"));
    assert_eq!(
        g.normalizzato.titolo,
        "Segnale normalizzato - Non disponibile"
    );
    assert_eq!(g.normalizzato.metodo, "Non disponibile");
    assert_eq!(
        c.controlla_tratto(INIZIO, INIZIO + 5000).unwrap_err(),
        "Senza il riposo stimato non si può usare la prova: in nessun minuto ci sono almeno 30 s di segnale buono."
    );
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
    // Il normalizzato è quello disegnato, e manca nei difetti.
    assert_eq!(valore(10_000).unwrap().normalizzato, Some(0.0));
    assert_eq!(valore(20_000).unwrap().normalizzato, None);
    assert_eq!(valore(75_000).unwrap().normalizzato, None);
    assert_eq!(mv(75_000), Some(2750));
    assert!(roma().valore(INIZIO).is_err());
}

#[test]
fn il_valore_coincide_con_la_curva_a_30_e_10_secondi() {
    let c = aperta("cons_valore_curva", &con_strette());
    for larga in [30_000, 10_000] {
        let g = c.grafico(Some((INIZIO, INIZIO + larga)), 100).unwrap();
        for p in punti(&g) {
            let valore = c.valore(p[0] as i64).unwrap().unwrap();
            assert_eq!(f64::from(valore.mv), p[1]);
        }
        for p in g.normalizzato.tratti.concat() {
            let valore = c.valore(p[0] as i64).unwrap().unwrap();
            assert_eq!(valore.normalizzato, Some(p[1]));
        }
    }
}

/// 90 s a 1380 mV, con 100 mV in più nei tratti dati (in campioni). L'unità è il minimo di
/// 3 mV: lì il segnale vale 33,3 volte il riposo.
fn con_attivi(attivi: &[std::ops::Range<i32>]) -> Vec<Gruppo> {
    let testo = valori((0..9000).map(|i| {
        if attivi.iter().any(|a| a.contains(&i)) {
            1480
        } else {
            1380
        }
    }));
    vec![un_file("EMG000.CSV", testo, INIZIO)]
}

/// Una serie di scatti da 10 s, una stretta da 30 s e una mista da 50 s.
const ATTIVI: [std::ops::Range<i32>; 6] = [
    1000..1050,
    1100..1150,
    1200..1250,
    3000..3400,
    5000..5050,
    5100..5500,
];

fn intervallo(da_s: i64, a_ms: i64) -> (i64, i64) {
    (INIZIO + da_s * 1000, INIZIO + a_ms)
}

fn serie() -> (i64, i64) {
    intervallo(10, 12_500)
}

fn stretta() -> (i64, i64) {
    intervallo(30, 34_000)
}

fn mista() -> (i64, i64) {
    intervallo(50, 55_000)
}

/// La sessione con le tre contrazioni aperta, con la sua cartella.
fn contratta(nome: &str) -> (Consultazione, PathBuf) {
    let prova = cartella_di_prova(nome);
    let sessioni = prova.join("sessioni");
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &con_attivi(&ATTIVI));
    let mut c = roma();
    c.apri(&sessioni, &nome).unwrap();
    (c, sessioni.join(nome))
}

/// Numero, stato e intervallo delle righe delle contrazioni.
fn contrazioni(c: &Consultazione) -> Vec<(String, &'static str, (i64, i64))> {
    let voci = c.voci().unwrap().voci.into_iter();
    voci.filter(|v| v.genere == Genere::Contrazione)
        .map(|v| (v.n, v.stato, v.contrazione.unwrap()))
        .collect()
}

fn scritto(dir: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(dir.join("decisioni.json")).unwrap()).unwrap()
}

fn decisa(n: &str, stato: &'static str, t: (i64, i64)) -> (String, &'static str, (i64, i64)) {
    (n.into(), stato, t)
}

#[test]
fn le_proposte_stanno_in_tabella_e_sui_grafici() {
    let prova = cartella_di_prova("contr_proposte");
    let sessioni = prova.join("sessioni");
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &con_attivi(&ATTIVI));
    let dir = sessioni.join(&nome);
    let altri = || {
        ["sessione.json", "annotations.csv", "originali/EMG000.CSV"]
            .map(|f| fs::read(dir.join(f)).unwrap())
    };
    let prima = altri();
    let mut c = roma();
    c.apri(&sessioni, &nome).unwrap();
    let voci = c.voci().unwrap();
    assert_eq!((voci.da_rivedere, voci.confermate), (3, 0));
    assert_eq!(voci.decisioni_guasto, None);
    let righe: Vec<_> = voci
        .voci
        .iter()
        .map(|v| {
            (
                v.n.as_str(),
                v.inizio.as_str(),
                v.durata.as_str(),
                v.dettaglio.as_str(),
                v.stato,
                v.tipo,
            )
        })
        .collect();
    assert_eq!(
        righe,
        [
            (
                "C1",
                "18:59:40",
                "2,5 s",
                "Serie di scatti, picco 33,3 volte il riposo",
                "Da rivedere",
                Some(Tipo::Scatti)
            ),
            (
                "C2",
                "19:00:00",
                "4 s",
                "Stretta prolungata, picco 33,3 volte il riposo",
                "Da rivedere",
                Some(Tipo::Stretta)
            ),
            (
                "C3",
                "19:00:20",
                "5 s",
                "Mista, picco 33,3 volte il riposo",
                "Da rivedere",
                Some(Tipo::Mista)
            ),
        ]
    );
    let segni = c.grafico(None, 1000).unwrap().contrazioni;
    let segni: Vec<_> = segni
        .iter()
        .map(|s| (s.n.as_str(), (s.da_ms, s.a_ms), s.confermata))
        .collect();
    assert_eq!(
        segni,
        [
            ("C1", serie(), false),
            ("C2", stretta(), false),
            ("C3", mista(), false)
        ]
    );
    // Aprendo si ricorda quante ce ne sono da rivedere, e non si tocca altro.
    assert_eq!(altri(), prima);
    assert_eq!(
        scritto(&dir),
        serde_json::json!({"versione": 1, "decisioni": [], "da_rivedere": 3})
    );
}

#[test]
fn nessuna_proposta_nei_difetti_ne_a_cavallo_di_un_buco() {
    // Ogni stretta di 3 s è spezzata a metà da un difetto, da un buco o è tutta staccata.
    let testo = intestazione(0, 1)
        + &(0..9000)
            // Un secondo perso da 20 a 21 s.
            .filter(|i| !(2000..2100).contains(i))
            .map(|i| {
                let mv = match i {
                    1150 => 1900,
                    4000..4300 => 2750,
                    1000..1300 | 1850..2250 => 1480,
                    _ => 1380,
                };
                sintetico::riga(i as u32, mv)
            })
            .collect::<String>();
    let c = aperta("contr_difetti", &[un_file("EMG000.CSV", testo, INIZIO)]);
    assert_eq!(difetti(&c).len(), 3);
    assert_eq!(contrazioni(&c), []);
}

#[test]
fn si_conferma_e_si_scarta_una_o_piu_e_si_annulla() {
    let (mut c, dir) = contratta("contr_decisioni");
    let voci = c.decidi(&[serie()], Some(Parere::Confermata)).unwrap();
    assert_eq!((voci.da_rivedere, voci.confermate), (2, 1));
    c.decidi(&[stretta(), mista()], Some(Parere::Scartata))
        .unwrap();
    let decise = [
        decisa("C1", "Confermata", serie()),
        decisa("C2", "Scartata", stretta()),
        decisa("C3", "Scartata", mista()),
    ];
    assert_eq!(contrazioni(&c), decise);
    // Sui grafici restano le non scartate.
    let segni = c.grafico(None, 1000).unwrap().contrazioni;
    assert_eq!(segni.len(), 1);
    assert!(segni[0].confermata);
    let ns = |ms: i64| (ms * 1_000_000).to_string();
    let voce = |t: (i64, i64), tipo: &str, esito: &str| {
        serde_json::json!({"inizio_unix_ns": ns(t.0), "fine_unix_ns": ns(t.1),
            "tipo": tipo, "esito": esito, "regola": 1})
    };
    assert_eq!(
        scritto(&dir),
        serde_json::json!({"versione": 1, "da_rivedere": 0, "decisioni": [
            voce(serie(), "scatti", "confermata"),
            voce(stretta(), "stretta", "scartata"),
            voce(mista(), "mista", "scartata"),
        ]})
    );
    // Riaprendo è uguale.
    riapri(&mut c, &dir);
    assert_eq!(contrazioni(&c), decise);
    // Annulla: torna da rivedere.
    c.decidi(&[stretta()], None).unwrap();
    assert_eq!(contrazioni(&c)[1], decisa("C2", "Da rivedere", stretta()));
    assert_eq!(scritto(&dir)["decisioni"].as_array().unwrap().len(), 2);
    assert_eq!(scritto(&dir)["da_rivedere"], 1);
    // Ciò che non c'è non si decide, e un gruppo vale tutto o niente.
    let prima = fs::read(dir.join("decisioni.json")).unwrap();
    assert!(c
        .decidi(&[stretta(), serie()], Some(Parere::Scartata))
        .is_err());
    assert!(c.decidi(&[(INIZIO, INIZIO + 1000)], None).is_err());
    assert_eq!(fs::read(dir.join("decisioni.json")).unwrap(), prima);
}

#[test]
fn una_decisione_che_non_si_scrive_non_cambia_nulla() {
    let (mut c, dir) = contratta("contr_scrittura");
    let file = dir.join("decisioni.json");
    let prima = fs::read(&file).unwrap();
    let originale = fs::read(dir.join("originali/EMG000.CSV")).unwrap();
    // Il temporaneo non si può creare: c'è una cartella con il suo nome.
    fs::create_dir(dir.join(".decisioni.json.tmp")).unwrap();
    let errore = c.decidi(&[serie()], Some(Parere::Confermata)).unwrap_err();
    assert!(errore.contains("Non riesco a scrivere"), "{errore}");
    assert_eq!(fs::read(&file).unwrap(), prima);
    assert_eq!(c.voci().unwrap().confermate, 0);
    fs::remove_dir(dir.join(".decisioni.json.tmp")).unwrap();
    // Cambiato da fuori: non si sovrascrive.
    let fuori = "{\"versione\":1,\"decisioni\":[]}";
    fs::write(&file, fuori).unwrap();
    let errore = c.decidi(&[serie()], Some(Parere::Confermata)).unwrap_err();
    assert!(errore.contains("cambiato sul disco"), "{errore}");
    assert_eq!(fs::read_to_string(&file).unwrap(), fuori);
    assert_eq!(
        fs::read(dir.join("originali/EMG000.CSV")).unwrap(),
        originale
    );
}

#[test]
fn con_le_decisioni_rovinate_la_notte_si_apre_e_il_file_resta() {
    let (mut c, dir) = contratta("contr_rovinato");
    let file = dir.join("decisioni.json");
    // La fine uguale all'inizio o prima.
    let storta = |fine: u64| {
        format!(
            "{{\"versione\":1,\"decisioni\":[{{\"inizio_unix_ns\":\"2000000000\",\"fine_unix_ns\":\"{fine}\",\"tipo\":\"stretta\",\"esito\":\"scartata\",\"regola\":1}}]}}"
        )
    };
    let (uguale, prima) = (storta(2_000_000_000), storta(1_000_000_000));
    for rovinato in [
        uguale.as_str(),
        prima.as_str(),
        "{",
        "{\"versione\":2,\"decisioni\":[]}",
        "{\"versione\":1,\"decisioni\":[{\"esito\":\"boh\"}]}",
    ] {
        fs::write(&file, rovinato).unwrap();
        riapri(&mut c, &dir);
        let voci = c.voci().unwrap();
        assert!(voci.decisioni_guasto.unwrap().contains("decisioni.json"));
        assert_eq!(contrazioni(&c).len(), 3);
        assert!(c.decidi(&[serie()], Some(Parere::Confermata)).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), rovinato);
    }
}

fn regola(c: &Consultazione) -> Regola {
    c.regola().unwrap().regola
}

fn in_elenco(c: &Consultazione, dir: &Path) -> String {
    c.elenco(dir.parent()).sessioni[0].contrazioni.clone()
}

#[test]
fn la_regola_cambiata_vale_per_la_notte_e_le_scartate_non_tornano() {
    let (mut c, dir) = contratta("contr_regola");
    assert_eq!(regola(&c), Regola::default());
    c.decidi(&[stretta()], Some(Parere::Scartata)).unwrap();
    c.decidi(&[mista()], Some(Parere::Confermata)).unwrap();
    // Con almeno 4 scatti la serie di 3 non è più una proposta.
    let quattro = Regola {
        scatti_minimi: 4,
        ..Regola::default()
    };
    let voci = c.salva_regola(quattro).unwrap();
    assert_eq!((voci.da_rivedere, voci.confermate), (0, 1));
    assert_eq!(scritto(&dir)["da_rivedere"], 0);
    riapri(&mut c, &dir);
    assert_eq!(regola(&c), quattro);
    // Con la soglia oltre il segnale non si propone nulla, ma le decise restano.
    let alta = Regola {
        soglia_riposo: 40.0,
        ..Regola::default()
    };
    c.salva_regola(alta).unwrap();
    assert_eq!(contrazioni(&c).len(), 2);
    // Ai valori di prima la scartata non ricompare come proposta.
    c.salva_regola(Regola::default()).unwrap();
    assert_eq!(
        contrazioni(&c),
        [
            decisa("C1", "Da rivedere", serie()),
            decisa("C2", "Scartata", stretta()),
            decisa("C3", "Confermata", mista()),
        ]
    );
    // I valori della tabella non si scrivono.
    let json = fs::read_to_string(dir.join("sessione.json")).unwrap();
    assert!(!json.contains("regola_contrazioni"), "{json}");
}

#[test]
fn con_la_prova_vale_la_soglia_in_percentuale_e_le_scartate_non_tornano() {
    let (mut c, _) = contratta("contr_prova");
    c.decidi(&[stretta()], Some(Parere::Scartata)).unwrap();
    let alta = Regola {
        soglia_riposo: 40.0,
        ..Regola::default()
    };
    assert_eq!(c.salva_regola(alta).unwrap().da_rivedere, 0);
    assert!(!c.regola().unwrap().massimo);
    // 100 mV sopra il riposo sono il 100 % del massimo: oltre il 10 %.
    c.salva_prova(&[stretta()]).unwrap();
    assert!(c.regola().unwrap().massimo);
    let voci = c.voci().unwrap();
    assert_eq!(voci.da_rivedere, 2);
    assert_eq!(
        voci.voci[0].dettaglio,
        "Serie di scatti, picco 100 % del massimo"
    );
    assert_eq!(contrazioni(&c)[1], decisa("C2", "Scartata", stretta()));
}

#[test]
fn una_regola_che_non_vale_o_non_si_scrive_non_cambia_nulla() {
    let (mut c, dir) = contratta("contr_regola_no");
    let file = dir.join("sessione.json");
    let prima = fs::read_to_string(&file).unwrap();
    for storta in [
        Regola {
            scatto_minimo_s: 0.0,
            ..Regola::default()
        },
        Regola {
            scatto_massimo_s: 0.1,
            ..Regola::default()
        },
        Regola {
            scatti_minimi: 0,
            ..Regola::default()
        },
        Regola {
            pausa_massima_s: f64::NAN,
            ..Regola::default()
        },
        Regola {
            soglia_massimo: -1.0,
            ..Regola::default()
        },
    ] {
        assert!(c.salva_regola(storta).is_err(), "{storta:?}");
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), prima);
    let quattro = Regola {
        scatti_minimi: 4,
        ..Regola::default()
    };
    fs::write(&file, format!("{prima} ")).unwrap();
    let errore = c.salva_regola(quattro).unwrap_err();
    assert!(errore.contains("cambiato sul disco"), "{errore}");
    assert_eq!((regola(&c), contrazioni(&c).len()), (Regola::default(), 3));

    // Un campo illeggibile: si apre con i valori della tabella, lo si dice e resta.
    let mut json: serde_json::Value = serde_json::from_str(&prima).unwrap();
    json["regola_contrazioni"] = serde_json::json!({"scatti_minimi": "tanti"});
    fs::write(&file, json.to_string()).unwrap();
    riapri(&mut c, &dir);
    let salvata = c.regola().unwrap();
    assert!(salvata.guasto.unwrap().contains("regola_contrazioni"));
    assert_eq!(
        (salvata.regola, contrazioni(&c).len()),
        (Regola::default(), 3)
    );
    assert!(c.salva_regola(quattro).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), json.to_string());
    // La prova si salva lo stesso e il campo resta.
    c.salva_prova(&[stretta()]).unwrap();
    let dopo = fs::read_to_string(&file).unwrap();
    assert!(dopo.contains("\"tanti\""), "{dopo}");
}

#[test]
fn l_elenco_dice_le_contrazioni_senza_analizzare_le_notti() {
    let prova = cartella_di_prova("contr_elenco");
    let sessioni = prova.join("sessioni");
    let nome = salva(&prova, "Europe/Rome", Origine::Mac, &con_attivi(&ATTIVI));
    let dir = sessioni.join(&nome);
    let mut c = roma();
    assert_eq!(in_elenco(&c, &dir), "Da aprire");
    c.apri(&sessioni, &nome).unwrap();
    assert_eq!(in_elenco(&c, &dir), "3 da rivedere");
    c.decidi(&[serie()], Some(Parere::Confermata)).unwrap();
    c.decidi(&[stretta(), mista()], Some(Parere::Scartata))
        .unwrap();
    assert_eq!(in_elenco(&c, &dir), "1 confermata");
    c.decidi(&[serie()], None).unwrap();
    c.decidi(&[serie()], Some(Parere::Scartata)).unwrap();
    assert_eq!(in_elenco(&c, &dir), "0 confermate");
    fs::write(dir.join("decisioni.json"), "{").unwrap();
    assert_eq!(in_elenco(&c, &dir), "-");
}

#[test]
fn si_avvisa_delle_proposte_nascoste_che_vanno_oltre_il_deciso() {
    let (mut c, dir) = contratta("contr_nascoste");
    assert_eq!(c.voci().unwrap().nascoste, None);
    // Il caso normale: la proposta coincide con ciò che si è deciso.
    let voci = c.decidi(&[stretta()], Some(Parere::Scartata)).unwrap();
    assert_eq!(voci.nascoste, None);
    // Con una pausa lunga i tre episodi diventano uno, che tocca la scartata e va oltre.
    let lunga = Regola {
        pausa_massima_s: 20.0,
        ..Regola::default()
    };
    let una = "1 proposta non si vede perché tocca una contrazione già decisa, \
               ma comprende anche segnale che non hai deciso. Per vederla annulla quella decisione.";
    assert_eq!(
        c.salva_regola(lunga).unwrap().nascoste.as_deref(),
        Some(una)
    );
    riapri(&mut c, &dir);
    assert_eq!(c.voci().unwrap().nascoste.as_deref(), Some(una));
    // Annullata la decisione, la proposta si vede.
    let voci = c.decidi(&[stretta()], None).unwrap();
    assert_eq!((voci.nascoste, voci.da_rivedere), (None, 1));
}

#[test]
fn una_sporgenza_piu_corta_di_uno_scatto_non_si_avvisa() {
    let (mut c, dir) = contratta("contr_sporgenza");
    let mut avviso = |da_ms: i64| {
        let ns = |ms: i64| (ms * 1_000_000).to_string();
        let voce = |t: (i64, i64)| {
            serde_json::json!({"inizio_unix_ns": ns(t.0), "fine_unix_ns": ns(t.1),
                "tipo": "stretta", "esito": "confermata", "regola": 1})
        };
        // La stretta proposta è [30 s, 34 s): la decisione comincia `da_ms` dopo.
        let decisa = voce((stretta().0 + da_ms, stretta().1));
        let json = serde_json::json!({"versione": 1, "decisioni": [decisa]});
        fs::write(dir.join("decisioni.json"), json.to_string()).unwrap();
        riapri(&mut c, &dir);
        c.voci().unwrap().nascoste.is_some()
    };
    assert!(!avviso(240));
    assert!(avviso(250));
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
