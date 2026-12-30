// La cartella di lavoro ricordata.
mod sintetico;

use emgpap::cartella::{ricorda, ricordata};
use sintetico::cartella_di_prova;

#[test]
fn si_ricorda_la_cartella_finche_esiste() {
    let prova = cartella_di_prova("preferenze");
    let (config, scelta) = (prova.join("config"), prova.join("sessioni"));
    assert_eq!(ricordata(&config), None);
    std::fs::create_dir(&scelta).unwrap();
    ricorda(&config, &scelta).unwrap();
    assert_eq!(ricordata(&config), Some(scelta.clone()));
    std::fs::remove_dir(&scelta).unwrap();
    assert_eq!(ricordata(&config), None);
}

/// La regolazione del pad di EP-18 non si legge più, ma resta dov'è.
#[test]
fn le_altre_preferenze_restano() {
    let prova = cartella_di_prova("preferenze_altre");
    let (config, scelta) = (prova.join("config"), prova.join("sessioni"));
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir(&scelta).unwrap();
    let file = config.join("preferenze.json");
    std::fs::write(&file, r#"{"attivita":{"soglia_mv":25,"durata_ms":500}}"#).unwrap();
    ricorda(&config, &scelta).unwrap();
    assert_eq!(ricordata(&config), Some(scelta));
    let testo = std::fs::read_to_string(&file).unwrap();
    assert!(
        testo.contains(r#""attivita":{"durata_ms":500,"soglia_mv":25}"#),
        "{testo}"
    );
    // Un file illeggibile vale vuoto.
    std::fs::write(&file, "{").unwrap();
    assert_eq!(ricordata(&config), None);
}

#[test]
fn le_preferenze_si_sostituiscono_senza_troncarle() {
    let prova = cartella_di_prova("preferenze_atomiche");
    let (config, scelta) = (prova.join("config"), prova.join("sessioni"));
    std::fs::create_dir(&scelta).unwrap();
    ricorda(&config, &prova).unwrap();
    // Un secondo nome per il file di prima: se si riscrivesse sul posto cambierebbe anche lui.
    let (file, prima) = (config.join("preferenze.json"), prova.join("prima.json"));
    std::fs::hard_link(&file, &prima).unwrap();
    let vecchio = std::fs::read_to_string(&file).unwrap();
    ricorda(&config, &scelta).unwrap();
    assert_eq!(std::fs::read_to_string(&prima).unwrap(), vecchio);
    assert_eq!(ricordata(&config), Some(scelta));
    assert_eq!(std::fs::read_dir(&config).unwrap().count(), 1);
}
