// Importazione: file scelti, spostamenti, ore e creazione, solo su dati sintetici.
mod sintetico;

use emgpap::consultazione::Consultazione;
use emgpap::importazione::{Destinazione, Importazione, Quale, Stato};
use emgpap::sessione::{apri, Origine};
use jiff::{tz::TimeZone, Timestamp};
use sintetico::*;
use std::fs;
use std::path::{Path, PathBuf};

const NOTTE: [&str; 3] = ["EMG000.CSV", "EMG001.CSV", "EMG002.CSV"];

/// 20 gennaio 2027: dopo ogni ora usata nei test.
fn adesso() -> Timestamp {
    "2027-01-20T12:00:00Z".parse().unwrap()
}

/// La consultazione dopo "Crea sessioni", come la apre l'app.
fn aperta(dir: &Path, s: &Stato) -> Consultazione {
    let mut c = Consultazione::new(TimeZone::get("Europe/Rome").unwrap());
    let nome = s.da_aprire.as_deref().expect("nessuna sessione da aprire");
    c.apri(&dir.join("sessioni"), nome).unwrap();
    c
}

fn nuova() -> Importazione {
    Importazione::new(TimeZone::get("Europe/Rome").unwrap(), adesso)
}

fn scrivi(dir: &Path, file: &[(&str, String)]) -> Vec<PathBuf> {
    file.iter()
        .map(|(nome, testo)| {
            let percorso = dir.join(nome);
            fs::create_dir_all(percorso.parent().unwrap()).unwrap();
            fs::write(&percorso, testo).unwrap();
            percorso
        })
        .collect()
}

/// La notte sintetica: due file uniti più un riavvio senza ora.
fn notte_su_disco(dir: &Path) -> Vec<PathBuf> {
    let file = notte(1);
    let file: Vec<_> = file.iter().map(|(n, t)| (n.as_str(), t.clone())).collect();
    scrivi(dir, &file)
}

/// Per ogni registrazione, i file di ogni accensione.
fn gruppi(s: &Stato) -> Vec<Vec<Vec<&str>>> {
    s.registrazioni
        .iter()
        .map(|r| {
            r.accensioni
                .iter()
                .map(|a| a.file.iter().map(|f| f.nome.as_str()).collect())
                .collect()
        })
        .collect()
}

#[test]
fn all_inizio_non_c_e_nulla() {
    let s = nuova().stato();
    assert_eq!(s.fase, "vuoto");
    assert!(s.registrazioni.is_empty() && s.da_aprire.is_none() && s.errore.is_none());
}

#[test]
fn propone_la_notte_in_due_file_con_il_riavvio() {
    let dir = cartella_di_prova("proposta");
    let s = nuova().scegli(&notte_su_disco(&dir));
    assert_eq!(s.fase, "proposta");
    assert_eq!(gruppi(&s), [vec![vec![NOTTE[0], NOTTE[1]], vec![NOTTE[2]]]]);
    assert_eq!(
        s.riassunto,
        "Abbiamo riunito i 3 file scelti in 1 registrazione. È una proposta: decidi tu. \
         Puoi spostare solo file interi."
    );
    let r = &s.registrazioni[0];
    assert_eq!(
        r.titolo,
        "Registrazione 1 - notte tra il 15 e il 16 gennaio 2026"
    );
    let prima = &r.accensioni[0];
    assert_eq!(prima.id, NOTTE[0]);
    assert_eq!(
        prima.inizio,
        "Inizio: 15/01/2026 18:59:30 - ora presa dall'ora del Mac."
    );
    let riga = &prima.file[0];
    assert_eq!(
        (
            riga.durata.as_str(),
            riga.inizio.as_str(),
            riga.fine.as_str(),
            riga.campioni.as_str(),
            riga.marcatori
        ),
        ("15 min", "18:59:30", "19:14:30", "90.000", 1)
    );
    assert!(
        prima.note.iter().any(|n| n.contains("doppi e identici")),
        "{:?}",
        prima.note
    );
    let seconda = &r.accensioni[1];
    assert_eq!(seconda.inizio, "Inizio: ora sconosciuta.");
    assert_eq!(seconda.file[0].inizio, "-");
    assert_eq!(
        s.blocco.as_deref(),
        Some("Scrivi l'ora di inizio di EMG002.CSV.")
    );
}

