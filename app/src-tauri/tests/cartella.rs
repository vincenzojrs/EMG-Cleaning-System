// La cartella di lavoro ricordata.
mod sintetico;

use emgpap::cartella::{regolazione, ricorda, ricorda_regolazione, ricordata};
use emgpap::sessione::Regolazione;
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

#[test]
fn l_ultima_regolazione_sta_accanto_alla_cartella() {
    let prova = cartella_di_prova("preferenze_regolazione");
    let (config, scelta) = (prova.join("config"), prova.join("sessioni"));
    std::fs::create_dir(&scelta).unwrap();
    assert_eq!(regolazione(&config), None);
    let nuova = Regolazione {
        soglia_mv: 25,
        durata_ms: 500,
    };
    ricorda_regolazione(&config, nuova).unwrap();
    assert_eq!(regolazione(&config), Some(nuova));
    // Nessuna delle due scritture perde l'altra.
    ricorda(&config, &scelta).unwrap();
    assert_eq!(regolazione(&config), Some(nuova));
    ricorda_regolazione(&config, Regolazione::default()).unwrap();
    assert_eq!(ricordata(&config), Some(scelta));
    assert_eq!(regolazione(&config), Some(Regolazione::default()));
    // Fuori dai limiti del pad, o illeggibile, vale come mai regolato.
    for rotto in [
        r#"{"attivita":{"soglia_mv":1,"durata_ms":500}}"#,
        r#"{"attivita":"x"}"#,
        "{",
    ] {
        std::fs::write(config.join("preferenze.json"), rotto).unwrap();
        assert_eq!(regolazione(&config), None, "{rotto}");
    }
}

#[test]
fn le_preferenze_si_sostituiscono_senza_troncarle() {
    let prova = cartella_di_prova("preferenze_atomiche");
    let config = prova.join("config");
    ricorda_regolazione(&config, Regolazione::default()).unwrap();
    // Un secondo nome per il file di prima: se si riscrivesse sul posto cambierebbe anche lui.
    let (file, prima) = (config.join("preferenze.json"), prova.join("prima.json"));
    std::fs::hard_link(&file, &prima).unwrap();
    let vecchio = std::fs::read_to_string(&file).unwrap();
    let nuova = Regolazione {
        soglia_mv: 25,
        durata_ms: 500,
    };
    ricorda_regolazione(&config, nuova).unwrap();
    assert_eq!(std::fs::read_to_string(&prima).unwrap(), vecchio);
    assert_eq!(regolazione(&config), Some(nuova));
    assert_eq!(std::fs::read_dir(&config).unwrap().count(), 1);
}
