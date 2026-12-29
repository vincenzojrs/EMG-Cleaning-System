// Creazione della cartella di sessione, su cartelle temporanee e dati sintetici.
mod sintetico;

use emgpap::sessione::{
    apri, crea, elenco, fine_ms, impronta, scrivi_attivita, scrivi_prova, Accensione, Esito,
    Originale, Origine, Regolazione, Salvata, Sessione,
};
use sintetico::{cartella_di_prova, file, guasto};
use std::fs;
use std::path::Path;

// Impronte di "abc" e "hello" calcolate fuori dal programma.
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const HELLO: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
const NOME: &str = "EMGPAP-2026-01-15T21-15-00.000Z-SUFFISSO";

fn sessione(sorgenti: &Path) -> Sessione {
    let originali = [("EMG012.CSV", "abc", ABC), ("EMG013.CSV", "hello", HELLO)].map(
        |(nome, testo, sha256)| {
            let percorso = sorgenti.join(nome);
            fs::write(&percorso, testo).unwrap();
            Originale {
                percorso,
                nome: nome.into(),
                byte: testo.len() as u64,
                sha256: sha256.into(),
            }
        },
    );
    Sessione {
        app: "0.1.0".into(),
        fuso: "Europe/Rome".into(),
        originali: originali.into(),
        accensioni: vec![Accensione {
            file: vec!["EMG012.CSV".into(), "EMG013.CSV".into()],
            causa: Some(1),
            inizio_ms: Some(1_768_511_700_000),
            origine: Some(Origine::Mac),
        }],
    }
}

fn voci(cartella: &Path) -> Vec<String> {
    let mut voci: Vec<String> = fs::read_dir(cartella)
        .unwrap()
        .map(|v| v.unwrap().file_name().into_string().unwrap())
        .collect();
    voci.sort();
    voci
}

#[test]
fn contenuto_esatto_della_cartella() {
    let prova = cartella_di_prova("contenuto");
    let (sorgenti, destinazione) = (prova.join("sd"), prova.join("sessioni"));
    fs::create_dir_all(&sorgenti).unwrap();
    fs::create_dir_all(&destinazione).unwrap();
    let s = sessione(&sorgenti);
    // SHA-256, calcolato fuori dal programma, delle impronte in ordine alfabetico seguite da
    // una riga "ns,origine" per accensione.
    let nome = NOME.replace("SUFFISSO", "48c045");
    assert_eq!(s.nome().unwrap(), nome);
    assert_eq!(crea(&destinazione, &s), Ok(Esito::Creata));
    assert_eq!(voci(&destinazione), std::slice::from_ref(&nome));
    let dir = destinazione.join(&nome);
    assert_eq!(
        voci(&dir),
        [
            "annotations.csv",
            "decisioni.json",
            "originali",
            "sessione.json"
        ]
    );
    assert_eq!(voci(&dir.join("originali")), ["EMG012.CSV", "EMG013.CSV"]);
    for (nome, testo) in [("EMG012.CSV", "abc"), ("EMG013.CSV", "hello")] {
        assert_eq!(
            fs::read_to_string(dir.join("originali").join(nome)).unwrap(),
            testo
        );
        assert_eq!(fs::read_to_string(sorgenti.join(nome)).unwrap(), testo);
    }
    let letto = |n: &str| fs::read_to_string(dir.join(n)).unwrap();
    assert_eq!(
        letto("annotations.csv"),
        "start_unix_ns,type,end_unix_ns,value,quality,segment\n"
    );
    assert_eq!(
        letto("decisioni.json"),
        "{\"versione\":1,\"decisioni\":[]}\n"
    );
    let atteso = format!(
        r#"{{
  "versione": 1,
  "app": "0.1.0",
  "fuso": "Europe/Rome",
  "inizio_unix_ns": "1768511700000000000",
  "originali": [
    {{
      "nome": "EMG012.CSV",
      "byte": 3,
      "sha256": "{ABC}"
    }},
    {{
      "nome": "EMG013.CSV",
      "byte": 5,
      "sha256": "{HELLO}"
    }}
  ],
  "accensioni": [
    {{
      "file": [
        "EMG012.CSV",
        "EMG013.CSV"
      ],
      "causa": 1,
      "inizio_unix_ns": "1768511700000000000",
      "origine_ora": "mac"
    }}
  ]
}}
"#
    );
    assert_eq!(letto("sessione.json"), atteso);
}