#[test]
fn un_file_si_sposta_in_una_nuova_registrazione_si_scarta_e_torna() {
    let dir = cartella_di_prova("sposta");
    let mut i = nuova();
    i.scegli(&notte_su_disco(&dir));
    let s = i.sposta(NOTTE[2], Destinazione::Nuova);
    assert_eq!(
        gruppi(&s),
        [vec![vec![NOTTE[0], NOTTE[1]]], vec![vec![NOTTE[2]]]]
    );
    // Spostare un file di un'accensione la divide.
    let s = i.sposta(NOTTE[1], Destinazione::In(1));
    assert_eq!(
        gruppi(&s),
        [vec![vec![NOTTE[0]]], vec![vec![NOTTE[1]], vec![NOTTE[2]]]]
    );
    let s = i.sposta(NOTTE[0], Destinazione::Fuori);
    assert_eq!(gruppi(&s), [vec![vec![NOTTE[1]], vec![NOTTE[2]]]]);
    let esclusi: Vec<_> = s.esclusi.iter().map(|f| f.nome.as_str()).collect();
    assert_eq!(esclusi, [NOTTE[0]]);
    let s = i.sposta(NOTTE[0], Destinazione::In(0));
    assert_eq!(gruppi(&s), [vec![vec![NOTTE[0], NOTTE[1]], vec![NOTTE[2]]]]);
    assert!(s.esclusi.is_empty());
    let s = i.sposta(NOTTE[0], Destinazione::In(7));
    assert!(s.errore.is_some());
    assert_eq!(gruppi(&s).len(), 1);
}

#[test]
fn un_file_rifiutato_non_ferma_gli_altri() {
    let dir = cartella_di_prova("rifiutato");
    let percorsi = scrivi(
        &dir,
        &[
            ("EMG000.CSV", file(1, 1, 0..100)),
            ("note.txt", "ciao\n".into()),
        ],
    );
    let s = nuova().scegli(&percorsi);
    assert_eq!(gruppi(&s), [vec![vec!["EMG000.CSV"]]]);
    assert_eq!(
        s.rifiutati,
        ["note.txt: manca l'intestazione campione,tempo_ms,mV."]
    );
}

#[test]
fn due_file_con_lo_stesso_nome_si_scelgono_di_nuovo() {
    let dir = cartella_di_prova("nomi");
    let mut i = nuova();
    i.scegli(&scrivi(&dir, &[("EMG009.CSV", file(1, 1, 0..100))]));
    let doppi = scrivi(
        &dir,
        &[
            ("a/EMG000.CSV", file(1, 1, 0..100)),
            ("b/emg000.csv", file(2, 1, 0..100)),
        ],
    );
    let s = i.scegli(&doppi);
    assert_eq!(
        s.errore.as_deref(),
        Some("Due file scelti si chiamano emg000.csv: scegli di nuovo i file.")
    );
    assert_eq!(gruppi(&s), [vec![vec!["EMG009.CSV"]]]);
}

#[test]
fn una_registrazione_senza_campioni_ferma_la_creazione() {
    let dir = cartella_di_prova("vuoto");
    let s = nuova().scegli(&scrivi(&dir, &[("EMG000.CSV", intestazione(0, 1))]));
    let a = &s.registrazioni[0].accensioni[0];
    assert_eq!(a.inizio, "Nessun campione: non ha un'ora.");
    assert!(!a.ora_modificabile);
    assert_eq!(
        s.blocco.as_deref(),
        Some("La registrazione 1 non ha campioni: sposta i suoi file o scegli \"Non importare\".")
    );
}

