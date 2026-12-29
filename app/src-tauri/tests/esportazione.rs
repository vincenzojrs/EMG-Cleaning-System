// L'esportazione per Sleep Guardian (ADR 0004), su sessioni create come quelle vere e dati
// sintetici.
mod sintetico;

use emgpap::consultazione::Consultazione;
use emgpap::esportazione::Scelte;
use emgpap::sessione::{crea, impronta, Accensione, Esito, Originale, Origine, Sessione};
use jiff::tz::TimeZone;
use serde_json::Value;
use sintetico::*;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// 15 gennaio 2026 alle 18:59:30 a Roma.
const INIZIO: i64 = 1_768_499_970_000;

const TUTTO: Scelte = Scelte {
    normalizzato: true,
    eventi: true,
};
const SOLO: Scelte = Scelte {
    normalizzato: false,
    eventi: false,
};

/// Crea la sessione (un'accensione per file) e la apre.
fn aperta(nome: &str, fuso: &str, gruppi: &[(String, i64)]) -> (Consultazione, PathBuf) {
    let prova = cartella_di_prova(nome);
    let (sorgenti, sessioni) = (prova.join("sd"), prova.join("sessioni"));
    fs::create_dir_all(&sorgenti).unwrap();
    fs::create_dir_all(&sessioni).unwrap();
    let mut s = Sessione {
        app: "0.1.0".into(),
        fuso: fuso.into(),
        originali: Vec::new(),
        accensioni: Vec::new(),
    };
    for (n, (testo, inizio)) in gruppi.iter().enumerate() {
        let file = format!("EMG{n:03}.CSV");
        let percorso = sorgenti.join(&file);
        fs::write(&percorso, testo).unwrap();
        s.originali.push(Originale {
            percorso,
            nome: file.clone(),
            byte: testo.len() as u64,
            sha256: impronta(testo.as_bytes()),
        });
        s.accensioni.push(Accensione {
            file: vec![file],
            causa: Some(1),
            inizio_ms: Some(*inizio),
            origine: Some(Origine::Mac),
        });
    }
    assert_eq!(crea(&sessioni, &s), Ok(Esito::Creata));
    let mut c = Consultazione::new(TimeZone::get("Europe/Rome").unwrap());
    let dir = sessioni.join(s.nome().unwrap());
    c.apri(&sessioni, &s.nome().unwrap()).unwrap();
    (c, dir)
}

/// Un file con i campioni dati: `(indice, tempo_ms, mV)`.
fn campioni(righe: impl IntoIterator<Item = (u32, u32, i16)>) -> String {
    let righe: String = righe
        .into_iter()
        .map(|(i, t, mv)| format!("{i},{t},{mv}\n"))
        .collect();
    intestazione(0, 1) + &righe
}

/// Uno ogni 10 ms.
fn valori(mv: impl IntoIterator<Item = i16>) -> String {
    campioni((0..).zip(mv).map(|(i, mv)| (i, tempo(i), mv)))
}

type Zip = BTreeMap<String, Vec<u8>>;

fn leggi_zip(percorso: &Path) -> Zip {
    let mut zip = zip::ZipArchive::new(fs::File::open(percorso).unwrap()).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut file = zip.by_index(i).unwrap();
            let mut byte = Vec::new();
            file.read_to_end(&mut byte).unwrap();
            (file.name().unwrap().to_string(), byte)
        })
        .collect()
}

fn esporta(c: &Consultazione, dir: &Path, scelte: Scelte) -> (PathBuf, Zip) {
    let dove = dir.parent().unwrap().parent().unwrap().join("pacchetti");
    let pacchetto = c.pacchetto(scelte).unwrap();
    let percorso = pacchetto.scrivi(&dove, &mut |_| true).unwrap().unwrap();
    let zip = leggi_zip(&percorso);
    (percorso, zip)
}

fn manifest(zip: &Zip) -> Value {
    serde_json::from_slice(&zip["manifest.json"]).unwrap()
}

/// I campioni di un tratto `int16`.
fn interi(byte: &[u8]) -> Vec<i16> {
    byte.chunks(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect()
}

#[test]
fn il_pacchetto_ha_manifest_originale_e_impronte() {
    let (c, dir) = aperta(
        "esp_base",
        "Europe/Rome",
        &[(valori([1380, 1381, 2750, 1382]), INIZIO)],
    );
    let (percorso, zip) = esporta(&c, &dir, SOLO);
    assert_eq!(
        percorso.file_name().unwrap(),
        "2026-01-15_185930_EMG_export.zip"
    );
    assert_eq!(
        zip.keys().collect::<Vec<_>>(),
        ["manifest.json", "originale_001.bin"]
    );
    // Tutti i campioni, difettosi compresi.
    assert_eq!(interi(&zip["originale_001.bin"]), [1380, 1381, 2750, 1382]);
    let m = manifest(&zip);
    assert_eq!(m["format"], "sleep-guardian-sensor");
    assert_eq!(m["version"], 1);
    assert_eq!(m["id"], dir.file_name().unwrap().to_str().unwrap());
    assert_eq!(m["source"]["name"], "EMGPAP");
    assert_eq!(m["source"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["time_zone"], "Europe/Rome");
    assert_eq!(m["applied_shift_ns"], "0");
    assert!(m.get("events").is_none());
    let canali = m["channels"].as_array().unwrap();
    assert_eq!(canali.len(), 1);
    let canale = &canali[0];
    assert_eq!(canale["kind"], "regular");
    assert_eq!(canale["dtype"], "int16");
    assert_eq!(canale["unit"], "mV");
    assert_eq!(canale["rate"], serde_json::json!({"num": 100, "den": 1}));
    assert!(canale.get("valid_range").is_none());
    assert_eq!(
        canale["files"][0],
        serde_json::json!({
            "path": "originale_001.bin",
            "sha256": impronta(&zip["originale_001.bin"]),
            "start_unix_ns": "1768499970000000000",
            "count": 4,
        })
    );
}

/// `(inizio in ns, campioni)` dei tratti di un canale.
fn tratti(m: &Value, canale: usize) -> Vec<(String, u64)> {
    m["channels"][canale]["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["start_unix_ns"].as_str().unwrap().into(),
                f["count"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn un_tratto_nuovo_a_ogni_buco_e_quando_l_ora_si_scosta() {
    // Pausa di 20 ms tra il secondo e il terzo; poi ogni campione dura 14 ms, e al quinto
    // dall'inizio del tratto l'ora reale è avanti di 16 ms rispetto a `inizio + i * 10`.
    let testo = campioni([
        (0, 6000, 1380),
        (1, 6010, 1380),
        (2, 6030, 1380),
        (3, 6044, 1380),
        (4, 6058, 1380),
        (5, 6072, 1380),
        (6, 6086, 1380),
        (7, 6100, 1380),
    ]);
    let (c, dir) = aperta("esp_tratti", "Europe/Rome", &[(testo, INIZIO)]);
    let (_, zip) = esporta(&c, &dir, SOLO);
    let ns = |ms: i64| ((INIZIO + ms) * 1_000_000).to_string();
    assert_eq!(
        tratti(&manifest(&zip), 0),
        [(ns(0), 2), (ns(30), 4), (ns(86), 2)]
    );
}