/// Cartella di prova con sorgenti e destinazione.
fn pronta(nome: &str) -> (std::path::PathBuf, std::path::PathBuf, Sessione) {
    let prova = cartella_di_prova(nome);
    let (sorgenti, destinazione) = (prova.join("sd"), prova.join("sessioni"));
    fs::create_dir_all(&sorgenti).unwrap();
    fs::create_dir_all(&destinazione).unwrap();
    let s = sessione(&sorgenti);
    (sorgenti, destinazione, s)
}

#[test]
fn file_cambiato_dopo_la_scelta_nessuna_cartella() {
    let (sorgenti, destinazione, s) = pronta("cambiato");
    fs::write(sorgenti.join("EMG013.CSV"), "hellO").unwrap();
    let errore = crea(&destinazione, &s).unwrap_err();
    assert_eq!(
        errore,
        "EMG013.CSV è cambiato dopo la scelta: scegli di nuovo i file."
    );
    assert_eq!(voci(&destinazione), [] as [&str; 0]);
}

#[test]
fn errore_a_meta_non_lascia_cartelle() {
    let (sorgenti, destinazione, s) = pronta("sparito");
    fs::remove_file(sorgenti.join("EMG013.CSV")).unwrap();
    let errore = crea(&destinazione, &s).unwrap_err();
    assert!(
        errore.starts_with("EMG013.CSV: copia non riuscita"),
        "{errore}"
    );
    assert_eq!(voci(&destinazione), [] as [&str; 0]);
}

#[test]
fn sessione_gia_presente_resta_intatta() {
    let (_, destinazione, mut s) = pronta("presente");
    assert_eq!(crea(&destinazione, &s), Ok(Esito::Creata));
    let dir = destinazione.join(s.nome().unwrap());
    fs::write(dir.join("decisioni.json"), "mie").unwrap();
    // Un'altra versione dell'app non la rende diversa.
    s.app = "9.9.9".into();
    assert_eq!(crea(&destinazione, &s), Ok(Esito::GiaPresente));
    assert_eq!(
        fs::read_to_string(dir.join("decisioni.json")).unwrap(),
        "mie"
    );
    assert_eq!(voci(&destinazione).len(), 1);
}

#[test]
fn stesso_nome_con_dati_diversi_si_dice_e_non_si_sovrascrive() {
    let (_, destinazione, mut s) = pronta("diversa");
    assert_eq!(crea(&destinazione, &s), Ok(Esito::Creata));
    let dir = destinazione.join(s.nome().unwrap());
    let prima = fs::read_to_string(dir.join("sessione.json")).unwrap();
    s.accensioni[0].causa = Some(5);
    assert_eq!(crea(&destinazione, &s), Ok(Esito::GiaPresenteDiversa));
    assert_eq!(
        fs::read_to_string(dir.join("sessione.json")).unwrap(),
        prima
    );
    assert_eq!(voci(&destinazione).len(), 1);
}

#[test]
fn con_un_ora_diversa_nasce_una_cartella_nuova() {
    let (_, destinazione, mut s) = pronta("ora");
    assert_eq!(crea(&destinazione, &s), Ok(Esito::Creata));
    s.accensioni[0].inizio_ms = Some(1_768_511_700_001);
    assert_eq!(crea(&destinazione, &s), Ok(Esito::Creata));
    assert_eq!(voci(&destinazione).len(), 2);
}

#[test]
fn una_temporanea_rimasta_non_si_tocca() {
    let (_, destinazione, s) = pronta("temporanea");
    let vecchia = destinazione.join(format!(".{}.tmp", s.nome().unwrap()));
    fs::create_dir(&vecchia).unwrap();
    fs::write(vecchia.join("resto"), "x").unwrap();
    assert_eq!(crea(&destinazione, &s), Ok(Esito::Creata));
    assert_eq!(fs::read_to_string(vecchia.join("resto")).unwrap(), "x");
}

#[test]
fn una_copia_mancante_o_alterata_non_vale_come_gia_presente() {
    for (nome, guasta) in [("alterata", true), ("mancante", false)] {
        let (_, destinazione, s) = pronta(nome);
        assert_eq!(crea(&destinazione, &s), Ok(Esito::Creata));
        let dir = destinazione.join(s.nome().unwrap());
        let copia = dir.join("originali").join("EMG013.CSV");
        if guasta {
            fs::write(&copia, "hellO").unwrap();
        } else {
            fs::remove_file(&copia).unwrap();
        }
        assert_eq!(
            crea(&destinazione, &s),
            Ok(Esito::GiaPresenteAlterata("EMG013.CSV".into()))
        );
        assert_eq!(
            fs::read_to_string(&copia).ok(),
            guasta.then(|| "hellO".into())
        );
        assert_eq!(voci(&destinazione).len(), 1);
    }
}