#[test]
fn la_copia_incompleta_si_segnala_anche_in_un_altra_registrazione() {
    let dir = cartella_di_prova("copia");
    let s = nuova().scegli(&scrivi(
        &dir,
        &[
            ("EMG000.CSV", file(1, 1, 0..3000)),
            ("EMG001.CSV", file(1, 1, 0..1000)),
        ],
    ));
    let avvisi: Vec<_> = s
        .registrazioni
        .iter()
        .flat_map(|r| &r.accensioni)
        .flat_map(|a| &a.avvisi)
        .collect();
    assert_eq!(s.registrazioni.len(), 2);
    assert!(
        avvisi.iter().any(|a| a.contains("copia incompleta")),
        "{avvisi:?}"
    );
}

fn scelta_la_notte(nome: &str) -> (PathBuf, Importazione) {
    let dir = cartella_di_prova(nome);
    let mut i = nuova();
    i.scegli(&notte_su_disco(&dir.join("sd")));
    fs::create_dir_all(dir.join("sessioni")).unwrap();
    (dir, i)
}

/// Un solo file senza `ora_mac`.
fn senza_ora(nome: &str) -> (PathBuf, Importazione) {
    let dir = cartella_di_prova(nome);
    let mut i = nuova();
    i.scegli(&scrivi(
        &dir.join("sd"),
        &[("EMG000.CSV", file(1, 1, 0..100))],
    ));
    fs::create_dir_all(dir.join("sessioni")).unwrap();
    (dir, i)
}

fn voci(dir: &Path) -> Vec<String> {
    let mut voci: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|v| v.unwrap().file_name().into_string().unwrap())
        .collect();
    voci.sort();
    voci
}

fn json(dir: &Path, cartella: &str) -> serde_json::Value {
    let percorso = dir.join("sessioni").join(cartella).join("sessione.json");
    serde_json::from_str(&fs::read_to_string(percorso).unwrap()).unwrap()
}

#[test]
fn l_ora_scritta_a_mano_resta_segnata() {
    let (dir, mut i) = scelta_la_notte("mano");
    let s = i.imposta_ora(NOTTE[2], "2026-01-16", "06:40", None);
    assert_eq!(s.errore, None);
    let seconda = &s.registrazioni[0].accensioni[1];
    assert_eq!(
        seconda.inizio,
        "Inizio: 16/01/2026 06:40:00 - ora inserita a mano."
    );
    assert_eq!(seconda.file[0].fine, "06:50:00");
    assert_eq!(s.blocco, None);
    let s = i.crea(&dir.join("sessioni"));
    assert_eq!((s.fase, s.errore.as_deref()), ("fatto", None));
    let j = json(&dir, &s.fatte[0].cartella);
    assert_eq!(j["fuso"], "Europe/Rome");
    assert_eq!(j["inizio_unix_ns"], "1768499970000000000");
    assert_eq!(j["accensioni"][0]["origine_ora"], "mac");
    assert_eq!(j["accensioni"][1]["origine_ora"], "mano");
    assert_eq!(j["accensioni"][1]["causa"], 5);
    assert_eq!(j["accensioni"][1]["inizio_unix_ns"], "1768542000000000000");
    assert!(s.fatte[0].ora_a_mano);
}

#[test]
fn si_corregge_anche_l_ora_del_mac_finche_i_file_sono_quelli() {
    let (_, mut i) = scelta_la_notte("correggi");
    let prima = &i.stato().registrazioni[0].accensioni[0];
    assert_eq!(
        (prima.data.as_str(), prima.ora.as_str()),
        ("2026-01-15", "18:59:30")
    );
    let s = i.imposta_ora(NOTTE[0], "2026-01-15", "22:00:00", None);
    let inizio = "Inizio: 15/01/2026 22:00:00 - ora inserita a mano.";
    assert_eq!(s.registrazioni[0].accensioni[0].inizio, inizio);
    // Spostare un altro file non la tocca.
    let s = i.sposta(NOTTE[2], Destinazione::Nuova);
    assert_eq!(s.registrazioni[0].accensioni[0].inizio, inizio);
    // Se l'accensione cambia file l'ora torna quella del Mac, anche dopo averli rimessi.
    i.sposta(NOTTE[1], Destinazione::Fuori);
    let s = i.sposta(NOTTE[1], Destinazione::In(0));
    assert_eq!(
        s.registrazioni[0].accensioni[0].inizio,
        "Inizio: 15/01/2026 18:59:30 - ora presa dall'ora del Mac."
    );
}

