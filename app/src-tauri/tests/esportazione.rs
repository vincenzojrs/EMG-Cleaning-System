// L'esportazione per Sleep Guardian (ADR 0004), su sessioni create come quelle vere e dati
// sintetici.
mod sintetico;

use emgpap::consultazione::{Consultazione, Genere};
use emgpap::esportazione::{Annullamenti, Scelte};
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
    eventi: true,
    media: None,
};
const SOLO: Scelte = Scelte {
    eventi: false,
    media: None,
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

/// I nomi nella cartella, compresi i nascosti.
fn elencati(dove: &Path) -> Vec<String> {
    let mut nomi: Vec<String> = fs::read_dir(dove)
        .unwrap()
        .map(|v| v.unwrap().file_name().into_string().unwrap())
        .collect();
    nomi.sort();
    nomi
}

/// Tutti i file sotto `dir` con il loro contenuto.
fn contenuto(dir: &Path) -> Zip {
    let mut file = Zip::new();
    for voce in fs::read_dir(dir).unwrap() {
        let percorso = voce.unwrap().path();
        if percorso.is_dir() {
            file.extend(contenuto(&percorso));
        } else {
            file.insert(percorso.display().to_string(), fs::read(&percorso).unwrap());
        }
    }
    file
}

#[test]
fn un_nome_gia_presente_non_si_sovrascrive_e_l_id_resta() {
    let (c, dir) = aperta("esp_nome", "Europe/Rome", &[(valori([1380; 10]), INIZIO)]);
    let dove = dir.parent().unwrap().parent().unwrap().join("pacchetti");
    fs::create_dir_all(&dove).unwrap();
    fs::write(dove.join("2026-01-15_185930_EMG_export.zip"), "di prima").unwrap();
    let prima = contenuto(&dir);
    let (secondo, a) = esporta(&c, &dir, TUTTO);
    let (terzo, b) = esporta(&c, &dir, TUTTO);
    assert_eq!(
        secondo.file_name().unwrap(),
        "2026-01-15_185930_EMG_export_2.zip"
    );
    assert_eq!(
        terzo.file_name().unwrap(),
        "2026-01-15_185930_EMG_export_3.zip"
    );
    assert_eq!(
        fs::read_to_string(dove.join("2026-01-15_185930_EMG_export.zip")).unwrap(),
        "di prima"
    );
    assert_eq!(elencati(&dove).len(), 3);
    assert_eq!(manifest(&a)["id"], manifest(&b)["id"]);
    // La sessione, originali compresi, resta com'era.
    assert_eq!(contenuto(&dir), prima);
}

#[test]
fn annullando_non_resta_nulla() {
    // Più blocchi da scrivere: si annulla a metà.
    let (c, dir) = aperta(
        "esp_annulla",
        "Europe/Rome",
        &[(valori((0..100_000).map(|_| 1380)), INIZIO)],
    );
    let dove = dir.parent().unwrap().parent().unwrap().join("pacchetti");
    let pacchetto = c.pacchetto(TUTTO).unwrap();
    let mut visti = Vec::new();
    let esito = pacchetto.scrivi(&dove, &mut |percento| {
        visti.push(percento);
        percento < 30
    });
    assert_eq!(esito, Ok(None));
    assert!(visti.iter().any(|&p| (30..100).contains(&p)), "{visti:?}");
    assert_eq!(elencati(&dove), Vec::<String>::new());
    // Anche annullando all'ultimo, prima di dare il nome.
    let esito = pacchetto.scrivi(&dove, &mut |percento| percento < 99);
    assert_eq!(esito, Ok(None));
    assert_eq!(elencati(&dove), Vec::<String>::new());
    visti.clear();
    let scritto = pacchetto.scrivi(&dove, &mut |percento| {
        visti.push(percento);
        true
    });
    assert!(scritto.unwrap().is_some());
    assert_eq!(visti.last(), Some(&100));
}

#[test]
fn se_non_si_puo_scrivere_lo_dice_in_italiano_e_non_resta_nulla() {
    let (c, dir) = aperta("esp_errore", "Europe/Rome", &[(valori([1380; 10]), INIZIO)]);
    let dove = dir.parent().unwrap().parent().unwrap().join("occupata");
    fs::write(&dove, "un file al posto della cartella").unwrap();
    let errore = c
        .pacchetto(SOLO)
        .unwrap()
        .scrivi(&dove, &mut |_| true)
        .unwrap_err();
    assert_eq!(
        errore,
        "Non riesco a scrivere il pacchetto: controlla il disco e la cartella, poi riprova."
    );
    assert_eq!(
        fs::read_to_string(&dove).unwrap(),
        "un file al posto della cartella"
    );
}

#[test]
fn tratti_che_si_sovrappongono_fermano_l_esportazione() {
    // Il secondo file comincia prima dell'ultimo campione del primo.
    let (c, _) = aperta(
        "esp_sovrapposti",
        "Europe/Rome",
        &[
            (valori([1380; 100]), INIZIO),
            (valori([1380; 100]), INIZIO + 985),
        ],
    );
    let blocco = c.finestra_esporta(Path::new(".")).unwrap().blocco;
    let errore = c.pacchetto(SOLO).unwrap_err();
    assert_eq!(blocco, Some(errore.as_str()));
    assert!(
        errore.contains("controlla le ore delle accensioni"),
        "{errore}"
    );
}

#[test]
fn anche_un_solo_istante_in_comune_e_una_sovrapposizione() {
    // Il secondo file comincia all'ora dell'ultimo campione del primo.
    let (c, _) = aperta(
        "esp_un_istante",
        "Europe/Rome",
        &[
            (valori([1380; 100]), INIZIO),
            (valori([1380; 100]), INIZIO + 990),
        ],
    );
    let errore = c.pacchetto(SOLO).unwrap_err();
    assert!(
        errore.contains("controlla le ore delle accensioni"),
        "{errore}"
    );
}

/// Due serie di scatti (10 s e 40 s), un marcatore a 20 s e un distacco a 30 s.
fn notte_con_eventi() -> String {
    let testo = valori((0..6000).map(|i| match i {
        1000..1050 | 1100..1150 | 1200..1250 => 1506,
        4000..4050 | 4100..4150 | 4200..4250 => 1500,
        3000 => 2750,
        i => 1380 + (i % 3) as i16 * 4,
    }));
    testo + &evento("marcatore", 2000, 0)
}

/// La notte con due segnaposti, di cui uno cancellato, e due note.
fn con_eventi(nome: &str) -> (Consultazione, PathBuf) {
    let (mut c, dir) = aperta(nome, "Europe/Rome", &[(notte_con_eventi(), INIZIO)]);
    let voci = c.voci().unwrap().voci;
    let tratti: Vec<(i64, i64)> = voci.iter().filter_map(|v| v.tratto).collect();
    assert_eq!(tratti.len(), 2);
    c.cancella(tratti[1]).unwrap();
    let testo = "Sveglio, ho detto \"acqua\": 3,5";
    c.salva_nota(None, "18:59:45", "18:59:46", testo, None, None)
        .unwrap();
    c.salva_nota(None, "18:59:55", "", "poi", None, None)
        .unwrap();
    assert!(c
        .voci()
        .unwrap()
        .voci
        .iter()
        .any(|v| v.genere == Genere::Nota));
    (c, dir)
}

/// Il nanosecondo a `ms` dall'inizio.
fn alle(ms: i64) -> i64 {
    (INIZIO + ms) * 1_000_000
}

fn righe_eventi(zip: &Zip) -> Vec<String> {
    let testo = String::from_utf8(zip["events.csv"].clone()).unwrap();
    testo.lines().map(String::from).collect()
}

#[test]
fn gli_eventi_hanno_i_segnaposti_non_cancellati_e_nessuna_virgola_nel_valore() {
    let (c, dir) = con_eventi("esp_eventi");
    let annotazioni = fs::read(dir.join("annotations.csv")).unwrap();
    let (_, zip) = esporta(&c, &dir, TUTTO);
    assert_eq!(
        righe_eventi(&zip),
        [
            "start_unix_ns,type,end_unix_ns,value".to_string(),
            format!(
                "{},lunga,{},2.5 s; +122 mV; forza 183",
                alle(10_000),
                alle(12_500)
            ),
            format!(
                "{},nota,{},Sveglio; ho detto 'acqua': 3;5",
                alle(15_000),
                alle(16_000)
            ),
            format!("{},marcatore,,Pulsante dell'apparecchio", alle(20_000)),
            format!("{},nota,,poi", alle(25_000)),
            format!(
                "{},difetto,{},Elettrodi staccati",
                alle(29_000),
                alle(31_010)
            ),
        ]
    );
    let m = manifest(&zip);
    assert_eq!(
        m["events"],
        serde_json::json!({
            "path": "events.csv",
            "sha256": impronta(&zip["events.csv"]),
            "rows": 5,
        })
    );
    assert_eq!(fs::read(dir.join("annotations.csv")).unwrap(), annotazioni);
    // Solo il canale originale.
    let canali = m["channels"].as_array().unwrap();
    assert_eq!(canali.len(), 1);
    assert_eq!(canali[0]["id"], "originale");
    let senza = esporta(&c, &dir, SOLO).1;
    assert!(!senza.contains_key("events.csv"));
}

#[test]
fn il_tipo_del_segnaposto_sta_nella_colonna_type_e_il_wifi_acceso_e_un_difetto() {
    // Wi-Fi acceso fino a 10 s, poi tre tratti di +50 mV: 0,1 s, 1 s e 3 s.
    let testo = valori((0..12_000).map(|i| match i {
        3000..3010 | 5000..5100 | 7000..7300 => 1430,
        _ => 1380,
    })) + &evento("wifi_spento", 1000, 0);
    let (c, dir) = aperta("esp_tipi", "Europe/Rome", &[(testo, INIZIO)]);
    let (_, zip) = esporta(&c, &dir, TUTTO);
    let riga = |da, tipo, a, valore| format!("{},{tipo},{},{valore}", alle(da), alle(a));
    assert_eq!(
        righe_eventi(&zip)[1..],
        [
            riga(0, "difetto", 10_000, "Wi-Fi acceso"),
            riga(30_000, "punta", 30_100, "0.1 s; +50 mV; forza 5"),
            riga(50_000, "breve", 51_000, "1 s; +50 mV; forza 50"),
            riga(70_000, "lunga", 73_000, "3 s; +50 mV; forza 150"),
        ]
    );
}

#[test]
fn il_carattere_di_sostituzione_diventa_un_punto_di_domanda() {
    let (mut c, dir) = aperta("esp_fffd", "Europe/Rome", &[(valori([1380; 200]), INIZIO)]);
    c.salva_nota(None, "18:59:31", "", "caff\u{fffd}", None, None)
        .unwrap();
    let (_, zip) = esporta(&c, &dir, TUTTO);
    assert!(righe_eventi(&zip)[1].ends_with(",nota,,caff?"));
}

#[test]
fn note_o_attivita_illeggibili_bloccano_solo_gli_eventi() {
    for (file, parola) in [
        ("annotations.csv", "annotations.csv"),
        ("sessione.json", "avvenimenti eliminati"),
    ] {
        let (mut c, dir) = aperta(
            &format!("esp_guasto_{file}"),
            "Europe/Rome",
            &[(valori([1380; 10]), INIZIO)],
        );
        rovina(&dir, file);
        let nome = dir.file_name().unwrap().to_str().unwrap();
        c.apri(dir.parent().unwrap(), nome).unwrap();
        let errore = c.pacchetto(TUTTO).unwrap_err();
        assert!(errore.contains(parola), "{errore}");
        assert!(c.pacchetto(SOLO).is_ok());
    }
}

/// Le note illeggibili, oppure il solo campo `attivita`.
fn rovina(dir: &Path, file: &str) {
    let percorso = dir.join(file);
    let testo = match file {
        "sessione.json" => {
            let testo = fs::read_to_string(&percorso).unwrap();
            let mut json: Value = serde_json::from_str(&testo).unwrap();
            json["attivita"] = "rovinato".into();
            json.to_string()
        }
        _ => "rovinato".into(),
    };
    fs::write(percorso, testo).unwrap();
}

fn sessione_json(dir: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(dir.join("sessione.json")).unwrap()).unwrap()
}

