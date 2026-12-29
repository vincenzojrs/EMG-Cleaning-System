// Creazione della cartella di sessione, su cartelle temporanee e dati sintetici.
mod sintetico;

use emgpap::sessione::{crea, Accensione, Esito, Originale, Origine, Sessione};
use sintetico::cartella_di_prova;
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