#[test]
fn ore_mancanti_future_e_inesistenti_si_rifiutano() {
    let (_, mut i) = senza_ora("rifiuti");
    for (data, ora, motivo) in [
        ("", "06:40", "Scrivi data e ora di inizio."),
        ("2026-01-16", "", "Scrivi data e ora di inizio."),
        (
            "2027-01-20",
            "13:00:01",
            "Quest'ora non è ancora arrivata: controlla data e ora.",
        ),
        (
            "0026-01-16",
            "06:40",
            "La data è troppo lontana nel passato: controlla l'anno.",
        ),
        (
            "2026-03-29",
            "02:30",
            "Quest'ora non esiste: quella notte l'orologio è andato avanti per l'ora legale.",
        ),
    ] {
        let s = i.imposta_ora("EMG000.CSV", data, ora, None);
        assert_eq!(s.errore.as_deref(), Some(motivo), "{data} {ora}");
        assert!(!s.registrazioni[0].accensioni[0].ha_ora);
        assert!(s.blocco.is_some());
    }
    assert!(i
        .imposta_ora("manca", "2026-01-16", "06:40", None)
        .errore
        .is_some());
}

#[test]
fn l_ora_doppia_si_sceglie() {
    for (quale, utc) in [
        (Quale::Prima, "2026-10-25T00-30-00.000Z"),
        (Quale::Seconda, "2026-10-25T01-30-00.000Z"),
    ] {
        let (dir, mut i) = senza_ora("doppia");
        let s = i.imposta_ora("EMG000.CSV", "2026-10-25", "02:30", None);
        assert!(s.chiedi_quale && s.blocco.is_some());
        assert!(s.errore.unwrap().contains("due volte"));
        let s = i.imposta_ora("EMG000.CSV", "2026-10-25", "02:30", Some(quale));
        assert!(!s.chiedi_quale && s.errore.is_none());
        let s = i.crea(&dir.join("sessioni"));
        assert!(
            s.fatte[0].cartella.starts_with(&format!("EMGPAP-{utc}-")),
            "{}",
            s.fatte[0].cartella
        );
    }
}

#[test]
fn una_notte_a_cavallo_del_cambio_d_ora() {
    let dir = cartella_di_prova("legale");
    fs::create_dir_all(dir.join("sessioni")).unwrap();
    // 02:59:30 dell'ora legale, cioè 00:59:30 UTC; un minuto dopo sono le 02:00:30 solari.
    let testo = intestazione(0, 1) + &evento("ora_mac", 0, 1_792_889_970_000) + &righe(1, 0..6000);
    let mut i = nuova();
    let s = i.scegli(&scrivi(&dir.join("sd"), &[("EMG000.CSV", testo)]));
    let riga = &s.registrazioni[0].accensioni[0].file[0];
    assert_eq!(
        (riga.inizio.as_str(), riga.fine.as_str()),
        ("02:59:30", "02:00:30")
    );
    assert_eq!(
        s.registrazioni[0].titolo,
        "Registrazione 1 - notte tra il 24 e il 25 ottobre 2026"
    );
    let s = i.crea(&dir.join("sessioni"));
    assert!(s.fatte[0]
        .cartella
        .starts_with("EMGPAP-2026-10-25T00-59-30.000Z-"));
    assert_eq!(aperta(&dir, &s).aperta().unwrap().durata, "1 min");
}

#[test]
fn due_accensioni_sovrapposte_fermano_la_creazione() {
    let (dir, mut i) = scelta_la_notte("sovrapposte");
    let s = i.imposta_ora(NOTTE[2], "2026-01-15", "19:10:00", None);
    assert_eq!(
        s.blocco.as_deref(),
        Some(
            "Nella registrazione 1 due accensioni si sovrappongono: correggi l'ora o sposta i \
             file."
        )
    );
    let s = i.crea(&dir.join("sessioni"));
    assert_eq!(s.fase, "proposta");
    assert_eq!(s.errore, s.blocco);
    assert_eq!(voci(&dir.join("sessioni")), [] as [&str; 0]);
}