fn riapri(c: &mut Consultazione, dir: &Path) {
    let nome = dir.file_name().unwrap().to_str().unwrap();
    c.apri(dir.parent().unwrap(), nome).unwrap();
}

#[test]
fn lo_scarto_sposta_in_avanti_e_indietro_canali_eventi_e_nome() {
    let (mut c, dir) = con_eventi("esp_scarto");
    let base = esporta(&c, &dir, TUTTO).1;
    for (secondi, nome, testo) in [
        (150, "2026-01-15_190200_EMG_export.zip", "+2 min 30 s"),
        (-3601, "2026-01-15_175929_EMG_export.zip", "-1 h 1 s"),
    ] {
        c.salva_scarto(secondi).unwrap();
        // Ricordato nella sessione, in nanosecondi scritti come testo.
        let ns = secondi * 1_000_000_000;
        assert_eq!(sessione_json(&dir)["scarto_pap_ns"], ns.to_string());
        riapri(&mut c, &dir);
        let scarto = c.scarto().unwrap();
        assert_eq!((scarto.secondi, scarto.testo.as_str()), (secondi, testo));
        let (percorso, zip) = esporta(&c, &dir, TUTTO);
        assert_eq!(percorso.file_name().unwrap(), nome);
        let m = manifest(&zip);
        assert_eq!(m["applied_shift_ns"], ns.to_string());
        assert_eq!(tratti(&m, 0)[0].0, (alle(0) + ns).to_string());
        let spostate: Vec<(i64, Option<i64>)> = righe_eventi(&base)[1..]
            .iter()
            .map(|riga| {
                let campi: Vec<&str> = riga.split(',').collect();
                let t = |i: usize| campi[i].parse::<i64>().ok().map(|t| t + ns);
                (t(0).unwrap(), t(2))
            })
            .collect();
        let lette: Vec<(i64, Option<i64>)> = righe_eventi(&zip)[1..]
            .iter()
            .map(|riga| {
                let campi: Vec<&str> = riga.split(',').collect();
                (campi[0].parse().unwrap(), campi[2].parse().ok())
            })
            .collect();
        assert_eq!(lette, spostate);
    }
    c.salva_scarto(0).unwrap();
    assert!(sessione_json(&dir).get("scarto_pap_ns").is_none());
}