#[test]
fn fuso_e_campi_sconosciuti_non_sono_dati_diversi() {
    let (_, destinazione, mut s) = pronta("sconosciuti");
    assert_eq!(crea(&destinazione, &s), Ok(Esito::Creata));
    let file = destinazione.join(s.nome().unwrap()).join("sessione.json");
    let scritto = fs::read_to_string(&file)
        .unwrap()
        .replace("\"versione\": 1,", "\"versione\": 1, \"parametri\": {},")
        .replace("\"byte\": 3,", "\"byte\": 3, \"nota\": \"x\",")
        .replace("\"causa\": 1,", "\"causa\": 1, \"nota\": \"x\",");
    fs::write(&file, &scritto).unwrap();
    s.fuso = "Europe/London".into();
    assert_eq!(crea(&destinazione, &s), Ok(Esito::GiaPresente));
    assert_eq!(fs::read_to_string(&file).unwrap(), scritto);
}

#[test]
fn il_nome_cambia_con_le_ore_di_tutte_le_accensioni() {
    let (_, _, mut s) = pronta("nome");
    let mut seconda = s.accensioni[0].clone();
    s.accensioni[0].file = vec!["EMG012.CSV".into()];
    seconda.file = vec!["EMG013.CSV".into()];
    seconda.inizio_ms = Some(1_768_520_000_000);
    s.accensioni.push(seconda);
    let nome = s.nome().unwrap();
    // L'ordine in cui sono elencate non conta.
    s.accensioni.reverse();
    assert_eq!(s.nome().unwrap(), nome);
    for (inizio, origine) in [
        (Some(1_768_520_000_001), Some(Origine::Mac)),
        (Some(1_768_520_000_000), Some(Origine::Mano)),
        (Some(1_768_520_000_000), Some(Origine::Ntp)),
        (None, None),
    ] {
        let mut altra = s.clone();
        altra.accensioni[0].inizio_ms = inizio;
        altra.accensioni[0].origine = origine;
        let diverso = altra.nome().unwrap();
        assert_ne!(diverso, nome, "{inizio:?} {origine:?}");
        // Il prefisso con l'inizio della sessione resta.
        assert_eq!(diverso[..diverso.len() - 6], nome[..nome.len() - 6]);
    }
}

/// Una sessione creata da file sintetici: un'accensione per gruppo, con la sua ora.
fn su_disco(prova: &Path, gruppi: &[(&[(&str, String)], i64)]) -> (std::path::PathBuf, String) {
    let (sorgenti, sessioni) = (prova.join("sd"), prova.join("sessioni"));
    fs::create_dir_all(&sorgenti).unwrap();
    fs::create_dir_all(&sessioni).unwrap();
    let mut s = Sessione {
        app: "0.1.0".into(),
        fuso: "Europe/Rome".into(),
        originali: Vec::new(),
        accensioni: Vec::new(),
    };
    for (files, inizio) in gruppi {
        for (nome, testo) in *files {
            let percorso = sorgenti.join(nome);
            fs::write(&percorso, testo).unwrap();
            s.originali.push(Originale {
                percorso,
                nome: (*nome).into(),
                byte: testo.len() as u64,
                sha256: impronta(testo.as_bytes()),
            });
        }
        s.accensioni.push(Accensione {
            file: files.iter().map(|f| f.0.into()).collect(),
            causa: Some(1),
            inizio_ms: Some(*inizio),
            origine: Some(Origine::Mano),
        });
    }
    assert_eq!(crea(&sessioni, &s), Ok(Esito::Creata));
    let nome = s.nome().unwrap();
    (sessioni, nome)
}

fn breve(prova: &Path) -> (std::path::PathBuf, String) {
    su_disco(
        prova,
        &[(&[("EMG000.CSV", file(1, 1, 0..100))], 1_768_511_700_000)],
    )
}