#[test]
fn due_sessioni_copie_identiche_e_originali_intatti() {
    let (dir, mut i) = scelta_la_notte("create");
    let prima: Vec<_> = NOTTE
        .map(|n| fs::read(dir.join("sd").join(n)).unwrap())
        .into();
    i.sposta(NOTTE[2], Destinazione::Nuova);
    i.imposta_ora(NOTTE[2], "2026-01-16", "06:40", None);
    let s = i.crea(&dir.join("sessioni"));
    assert_eq!((s.fase, s.errore.as_deref()), ("fatto", None));
    let righe: Vec<_> = s
        .fatte
        .iter()
        .map(|f| (f.sessione.as_str(), f.file.as_str(), f.stato.as_str()))
        .collect();
    assert_eq!(
        righe,
        [
            (
                "Notte tra il 15 e il 16 gennaio 2026",
                "EMG000.CSV, EMG001.CSV",
                "Aperta"
            ),
            ("16 gennaio 2026", "EMG002.CSV", "Salvata"),
        ]
    );
    let mut consultazione = aperta(&dir, &s);
    assert_eq!(s.da_aprire.as_ref(), Some(&s.fatte[0].cartella));
    let aperta = consultazione.aperta().unwrap();
    assert_eq!(
        (
            aperta.titolo.as_str(),
            aperta.inizio.as_str(),
            aperta.durata.as_str()
        ),
        ("Notte tra il 15 e il 16 gennaio 2026", "18:59", "30 min")
    );
    let originali = |n: usize, f: &str| {
        let dir = dir.join("sessioni").join(&s.fatte[n].cartella);
        fs::read(dir.join("originali").join(f)).unwrap()
    };
    for (k, nome) in NOTTE.iter().enumerate() {
        assert_eq!(fs::read(dir.join("sd").join(nome)).unwrap(), prima[k]);
        assert_eq!(originali(k / 2, nome), prima[k]);
    }
    // "Chiudi sessione" la chiude ovunque.
    consultazione.chiudi();
    assert!(consultazione.aperta().is_none());
    assert!(i.chiudi_sessione().da_aprire.is_none());
    assert_eq!(i.stato().fase, "vuoto");
}

#[test]
fn seconda_sessione_fallita_la_prima_resta_e_riprovando_c_era_gia() {
    let (dir, mut i) = scelta_la_notte("fallita");
    i.sposta(NOTTE[2], Destinazione::Nuova);
    i.imposta_ora(NOTTE[2], "2026-01-16", "06:40", None);
    let terzo = dir.join("sd").join(NOTTE[2]);
    let buono = fs::read(&terzo).unwrap();
    fs::write(&terzo, "altro").unwrap();
    let s = i.crea(&dir.join("sessioni"));
    assert_eq!(s.fase, "proposta");
    let errore = s.errore.unwrap();
    assert!(
        errore.starts_with("EMG002.CSV è cambiato dopo la scelta"),
        "{errore}"
    );
    assert!(
        errore.ends_with("Sessioni già create: Notte tra il 15 e il 16 gennaio 2026."),
        "{errore}"
    );
    assert_eq!(voci(&dir.join("sessioni")).len(), 1);
    assert!(s.da_aprire.is_none());

    fs::write(&terzo, buono).unwrap();
    let s = i.crea(&dir.join("sessioni"));
    let stati: Vec<_> = s.fatte.iter().map(|f| f.stato.as_str()).collect();
    assert_eq!(stati, ["Aperta, c'era già", "Salvata"]);
    assert_eq!(voci(&dir.join("sessioni")).len(), 2);
}