#[test]
fn lo_scarto_dice_il_nuovo_inizio_e_la_nuova_fine() {
    let (mut c, _) = aperta(
        "esp_estremi",
        "Europe/Rome",
        &[(valori([1380; 6000]), INIZIO)],
    );
    let scarto = c.scarto().unwrap();
    assert_eq!(
        (
            scarto.testo.as_str(),
            scarto.inizio.as_str(),
            scarto.fine.as_str()
        ),
        ("Nessuno", "18:59:30", "19:00:30")
    );
    c.salva_scarto(150).unwrap();
    // Con lo scarto si vedono anche gli orari originali, che non cambiano.
    let spostato = c.scarto().unwrap();
    assert_eq!(
        (
            spostato.inizio_originale.as_str(),
            spostato.fine_originale.as_str()
        ),
        ("18:59:30", "19:00:30")
    );
    let scarto = c.scarto().unwrap();
    assert_eq!(
        (scarto.inizio.as_str(), scarto.fine.as_str()),
        ("19:02:00", "19:03:00")
    );
    assert_eq!(
        c.salva_scarto(86_401).unwrap_err(),
        "Lo shift temporale è al massimo di 24 ore."
    );
    assert_eq!(
        c.salva_scarto(-86_401).unwrap_err(),
        "Lo shift temporale è al massimo di 24 ore."
    );
    c.salva_scarto(-86_400).unwrap();
}