#[test]
fn riaprendo_l_unione_e_quella_scritta() {
    // Due file che il lettore unirebbe, scritti come due accensioni: l'unione non si ricalcola.
    let (primo, secondo) = guasto(1, 1, 0..3000, 1500);
    let (sessioni, nome) = su_disco(
        &cartella_di_prova("riapre"),
        &[
            (&[("EMG000.CSV", primo)], 1_768_511_700_000),
            (&[("EMG001.CSV", secondo)], 1_768_511_800_000),
        ],
    );
    let letta = apri(&sessioni, &nome).unwrap();
    let file: Vec<_> = letta.unite.iter().map(|a| a.file.clone()).collect();
    assert_eq!(file, [["EMG000.CSV"], ["EMG001.CSV"]]);
    assert_eq!(letta.sessione.fuso, "Europe/Rome");
    assert_eq!(letta.sessione.nome().unwrap(), nome);
}

#[test]
fn la_durata_dell_elenco_e_quella_dopo_l_apertura() {
    // File lunghi: l'elenco ne legge solo gli estremi.
    let (primo, secondo) = guasto(1, 1, 0..180_000, 90_000);
    let (sessioni, nome) = su_disco(
        &cartella_di_prova("durata"),
        &[
            (
                &[("EMG000.CSV", primo), ("EMG001.CSV", secondo)],
                1_768_511_700_000,
            ),
            (&[("EMG002.CSV", file(2, 5, 0..60_000))], 1_768_520_000_000),
        ],
    );
    let voci = elenco(&sessioni).unwrap();
    let letta = apri(&sessioni, &nome).unwrap();
    // L'ultima accensione dura 600 s.
    assert_eq!(voci[0].fine_ms, Some(1_768_520_600_000));
    assert_eq!(fine_ms(&letta.sessione, &letta.unite), voci[0].fine_ms);
}

#[test]
fn l_elenco_ignora_le_cartelle_estranee_e_dice_perche_non_si_leggono() {
    let (sessioni, nome) = breve(&cartella_di_prova("elenco"));
    let json = fs::read_to_string(sessioni.join(&nome).join("sessione.json")).unwrap();
    for (cartella, testo) in [
        ("rovinata", "{".to_string()),
        ("futura", json.replace("\"versione\": 1", "\"versione\": 2")),
        ("percorso", json.replace("EMG000.CSV", "../EMG000.CSV")),
        (".EMGPAP-nascosta.tmp", json.clone()),
    ] {
        fs::create_dir(sessioni.join(cartella)).unwrap();
        fs::write(sessioni.join(cartella).join("sessione.json"), testo).unwrap();
    }
    fs::create_dir(sessioni.join("foto")).unwrap();
    fs::create_dir(sessioni.join("EMGPAP-senza-json")).unwrap();
    fs::write(sessioni.join("appunti.txt"), "x").unwrap();
    let mut viste: Vec<_> = elenco(&sessioni)
        .unwrap()
        .into_iter()
        .map(|v| (v.nome, v.sessione.err()))
        .collect();
    viste.sort();
    let rovinata = "sessione.json è rovinato o incompleto.";
    let mut attese = vec![
        (nome.clone(), None),
        ("EMGPAP-senza-json".into(), Some(rovinata.into())),
        (
            "futura".into(),
            Some("Creata da una versione più recente di EMGPAP: aggiorna l'app.".into()),
        ),
        ("percorso".into(), Some(rovinata.into())),
        ("rovinata".into(), Some(rovinata.into())),
    ];
    attese.sort();
    assert_eq!(viste, attese);
    assert!(elenco(&sessioni.join("manca")).unwrap().is_empty());
}

#[test]
fn un_originale_mancante_o_cambiato_non_si_apre() {
    let (sessioni, nome) = breve(&cartella_di_prova("riapri_cambiato"));
    let originale = sessioni.join(&nome).join("originali").join("EMG000.CSV");
    fs::write(&originale, "altro").unwrap();
    assert_eq!(
        apri(&sessioni, &nome).unwrap_err(),
        "EMG000.CSV è diverso da quello copiato quando è nata la sessione: non si apre."
    );
    assert_eq!(fs::read_to_string(&originale).unwrap(), "altro");
    fs::remove_file(&originale).unwrap();
    assert_eq!(
        apri(&sessioni, &nome).unwrap_err(),
        "EMG000.CSV manca dalla cartella della sessione: non si apre."
    );
    // La cartella resta in elenco, senza durata.
    let voci = elenco(&sessioni).unwrap();
    assert!(voci[0].sessione.is_ok());
    assert_eq!(voci[0].fine_ms, None);
}