#[test]
fn correggere_l_ora_di_un_accensione_successiva_crea_un_altra_cartella() {
    let (dir, mut i) = scelta_la_notte("ore_diverse");
    let sessioni = dir.join("sessioni");
    i.imposta_ora(NOTTE[2], "2026-01-16", "06:40", None);
    let prima = i.crea(&sessioni).fatte[0].cartella.clone();
    let scritta = fs::read_to_string(sessioni.join(&prima).join("sessione.json")).unwrap();
    let crea = |ora: &str| {
        let mut i = nuova();
        i.scegli(&NOTTE.map(|n| dir.join("sd").join(n)));
        i.imposta_ora(NOTTE[2], "2026-01-16", ora, None);
        i.crea(&sessioni)
    };
    let s = crea("06:40");
    assert_eq!(s.fatte[0].stato, "Aperta, c'era già");
    assert_eq!(s.fatte[0].cartella, prima);
    assert_eq!(s.da_aprire.as_ref(), Some(&prima));
    let s = crea("06:45");
    assert_eq!(s.fatte[0].stato, "Aperta");
    assert_ne!(s.fatte[0].cartella, prima);
    assert_eq!(voci(&sessioni).len(), 2);
    assert_eq!(
        fs::read_to_string(sessioni.join(&prima).join("sessione.json")).unwrap(),
        scritta
    );
}

#[test]
fn stessa_cartella_con_dati_diversi_si_dice_e_non_si_apre() {
    let (dir, mut i) = senza_ora("dati_diversi");
    i.imposta_ora("EMG000.CSV", "2026-01-16", "06:40", None);
    let s = i.crea(&dir.join("sessioni"));
    let file = dir
        .join("sessioni")
        .join(&s.fatte[0].cartella)
        .join("sessione.json");
    let cambiata = fs::read_to_string(&file)
        .unwrap()
        .replace("\"causa\": 1", "\"causa\": 5");
    fs::write(&file, &cambiata).unwrap();
    let mut i = nuova();
    i.scegli(&[dir.join("sd").join("EMG000.CSV")]);
    i.imposta_ora("EMG000.CSV", "2026-01-16", "06:40", None);
    let s = i.crea(&dir.join("sessioni"));
    assert_eq!(
        s.fatte[0].stato,
        "Non creata: c'è già una cartella con lo stesso nome e dati diversi, non modificata"
    );
    assert_eq!(s.fatte[0].file, "");
    assert!(s.da_aprire.is_none());
    assert_eq!(fs::read_to_string(&file).unwrap(), cambiata);
    assert_eq!(voci(&dir.join("sessioni")).len(), 1);
}

#[test]
#[ignore = "misura i tempi: cargo test --release --locked otto_ore -- --ignored --nocapture"]
fn otto_ore() {
    let dir = cartella_di_prova("otto_ore");
    fs::create_dir_all(dir.join("sessioni")).unwrap();
    let ora = evento("ora_mac", 0, 1_768_500_000_000);
    let testo = intestazione(0, 1) + &ora + &righe(1, 0..2_880_000);
    let byte = testo.len();
    let percorsi = scrivi(&dir.join("sd"), &[("EMG000.CSV", testo)]);
    let mut i = nuova();
    let inizio = std::time::Instant::now();
    let s = i.scegli(&percorsi);
    let lettura = inizio.elapsed();
    let inizio = std::time::Instant::now();
    i.stato();
    let stato = inizio.elapsed();
    let inizio = std::time::Instant::now();
    let fatto = i.crea(&dir.join("sessioni"));
    let creazione = inizio.elapsed();
    assert_eq!(
        s.registrazioni[0].accensioni[0].file[0].campioni,
        "2.880.000"
    );
    assert_eq!(fatto.fase, "fatto");
    println!("{byte} byte: scelta {lettura:?}, stato {stato:?}, creazione {creazione:?}");
    fs::remove_dir_all(dir).unwrap();
}

/// Un file di un minuto con l'ora del Mac data.
fn con_ora_del_mac(nome: &str, ms: i64) -> (PathBuf, Importazione, Stato) {
    let dir = cartella_di_prova(nome);
    let testo = intestazione(0, 1) + &evento("ora_mac", 0, ms) + &righe(1, 0..6000);
    let mut i = nuova();
    let s = i.scegli(&scrivi(&dir.join("sd"), &[("EMG000.CSV", testo)]));
    fs::create_dir_all(dir.join("sessioni")).unwrap();
    (dir, i, s)
}