#[test]
fn uno_scarto_illeggibile_non_si_sovrascrive_e_blocca_l_esportazione() {
    for valore in ["12", "\"domani\"", "\"999999999999999\"", "\"1500000000\""] {
        let (mut c, dir) = aperta(
            "esp_illeggibile",
            "Europe/Rome",
            &[(valori([1380; 10]), INIZIO)],
        );
        let testo = fs::read_to_string(dir.join("sessione.json")).unwrap();
        let rotto = testo.replacen('{', &format!("{{\"scarto_pap_ns\": {valore},"), 1);
        fs::write(dir.join("sessione.json"), &rotto).unwrap();
        riapri(&mut c, &dir);
        let guasto = c.scarto().unwrap().guasto.unwrap();
        assert_eq!(
            guasto,
            "Lo Shift temporale salvato in sessione.json non si legge: non lo sovrascrivo e non posso esportare."
        );
        assert_eq!(c.salva_scarto(60).unwrap_err(), guasto);
        assert_eq!(c.pacchetto(SOLO).unwrap_err(), guasto);
        assert_eq!(
            fs::read_to_string(dir.join("sessione.json")).unwrap(),
            rotto
        );
    }
}

#[test]
fn sessione_json_cambiato_da_fuori_non_si_sovrascrive() {
    let (mut c, dir) = aperta(
        "esp_cambiato",
        "Europe/Rome",
        &[(valori([1380; 10]), INIZIO)],
    );
    let testo = fs::read_to_string(dir.join("sessione.json")).unwrap() + " ";
    fs::write(dir.join("sessione.json"), &testo).unwrap();
    assert!(c.salva_scarto(60).unwrap_err().contains("cambiato"));
    assert_eq!(
        fs::read_to_string(dir.join("sessione.json")).unwrap(),
        testo
    );
    assert_eq!(c.scarto().unwrap().secondi, 0);
}

