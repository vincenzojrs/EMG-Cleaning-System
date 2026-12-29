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