#[test]
fn un_ora_del_mac_non_credibile_non_si_propone() {
    // 2027-01-20T11:59:30Z: finirebbe 30 s dopo adesso. L'altra è del 1999.
    for (ms, motivo) in [
        (1_800_446_370_000, "finirebbe nel futuro"),
        (946_000_000_000, "è precedente al 2000"),
    ] {
        let (_, _, s) = con_ora_del_mac("mac_non_credibile", ms);
        let a = &s.registrazioni[0].accensioni[0];
        assert_eq!(a.inizio, "Inizio: ora sconosciuta.", "{ms}");
        assert_eq!(
            a.avvisi,
            [format!(
                "L'ora del Mac non è credibile ({motivo}): scrivila tu."
            )]
        );
        assert_eq!(
            s.blocco.as_deref(),
            Some("Scrivi l'ora di inizio di EMG000.CSV.")
        );
    }
}

#[test]
fn un_ora_a_mano_che_finirebbe_dopo_adesso_si_rifiuta() {
    let (_, mut i) = senza_ora("finisce_dopo");
    // Adesso sono le 13:00:00 a Roma e il file dura un secondo.
    let s = i.imposta_ora("EMG000.CSV", "2027-01-20", "13:00:00", None);
    assert_eq!(
        s.errore.as_deref(),
        Some("Con quest'ora la registrazione finirebbe dopo adesso: controlla data e ora.")
    );
    assert!(!s.registrazioni[0].accensioni[0].ha_ora);
    let s = i.imposta_ora("EMG000.CSV", "2027-01-20", "12:59:59", None);
    assert_eq!(s.errore, None);
}

#[test]
fn confermare_l_ora_senza_cambiarla_non_cambia_nulla() {
    let (dir, mut i, _) = con_ora_del_mac("conferma", 1_768_500_000_123);
    let s = i.imposta_ora("EMG000.CSV", "2026-01-15", "19:00:00", None);
    assert_eq!(s.errore, None);
    assert_eq!(
        s.registrazioni[0].accensioni[0].inizio,
        "Inizio: 15/01/2026 19:00:00 - ora presa dall'ora del Mac."
    );
    // Il campo del browser toglie i secondi quando sono zero.
    i.imposta_ora("EMG000.CSV", "2026-01-15", "19:00", None);
    let s = i.crea(&dir.join("sessioni"));
    let j = json(&dir, &s.fatte[0].cartella);
    assert_eq!(j["accensioni"][0]["origine_ora"], "mac");
    assert_eq!(j["inizio_unix_ns"], "1768500000123000000");
}

#[test]
fn l_ora_da_internet_si_dice_si_salva_e_si_rilegge() {
    let dir = cartella_di_prova("ntp");
    let testo = intestazione(0, 1)
        + &evento("ora_mac", 0, 1_768_400_000_000)
        + &evento("ora_ntp", 0, 1_768_500_000_123)
        + &evento("ora_ntp", 3000, 1_768_500_031_923)
        + &righe(1, 0..6000);
    let mut i = nuova();
    let s = i.scegli(&scrivi(&dir.join("sd"), &[("EMG000.CSV", testo)]));
    fs::create_dir_all(dir.join("sessioni")).unwrap();
    let inizio = "Inizio: 15/01/2026 19:00:00 - ora presa da internet.";
    let a = &s.registrazioni[0].accensioni[0];
    assert_eq!(a.inizio, inizio);
    assert_eq!(
        a.note,
        ["L'ora da internet è stata ricevuta più volte. Usiamo la prima; l'ultima differisce di \
          1,8 secondi."]
    );
    // Confermata senza cambiarla resta da internet.
    let s = i.imposta_ora("EMG000.CSV", "2026-01-15", "19:00:00", None);
    assert_eq!(s.errore, None);
    assert_eq!(s.registrazioni[0].accensioni[0].inizio, inizio);
    let s = i.crea(&dir.join("sessioni"));
    assert!(!s.fatte[0].ora_a_mano);
    let j = json(&dir, &s.fatte[0].cartella);
    assert_eq!(j["accensioni"][0]["origine_ora"], "ntp");
    assert_eq!(j["inizio_unix_ns"], "1768500000123000000");
    let riletta = apri(&dir.join("sessioni"), &s.fatte[0].cartella).unwrap();
    assert_eq!(riletta.sessione.accensioni[0].origine, Some(Origine::Ntp));
    assert_eq!(riletta.sessione.nome().unwrap(), s.fatte[0].cartella);
}

