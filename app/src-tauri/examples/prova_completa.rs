//! Dati sintetici per la prova in Sleep Guardian (tools/prova_sleep_guardian.js): importa una
//! notte come fa l'app e scrive i pacchetti e ciò che là ci si aspetta di trovare.
//! Uso: cargo run --example prova_completa -- <cartella vuota>

#[path = "../tests/sintetico/mod.rs"]
mod sintetico;

use emgpap::consultazione::Consultazione;
use emgpap::esportazione::Scelte;
use emgpap::importazione::Importazione;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::json;
use sintetico::{evento, intestazione, riga};
use std::fs;
use std::path::PathBuf;

/// 15 gennaio 2026 alle 22:00:00 a Roma.
const INIZIO: i64 = 1_768_510_800_000;
/// Sleep Guardian mostra l'ora dell'orologio del PAP: a Roma d'inverno è un'ora avanti su UTC.
const FUSO_MS: i64 = 3_600_000;
const SCARTO_S: i64 = 120;

/// Dieci minuti: tre serie di scatti (a 1, 3 e 8 minuti), un marcatore a 2, gli elettrodi
/// staccati per 30 s a 4 e 30 s di campioni persi a 6.
fn notte() -> String {
    // `ora_mac` al campione 0: il primo campione è l'inizio.
    let mut testo = intestazione(0, 1) + &evento("ora_mac", 0, INIZIO);
    for i in 0..60_000 {
        let scatto = [6_000, 18_000, 48_000]
            .iter()
            .any(|&da| (da..da + 250).contains(&i) && (i - da) % 100 < 50);
        match i {
            12_000 => testo += &evento("marcatore", i, 0),
            36_000 => testo += &evento("persi", i, 3_000),
            _ => {}
        }
        let mv = match i {
            24_000..27_000 => 2750,
            _ if scatto => 1506,
            _ => 1380 + (i % 3) as i16 * 4,
        };
        if !(36_000..39_000).contains(&i) {
            testo += &riga(i, mv);
        }
    }
    testo
}

/// L'ora che Sleep Guardian deve mostrare `ms` dopo l'inizio.
fn alle(ms: i64) -> i64 {
    INIZIO + FUSO_MS + ms
}

fn main() {
    let Some(dove) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("Uso: cargo run --example prova_completa -- <cartella vuota>");
        std::process::exit(1);
    };
    fs::create_dir_all(&dove).expect("cartella non creata");
    assert!(
        fs::read_dir(&dove).expect("cartella").next().is_none(),
        "la cartella deve essere vuota"
    );
    let (scheda, lavoro) = (dove.join("scheda"), dove.join("sessioni"));
    fs::create_dir(&scheda).expect("scheda");
    fs::create_dir(&lavoro).expect("sessioni");
    let file = scheda.join("EMG000.CSV");
    fs::write(&file, notte()).expect("file sintetico");

    let fuso = TimeZone::get("Europe/Rome").expect("fuso");
    let mut importazione = Importazione::new(fuso.clone(), Timestamp::now);
    let stato = importazione.scegli(&[file]);
    assert_eq!((stato.errore, stato.blocco), (None, None));
    let stato = importazione.crea(&lavoro);
    assert_eq!(stato.errore, None);
    let nome = stato.da_aprire.expect("sessione non creata");

    let mut c = Consultazione::new(fuso);
    c.apri(&lavoro, &nome).expect("apertura");
    let segnaposti: Vec<(i64, i64)> = c
        .voci()
        .expect("voci")
        .voci
        .iter()
        .filter_map(|v| v.tratto)
        .collect();
    assert_eq!(segnaposti.len(), 3, "tre serie di scatti trovate");
    // Il terzo si cancella: non deve arrivare in Sleep Guardian.
    c.cancella(segnaposti[2]).expect("cancellazione");
    c.salva_nota(
        None,
        "22:05:00",
        "22:05:20",
        "Sveglio, bevo acqua",
        None,
        None,
    )
    .expect("nota");
    c.salva_nota(None, "22:07:00", "", "Mi giro sul fianco", None, None)
        .expect("nota");

    let scrivi = |c: &Consultazione, nome: &str, completo: bool| {
        let scelte = Scelte {
            eventi: completo,
            media: None,
        };
        let scritto = c
            .pacchetto(scelte)
            .expect("pacchetto")
            .scrivi(&dove, &mut |_| true)
            .expect("scrittura")
            .expect("non annullato");
        fs::rename(scritto, dove.join(nome)).expect("nome");
    };
    scrivi(&c, "senza_scarto.zip", true);
    scrivi(&c, "solo_originale.zip", false);
    c.salva_scarto(SCARTO_S).expect("scarto");
    scrivi(&c, "scarto.zip", true);

    let voce = |da: i64, a: Option<i64>, tipo: &str, testo: &str| json!({"inizio": alle(da), "fine": a.map(alle), "tipo": tipo, "testo": testo});
    // Scatti a 1506 su un riposo che è la mediana di 1380, 1384 e 1388: +122 mV, e 1,5 s
    // sopra soglia fanno 183 mV per secondi.
    let scatti = "2.5 s; +122 mV; forza 183";
    let attesi = json!({
        "notte": "2026-01-15",
        "scarto_s": SCARTO_S,
        // Primo e ultimo campione di ogni tratto senza buchi.
        "tratti": [[alle(0), alle(359_990)], [alle(390_000), alle(599_990)]],
        "eventi": [
            voce(60_000, Some(62_500), "lunga", scatti),
            voce(120_000, None, "marcatore", "Pulsante dell'apparecchio"),
            voce(180_000, Some(182_500), "lunga", scatti),
            voce(239_000, Some(271_000), "difetto", "Elettrodi staccati"),
            voce(300_000, Some(320_000), "nota", "Sveglio; bevo acqua"),
            voce(360_000, Some(390_000), "difetto", "Campioni persi"),
            voce(420_000, None, "nota", "Mi giro sul fianco"),
        ],
    });
    fs::write(dove.join("attesi.json"), format!("{attesi:#}\n")).expect("attesi");
    println!("{}", dove.display());
}