#[test]
fn la_finestra_ha_conteggi_nome_e_avvisi() {
    let (mut c, dir) = con_eventi("esp_finestra");
    let dove = dir.parent().unwrap().parent().unwrap().join("pacchetti");
    c.salva_scarto(150).unwrap();
    let f = c.finestra_esporta(&dove).unwrap();
    assert_eq!(f.voci, "2 note, 1 rilevato, 1 marcatore, 1 difetto.");
    assert_eq!(f.scarto, "+2 min 30 s");
    assert_eq!(f.nome, "2026-01-15_190200_EMG_export.zip");
    assert_eq!((f.fuso, f.senza_eventi, f.blocco), (None, None, None));
    // Il nome detto è quello che il file avrà.
    let (percorso, _) = esporta(&c, &dir, TUTTO);
    assert_eq!(percorso.file_name().unwrap(), f.nome.as_str());
    assert_eq!(
        c.finestra_esporta(&dove).unwrap().nome,
        "2026-01-15_190200_EMG_export_2.zip"
    );
    rovina(&dir, "sessione.json");
    riapri(&mut c, &dir);
    let f = c.finestra_esporta(&dove).unwrap();
    assert!(f.senza_eventi.unwrap().contains("avvenimenti eliminati"));
}

#[test]
fn con_un_fuso_sconosciuto_vale_quello_del_computer_e_si_dice() {
    let (c, dir) = aperta("esp_fuso", "Marte/Olimpo", &[(valori([1380; 10]), INIZIO)]);
    let (_, zip) = esporta(&c, &dir, SOLO);
    assert_eq!(manifest(&zip)["time_zone"], "Europe/Rome");
    let f = c.finestra_esporta(&dir).unwrap();
    assert_eq!(f.voci, "0 note, 0 rilevati, 0 marcatori, 0 difetti.");
    assert_eq!(
        f.fuso.as_deref(),
        Some("Il fuso orario della sessione non è riconosciuto: esporto con quello del computer, Europe/Rome.")
    );
}