#[test]
fn un_ora_da_internet_non_credibile_non_si_propone() {
    let dir = cartella_di_prova("ntp_non_credibile");
    let testo = intestazione(0, 1) + &evento("ora_ntp", 0, 946_000_000_000) + &righe(1, 0..100);
    let s = nuova().scegli(&scrivi(&dir, &[("EMG000.CSV", testo)]));
    let a = &s.registrazioni[0].accensioni[0];
    assert_eq!(a.inizio, "Inizio: ora sconosciuta.");
    assert_eq!(
        a.avvisi,
        ["L'ora da internet non è credibile (è precedente al 2000): scrivila tu."]
    );
}

#[test]
fn un_ora_a_mano_persa_si_segnala_finche_non_si_controlla() {
    let (_, mut i) = scelta_la_notte("persa");
    let s = i.imposta_ora(NOTTE[0], "2026-01-15", "17:00:00", None);
    assert_eq!(s.ore_perse, None);
    assert_eq!(i.sposta(NOTTE[2], Destinazione::Nuova).ore_perse, None);
    let avviso = "L'ora scritta a mano per EMG000.CSV, EMG001.CSV non vale più, perché i file \
                  di quell'accensione sono cambiati: controlla l'ora.";
    // Un file in "Non importare" non si nomina.
    let s = i.sposta(NOTTE[1], Destinazione::Fuori);
    assert_eq!(
        s.ore_perse,
        Some(avviso.replace("EMG000.CSV, EMG001.CSV", "EMG000.CSV"))
    );
    let s = i.sposta(NOTTE[1], Destinazione::In(0));
    assert_eq!(s.ore_perse.as_deref(), Some(avviso));
    let s = i.imposta_ora(NOTTE[0], "2026-01-15", "17:00:00", None);
    assert_eq!(s.ore_perse, None);
}

#[test]
fn una_copia_alterata_si_dice_e_non_si_apre() {
    let (dir, mut i) = senza_ora("alterata");
    i.imposta_ora("EMG000.CSV", "2026-01-16", "06:40", None);
    let s = i.crea(&dir.join("sessioni"));
    let cartella = dir.join("sessioni").join(&s.fatte[0].cartella);
    fs::write(cartella.join("originali").join("EMG000.CSV"), "altro").unwrap();
    let mut i = nuova();
    i.scegli(&[dir.join("sd").join("EMG000.CSV")]);
    i.imposta_ora("EMG000.CSV", "2026-01-16", "06:40", None);
    let s = i.crea(&dir.join("sessioni"));
    assert_eq!(
        s.fatte[0].stato,
        "Non creata: c'è già una cartella con questo nome, ma EMG000.CSV al suo interno manca \
         o è diverso dall'originale. Non è stata modificata: controllala"
    );
    assert_eq!(s.fatte[0].file, "");
    assert!(s.da_aprire.is_none());
}

#[test]
fn l_ora_del_mac_doppia_si_puo_correggere() {
    // 2026-10-25T01:30:00.123Z: le 02:30 per la seconda volta.
    for (quale, origine, ns) in [
        (Quale::Prima, "mano", "1792888200000000000"),
        (Quale::Seconda, "mac", "1792891800123000000"),
    ] {
        let (dir, mut i, _) = con_ora_del_mac("mac_doppia", 1_792_891_800_123);
        let s = i.imposta_ora("EMG000.CSV", "2026-10-25", "02:30:00", None);
        assert!(s.chiedi_quale);
        let s = i.imposta_ora("EMG000.CSV", "2026-10-25", "02:30:00", Some(quale));
        assert_eq!(s.errore, None);
        let s = i.crea(&dir.join("sessioni"));
        let j = json(&dir, &s.fatte[0].cartella);
        assert_eq!(j["accensioni"][0]["origine_ora"], origine);
        assert_eq!(j["inizio_unix_ns"], ns);
    }
}