#[test]
fn si_apre_solo_una_cartella_dell_elenco() {
    let prova = cartella_di_prova("percorsi");
    let (sessioni, nome) = breve(&prova);
    for sbagliato in [
        format!("../sessioni/{nome}"),
        sessioni.join(&nome).display().to_string(),
        ".".into(),
        String::new(),
    ] {
        assert_eq!(
            apri(&sessioni, &sbagliato).unwrap_err(),
            "Questa sessione non è nella cartella di lavoro.",
            "{sbagliato}"
        );
    }
}

/// Due tratti in ms, e come si scrivono.
const TRATTI: [(i64, i64); 2] = [
    (1_768_511_700_000, 1_768_511_704_000),
    (1_768_511_730_000, 1_768_511_734_500),
];

fn json(testo: &str) -> serde_json::Value {
    serde_json::from_str(testo).unwrap()
}

#[test]
fn la_prova_si_scrive_si_rilegge_e_si_toglie() {
    let (destinazione, nome) = breve(&cartella_di_prova("prova"));
    let file = destinazione.join(&nome).join("sessione.json");
    // Un campo di una versione futura resta.
    let mut prima = json(&fs::read_to_string(&file).unwrap());
    prima["futuro"] = serde_json::json!({"a": [1, "due"]});
    fs::write(&file, prima.to_string()).unwrap();
    let letta = apri(&destinazione, &nome).unwrap();
    assert_eq!(letta.prova, Ok(Vec::new()));

    let dir = destinazione.join(&nome);
    let scritto = scrivi_prova(&dir, &letta.testo, &TRATTI).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), scritto);
    let mut attesa = prima.clone();
    attesa["prova_massimo"] = serde_json::json!([
        {"inizio_unix_ns": "1768511700000000000", "fine_unix_ns": "1768511704000000000"},
        {"inizio_unix_ns": "1768511730000000000", "fine_unix_ns": "1768511734500000000"},
    ]);
    assert_eq!(json(&scritto), attesa);
    assert_eq!(
        apri(&destinazione, &nome).unwrap().prova,
        Ok(TRATTI.to_vec())
    );
    assert_eq!(elenco(&destinazione).unwrap()[0].prova, Ok(TRATTI.to_vec()));
    assert_eq!(voci(&dir).len(), 4, "nessun file temporaneo");

    // Senza tratti il campo si toglie.
    let tolta = scrivi_prova(&dir, &scritto, &[]).unwrap();
    assert_eq!(json(&tolta), prima);
}

#[test]
fn sessione_json_cambiato_o_non_scrivibile_resta_com_e() {
    let (sessioni, nome) = breve(&cartella_di_prova("prova_protetta"));
    let dir = sessioni.join(&nome);
    let file = dir.join("sessione.json");
    let letto = apri(&sessioni, &nome).unwrap().testo;
    fs::write(&file, format!("{letto} ")).unwrap();
    let errore = scrivi_prova(&dir, &letto, &TRATTI).unwrap_err();
    assert!(errore.contains("è cambiato sul disco"), "{errore}");
    assert_eq!(fs::read_to_string(&file).unwrap(), format!("{letto} "));
    fs::write(&file, &letto).unwrap();
    // Al posto del file temporaneo c'è una cartella: non si scrive.
    fs::create_dir(dir.join(".sessione.json.tmp")).unwrap();
    let errore = scrivi_prova(&dir, &letto, &TRATTI).unwrap_err();
    assert!(errore.starts_with("Non riesco a scrivere"), "{errore}");
    assert_eq!(fs::read_to_string(&file).unwrap(), letto);
}

#[test]
fn una_prova_illeggibile_non_ferma_l_apertura_e_non_si_sovrascrive() {
    let (sessioni, nome) = breve(&cartella_di_prova("prova_rovinata"));
    let dir = sessioni.join(&nome);
    let file = dir.join("sessione.json");
    let buono = json(&fs::read_to_string(&file).unwrap());
    for rotta in [
        serde_json::json!("x"),
        serde_json::json!(null),
        serde_json::json!([{"inizio_unix_ns": "1"}]),
        serde_json::json!([{"inizio_unix_ns": 1, "fine_unix_ns": 2}]),
        serde_json::json!([{"inizio_unix_ns": "a", "fine_unix_ns": "2"}]),
    ] {
        let mut json = buono.clone();
        json["prova_massimo"] = rotta.clone();
        fs::write(&file, json.to_string()).unwrap();
        let letta = apri(&sessioni, &nome).unwrap();
        assert!(letta.prova.is_err(), "{rotta}");
        for tratti in [&TRATTI[..], &[]] {
            let errore = scrivi_prova(&dir, &letta.testo, tratti).unwrap_err();
            assert!(errore.contains("prova_massimo"), "{errore}");
        }
        assert_eq!(fs::read_to_string(&file).unwrap(), json.to_string());
    }
}