/// I tratti del canale originale di una sola accensione con i tempi dati, da `INIZIO`.
fn tratti_di(nome: &str, tempi: impl IntoIterator<Item = u32>) -> Vec<(String, u64)> {
    let testo = campioni((0..).zip(tempi).map(|(i, t)| (i, 6000 + t, 1380)));
    let (c, dir) = aperta(nome, "Europe/Rome", &[(testo, INIZIO)]);
    tratti(&manifest(&esporta(&c, &dir, SOLO).1), 0)
}

fn a(ms: i64, campioni: u64) -> (String, u64) {
    (alle(ms).to_string(), campioni)
}

#[test]
fn un_ritardo_apre_un_tratto_e_il_recupero_no() {
    for ritardo in [20, 100, 500] {
        // Il decimo campione arriva tardi; i successivi a 1 ms finché non recuperano.
        let mut prima = 90;
        let tempi: Vec<u32> = (0..200)
            .map(|i| {
                let puntuale = 10 * i;
                prima = match i {
                    0..10 => puntuale,
                    10 => puntuale + ritardo,
                    _ => puntuale.max(prima + 1),
                };
                prima
            })
            .collect();
        assert_eq!(
            tratti_di("esp_ritardo", tempi),
            [a(0, 10), a(100 + i64::from(ritardo), 190)],
            "ritardo {ritardo}"
        );
    }
}

#[test]
fn un_ritardo_graduale_apre_un_tratto_ogni_oltre_15_ms() {
    assert_eq!(
        tratti_di("esp_graduale", (0..20).map(|i| 12 * i)),
        [a(0, 8), a(96, 8), a(192, 4)]
    );
}

#[test]
fn un_orologio_veloce_resta_in_un_tratto() {
    // 1 ms in meno ogni 100 campioni.
    let tempi = (0..6000).map(|i| 10 * i - i / 100);
    assert_eq!(tratti_di("esp_veloce", tempi), [a(0, 6000)]);
}

#[test]
fn un_tratto_non_comincia_prima_della_fine_nominale_del_precedente() {
    // Campioni ogni 8 ms, poi una pausa: l'ultimo è reale a 1592 ms, nominale a 1990.
    let tempi = (0..200)
        .map(|i| 8 * i)
        .chain((0..10).map(|i| 1700 + 10 * i));
    assert_eq!(tratti_di("esp_spinto", tempi), [a(0, 200), a(1990, 10)]);
}

#[test]
fn oltre_un_secondo_di_spostamento_non_si_esporta() {
    // Ogni 8 ms si guadagnano 2 ms: 500 intervalli fanno 1 s, ancora ammesso.
    let tempi = |n: u32| (0..n).map(|i| 8 * i);
    assert_eq!(tratti_di("esp_al_limite", tempi(501)), [a(0, 501)]);
    let testo = campioni((0..).zip(tempi(502)).map(|(i, t)| (i, 6000 + t, 1380)));
    let (c, _) = aperta("esp_fitti", "Europe/Rome", &[(testo, INIZIO)]);
    let errore = c.pacchetto(SOLO).unwrap_err();
    assert!(errore.contains("più fitti di 100 al secondo"), "{errore}");
    assert!(!errore.contains("accensioni"), "{errore}");
}

#[test]
fn si_annulla_solo_l_esportazione_con_quel_numero_anche_prima_che_cominci() {
    let (c, dir) = aperta("esp_numero", "Europe/Rome", &[(valori([1380; 10]), INIZIO)]);
    let dove = dir.parent().unwrap().parent().unwrap().join("pacchetti");
    let annullamenti = Annullamenti::default();
    annullamenti.annulla(7);
    let pacchetto = c.pacchetto(SOLO).unwrap();
    let scrivi = |numero| {
        pacchetto
            .scrivi(&dove, &mut |_| !annullamenti.annullata(numero))
            .unwrap()
    };
    assert_eq!(scrivi(7), None);
    assert!(scrivi(8).is_some());
    // L'annullamento di un'altra non la tocca, neppure se arriva dopo.
    annullamenti.annulla(6);
    assert!(scrivi(8).is_some());
}