/// Regolazione del pad e due tratti cancellati, come si salvano in una sessione.
fn salvata() -> Salvata {
    Salvata {
        regolazione: Regolazione {
            soglia_mv: 25,
            durata_ms: 500,
        },
        cancellati: TRATTI.to_vec(),
    }
}

#[test]
fn le_attivita_si_scrivono_e_si_rileggono() {
    let (destinazione, nome) = breve(&cartella_di_prova("attivita"));
    let dir = destinazione.join(&nome);
    let file = dir.join("sessione.json");
    // Un campo di una versione futura resta.
    let mut prima = json(&fs::read_to_string(&file).unwrap());
    prima["futuro"] = serde_json::json!({"a": [1, "due"]});
    fs::write(&file, prima.to_string()).unwrap();
    let letta = apri(&destinazione, &nome).unwrap();
    assert_eq!(letta.attivita, Ok(None));

    let scritto = scrivi_attivita(&dir, &letta.testo, &salvata()).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), scritto);
    let mut attesa = prima;
    attesa["attivita"] = serde_json::json!({"soglia_mv": 25, "durata_ms": 500, "cancellati": [
        {"inizio_unix_ns": "1768511700000000000", "fine_unix_ns": "1768511704000000000"},
        {"inizio_unix_ns": "1768511730000000000", "fine_unix_ns": "1768511734500000000"},
    ]});
    assert_eq!(json(&scritto), attesa);
    assert_eq!(
        apri(&destinazione, &nome).unwrap().attivita,
        Ok(Some(salvata()))
    );
}

#[test]
fn sessione_json_cambiato_o_non_scrivibile_non_prende_le_attivita() {
    let (sessioni, nome) = breve(&cartella_di_prova("attivita_protetta"));
    let dir = sessioni.join(&nome);
    let file = dir.join("sessione.json");
    let letto = apri(&sessioni, &nome).unwrap().testo;
    fs::write(&file, format!("{letto} ")).unwrap();
    let errore = scrivi_attivita(&dir, &letto, &salvata()).unwrap_err();
    assert!(errore.contains("è cambiato sul disco"), "{errore}");
    assert_eq!(fs::read_to_string(&file).unwrap(), format!("{letto} "));
    fs::write(&file, &letto).unwrap();
    // Al posto del file temporaneo c'è una cartella: non si scrive.
    fs::create_dir(dir.join(".sessione.json.tmp")).unwrap();
    let errore = scrivi_attivita(&dir, &letto, &salvata()).unwrap_err();
    assert!(errore.starts_with("Non riesco a scrivere"), "{errore}");
    assert_eq!(fs::read_to_string(&file).unwrap(), letto);
}

#[test]
fn attivita_illeggibili_non_fermano_l_apertura_e_non_si_sovrascrivono() {
    let (sessioni, nome) = breve(&cartella_di_prova("attivita_rovinate"));
    let dir = sessioni.join(&nome);
    let file = dir.join("sessione.json");
    let buono = json(&fs::read_to_string(&file).unwrap());
    let con = |soglia: i64, durata: i64, cancellati: serde_json::Value| serde_json::json!({"soglia_mv": soglia, "durata_ms": durata, "cancellati": cancellati});
    let tratto = |da: &str, a: &str| serde_json::json!([{"inizio_unix_ns": da, "fine_unix_ns": a}]);
    for rotta in [
        serde_json::json!("x"),
        serde_json::json!(null),
        serde_json::json!({"soglia_mv": 40}),
        con(4, 250, serde_json::json!([])),
        con(201, 250, serde_json::json!([])),
        con(40, 49, serde_json::json!([])),
        con(40, 5001, serde_json::json!([])),
        con(40, 250, tratto("a", "2000000")),
        con(40, 250, tratto("2000000", "2000000")),
    ] {
        let mut json = buono.clone();
        json["attivita"] = rotta.clone();
        fs::write(&file, json.to_string()).unwrap();
        let letta = apri(&sessioni, &nome).unwrap();
        assert!(letta.attivita.is_err(), "{rotta}");
        let errore = scrivi_attivita(&dir, &letta.testo, &salvata()).unwrap_err();
        assert!(errore.contains("attivita"), "{errore}");
        assert_eq!(fs::read_to_string(&file).unwrap(), json.to_string());
    }
}