#[test]
fn la_media_mobile_e_un_secondo_canale_float32() {
    // Saturo da 2 s a 2,1 s e un buco da 4 s a 4,5 s.
    let righe = (0..400).chain(450..600).map(|i| {
        let mv = if (200..210).contains(&i) { 0 } else { 1380 };
        (i, tempo(i), mv)
    });
    let (c, dir) = aperta("esp_media", "Europe/Rome", &[(campioni(righe), INIZIO)]);
    let scelte = Scelte {
        eventi: false,
        media: Some(10),
    };
    let (_, zip) = esporta(&c, &dir, scelte);
    let m = manifest(&zip);
    let canali = m["channels"].as_array().unwrap();
    assert_eq!(canali.len(), 2);
    assert_eq!(canali[1]["id"], "media");
    assert_eq!(canali[1]["name"], "EMG massetere - media 10 s");
    assert_eq!(canali[1]["unit"], "mV");
    assert_eq!(canali[1]["dtype"], "float32");
    assert_eq!(canali[1]["rate"], serde_json::json!({"num": 100, "den": 1}));
    // Niente nel difetto e nel buco; l'originale resta intero.
    let ns = |ms: i64| ((INIZIO + ms) * 1_000_000).to_string();
    assert_eq!(tratti(&m, 0), [(ns(0), 400), (ns(4500), 150)]);
    assert_eq!(
        tratti(&m, 1),
        [(ns(0), 200), (ns(2100), 190), (ns(4500), 150)]
    );
    let primo = &zip["media_001.bin"];
    assert_eq!(primo.len(), 200 * 4);
    assert!(primo.chunks(4).all(|b| b == 1380.0_f32.to_le_bytes()));
    assert_eq!(
        canali[1]["files"][0]["sha256"],
        impronta(&zip["media_001.bin"])
    );
    // Senza la scelta il canale non c'è.
    let (_, zip) = esporta(&c, &dir, SOLO);
    assert_eq!(manifest(&zip)["channels"].as_array().unwrap().len(), 1);
}

/// Il nome del sensore si salva in `sessione.json`, diventa il nome dei canali e parte del nome
/// dello ZIP; vuoto resta "EMG massetere".
#[test]
fn il_nome_del_sensore_va_nel_manifest_e_nel_nome_del_pacchetto() {
    let (mut c, dir) = aperta(
        "esp_sensore",
        "Europe/Rome",
        &[(valori([1380; 100]), INIZIO)],
    );
    let prima = c.sensore().unwrap();
    assert_eq!((prima.nome.as_str(), prima.guasto), ("", None));
    assert!(prima.usati.is_empty());
    c.salva_sensore("  Massetere destro / n. 2 ").unwrap();
    assert_eq!(sessione_json(&dir)["sensore"], "Massetere destro / n. 2");
    assert_eq!(sessione_json(&dir)["versione"], 1);
    riapri(&mut c, &dir);
    let letto = c.sensore().unwrap();
    assert_eq!(letto.nome, "Massetere destro / n. 2");
    assert_eq!(letto.usati, ["Massetere destro / n. 2"]);
    let scelte = Scelte {
        eventi: false,
        media: Some(10),
    };
    let (percorso, zip) = esporta(&c, &dir, scelte);
    assert_eq!(
        percorso.file_name().unwrap(),
        "2026-01-15_185930_EMG_Massetere-destro-n-2_export.zip"
    );
    let m = manifest(&zip);
    assert_eq!(m["channels"][0]["name"], "Massetere destro / n. 2");
    assert_eq!(
        m["channels"][1]["name"],
        "Massetere destro / n. 2 - media 10 s"
    );
    let finestra = c.finestra_esporta(dir.parent().unwrap()).unwrap();
    assert_eq!(
        finestra.nome,
        "2026-01-15_185930_EMG_Massetere-destro-n-2_export.zip"
    );

    // Vuoto: il campo sparisce e tornano il nome e il file di prima.
    c.salva_sensore("   ").unwrap();
    assert!(sessione_json(&dir).get("sensore").is_none());
    let (percorso, zip) = esporta(&c, &dir, SOLO);
    assert_eq!(
        percorso.file_name().unwrap(),
        "2026-01-15_185930_EMG_export.zip"
    );
    assert_eq!(manifest(&zip)["channels"][0]["name"], "EMG massetere");
    // Un nome su più righe o troppo lungo non si salva.
    assert!(c.salva_sensore("a\nb").is_err());
    assert!(c.salva_sensore(&"x".repeat(61)).is_err());
    assert!(sessione_json(&dir).get("sensore").is_none());
}

#[test]
fn un_sensore_illeggibile_non_si_sovrascrive_e_ferma_l_esportazione() {
    let (mut c, dir) = aperta(
        "esp_sensore_rotto",
        "Europe/Rome",
        &[(valori([1380; 100]), INIZIO)],
    );
    let file = dir.join("sessione.json");
    let mut json = sessione_json(&dir);
    json["sensore"] = 7.into();
    fs::write(&file, json.to_string()).unwrap();
    riapri(&mut c, &dir);
    assert!(c.sensore().unwrap().guasto.is_some());
    assert!(c.salva_sensore("destro").is_err());
    assert_eq!(sessione_json(&dir)["sensore"], 7);
    assert!(c.pacchetto(SOLO).is_err());
    let finestra = c.finestra_esporta(dir.parent().unwrap()).unwrap();
    assert!(finestra.blocco.is_some());
}

/// Due sensori della stessa notte, stesso orario e segnali diversi: due sessioni.
#[test]
fn due_sensori_con_lo_stesso_orario_danno_due_sessioni() {
    let cartella = |nome: &str, mv: i16| {
        let (_, dir) = aperta(nome, "Europe/Rome", &[(valori([mv; 100]), INIZIO)]);
        dir.file_name().unwrap().to_owned()
    };
    assert_ne!(cartella("esp_destro", 1380), cartella("esp_sinistro", 1381));
}

/// A parità di scelte il pacchetto è quello di prima di EP-24: le impronte sono state prese
/// allora. La versione dell'app, che cambia a ogni rilascio, non conta.
#[test]
fn a_parita_di_scelte_il_pacchetto_non_cambia() {
    let (mut c, dir) = con_eventi("esp_identico");
    c.salva_scarto(150).unwrap();
    let tutto = Scelte {
        eventi: true,
        media: Some(10),
    };
    let zip = esporta(&c, &dir, tutto).1;
    let versione = format!("\"version\": \"{}\"", env!("CARGO_PKG_VERSION"));
    let impronte: Vec<(&str, String)> = zip
        .iter()
        .map(|(nome, byte)| {
            let byte = match nome.as_str() {
                "manifest.json" => String::from_utf8_lossy(byte)
                    .replace(&versione, "\"version\": \"\"")
                    .into_bytes(),
                _ => byte.clone(),
            };
            (nome.as_str(), impronta(&byte))
        })
        .collect();
    let attese = [
        (
            "events.csv",
            "2dc67cd64c8b9c785337bfd83cc4d4a201e09560366a74ec721bc64b4c06aa4c",
        ),
        (
            "manifest.json",
            "4d7a643175ea98f49dcf2c868c4ebb0643a401b2177e673d97717e1d90df386b",
        ),
        (
            "media_001.bin",
            "b26f953300b8c36bfe453105e23413f6a7afd036a45677026d84e2698f3b347b",
        ),
        (
            "media_002.bin",
            "0ddb285efbc71133d5c0e833e8ab1529bb57f46a7362862592f2609eea85cf7c",
        ),
        (
            "originale_001.bin",
            "684b38d97a38ef9999c5fed3962d6a4743009af810d81c4c41792a4bd5ab2281",
        ),
    ];
    assert_eq!(impronte, attese.map(|(nome, i)| (nome, i.to_string())));
}
