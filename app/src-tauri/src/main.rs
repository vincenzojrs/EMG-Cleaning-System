// Senza console su Windows nelle build di rilascio.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use emgpap::cartella;
use emgpap::consultazione::{
    Consultazione, Dati, Elenco, FinestraEsporta, Grafico, Rifiuto, Sensore, Shift, Valore, Voci,
};
use emgpap::esportazione::{Annullamenti, Scelte};
use emgpap::importazione::{Destinazione, Importazione, Quale, Stato};
use jiff::{tz::TimeZone, Timestamp};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

type Scelta<'a> = State<'a, Mutex<Importazione>>;

fn lavoro<'a>(scelta: &'a Scelta) -> MutexGuard<'a, Importazione> {
    scelta.lock().unwrap_or_else(|e| e.into_inner())
}

type Vista<'a> = State<'a, Mutex<Consultazione>>;

fn consultazione(handle: &AppHandle) -> MutexGuard<'_, Consultazione> {
    let stato: Vista = handle.state();
    stato.inner().lock().unwrap_or_else(|e| e.into_inner())
}

fn ricordata(handle: &AppHandle) -> Option<PathBuf> {
    cartella::ricordata(&handle.path().app_config_dir().ok()?)
}

/// Aggiunge allo stato la cartella di lavoro e la sessione aperta.
fn completo(handle: &AppHandle, mut stato: Stato) -> Stato {
    stato.aperta = consultazione(handle).aperta();
    stato.cartella = ricordata(handle).map(|p| p.display().to_string());
    stato
}

/// Chiede la cartella di lavoro e la ricorda. `None` se si annulla.
fn chiedi_cartella(handle: &AppHandle) -> Option<(PathBuf, bool)> {
    let scelta = handle
        .dialog()
        .file()
        .set_title("Scegli dove salvare le sessioni")
        .blocking_pick_folder()?
        .into_path()
        .ok()?;
    let ricordata = handle
        .path()
        .app_config_dir()
        .is_ok_and(|config| cartella::ricorda(&config, &scelta).is_ok());
    Some((scelta, ricordata))
}

const NON_RICORDATA: &str = "La cartella scelta non è stata ricordata: te la richiederò.";

// I comandi sono asincroni: letture e copie stanno fuori dal thread della finestra.
#[tauri::command(async)]
fn stato(handle: AppHandle, scelta: Scelta) -> Stato {
    completo(&handle, lavoro(&scelta).stato())
}

#[tauri::command(async)]
fn scegli(handle: AppHandle, scelta: Scelta) -> Stato {
    let percorsi: Option<Vec<PathBuf>> = handle
        .dialog()
        .file()
        .set_title("Scegli i file della notte")
        .add_filter("File del logger", &["csv", "CSV"])
        .blocking_pick_files()
        .map(|file| {
            file.into_iter()
                .filter_map(|f| f.into_path().ok())
                .collect()
        });
    let mut lavoro = lavoro(&scelta);
    let stato = match percorsi {
        Some(percorsi) => lavoro.scegli(&percorsi),
        None => lavoro.stato(),
    };
    completo(&handle, stato)
}

#[tauri::command(async)]
fn sposta(handle: AppHandle, scelta: Scelta, file: String, destinazione: Destinazione) -> Stato {
    completo(&handle, lavoro(&scelta).sposta(&file, destinazione))
}

#[tauri::command(async)]
fn imposta_ora(
    handle: AppHandle,
    scelta: Scelta,
    accensione: String,
    data: String,
    ora: String,
    quale: Option<Quale>,
) -> Stato {
    let stato = lavoro(&scelta).imposta_ora(&accensione, &data, &ora, quale);
    completo(&handle, stato)
}

#[tauri::command(async)]
fn crea(handle: AppHandle, scelta: Scelta) -> Stato {
    let (dove, ricordata) = match ricordata(&handle) {
        Some(dove) => (dove, true),
        None => match chiedi_cartella(&handle) {
            Some(scelta_ora) => scelta_ora,
            None => return completo(&handle, lavoro(&scelta).stato()),
        },
    };
    let mut stato = lavoro(&scelta).crea(&dove);
    if let Some(nome) = &stato.da_aprire {
        if let Err(errore) = consultazione(&handle).apri_creata(&dove, nome) {
            stato.errore = Some(errore);
        }
    }
    if !ricordata {
        stato.errore.get_or_insert(NON_RICORDATA.into());
    }
    completo(&handle, stato)
}

#[tauri::command(async)]
fn cambia_cartella(handle: AppHandle, scelta: Scelta) -> Stato {
    let ricordata = chiedi_cartella(&handle).is_none_or(|(_, ricordata)| ricordata);
    let mut stato = lavoro(&scelta).stato();
    if !ricordata {
        stato.errore = Some(NON_RICORDATA.into());
    }
    completo(&handle, stato)
}

#[tauri::command(async)]
fn chiudi_sessione(handle: AppHandle, scelta: Scelta) -> Stato {
    consultazione(&handle).chiudi();
    completo(&handle, lavoro(&scelta).chiudi_sessione())
}

#[tauri::command(async)]
fn elenco(handle: AppHandle) -> Elenco {
    let cartella = ricordata(&handle);
    consultazione(&handle).elenco(cartella.as_deref())
}

#[tauri::command(async)]
fn apri(handle: AppHandle, scelta: Scelta, nome: String) -> Stato {
    let esito = match ricordata(&handle) {
        Some(cartella) => consultazione(&handle).apri(&cartella, &nome),
        None => Err("La cartella di lavoro non c'è più: scegline un'altra.".into()),
    };
    let mut stato = lavoro(&scelta).stato();
    stato.errore = esito.err();
    completo(&handle, stato)
}

#[tauri::command(async)]
fn riapri_creata(handle: AppHandle, scelta: Scelta) -> Stato {
    let esito = consultazione(&handle).riapri_creata();
    let mut stato = lavoro(&scelta).stato();
    stato.errore = esito.err();
    completo(&handle, stato)
}

#[tauri::command(async)]
fn grafico(
    handle: AppHandle,
    finestra: Option<(i64, i64)>,
    colonne: usize,
    media: Option<u32>,
) -> Result<Grafico, String> {
    consultazione(&handle).grafico_con_media(finestra, colonne, media)
}

#[tauri::command(async)]
fn valore(handle: AppHandle, ms: i64) -> Result<Option<Valore>, String> {
    consultazione(&handle).valore(ms)
}

#[tauri::command(async)]
fn voci(handle: AppHandle) -> Result<Voci, String> {
    consultazione(&handle).voci()
}

#[tauri::command(async)]
fn dati(handle: AppHandle) -> Result<Dati, String> {
    consultazione(&handle).dati()
}

#[tauri::command(async)]
fn cancella(handle: AppHandle, tratto: (i64, i64)) -> Result<Voci, String> {
    consultazione(&handle).cancella(tratto)
}

#[tauri::command(async)]
fn ripristina(handle: AppHandle, tratto: (i64, i64)) -> Result<Voci, String> {
    consultazione(&handle).ripristina(tratto)
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)] // i campi del modulo, uno per uno
fn salva_nota(
    handle: AppHandle,
    id: Option<u64>,
    inizio: String,
    fine: String,
    testo: String,
    quale_inizio: Option<Quale>,
    quale_fine: Option<Quale>,
) -> Result<Voci, Rifiuto> {
    consultazione(&handle).salva_nota(id, &inizio, &fine, &testo, quale_inizio, quale_fine)
}

#[tauri::command(async)]
fn rimuovi_nota(handle: AppHandle, id: u64) -> Result<Voci, String> {
    consultazione(&handle).rimuovi_nota(id)
}

/// Valgono finché l'app è aperta: la cartella scelta con "Cambia..." e l'ultimo file scritto.
#[derive(Default)]
struct Esportazioni {
    cartella: Option<PathBuf>,
    ultimo: Option<PathBuf>,
}

fn esportazioni(handle: &AppHandle) -> MutexGuard<'_, Esportazioni> {
    let stato: State<Mutex<Esportazioni>> = handle.state();
    stato.inner().lock().unwrap_or_else(|e| e.into_inner())
}

/// La cartella in cui esportare e come si scrive a video.
fn destinazione(handle: &AppHandle) -> Result<(PathBuf, String), String> {
    if let Some(scelta) = esportazioni(handle).cartella.clone() {
        let testo = scelta.display().to_string();
        return Ok((scelta, testo));
    }
    let documenti = handle
        .path()
        .document_dir()
        .map_err(|_| "Non trovo la cartella Documenti.")?;
    Ok((
        documenti.join("SleepGuardian"),
        "Documenti/SleepGuardian".into(),
    ))
}

#[derive(Serialize)]
struct Finestra {
    #[serde(flatten)]
    dati: FinestraEsporta,
    cartella: String,
}

#[tauri::command(async)]
fn finestra_esporta(handle: AppHandle) -> Result<Finestra, String> {
    let (cartella, testo) = destinazione(&handle)?;
    let dati = consultazione(&handle).finestra_esporta(&cartella)?;
    Ok(Finestra {
        dati,
        cartella: testo,
    })
}

#[tauri::command(async)]
fn scegli_cartella_esportazione(handle: AppHandle) -> Result<Finestra, String> {
    let scelta = handle
        .dialog()
        .file()
        .set_title("Scegli dove salvare il pacchetto")
        .blocking_pick_folder()
        .and_then(|cartella| cartella.into_path().ok());
    if let Some(scelta) = scelta {
        esportazioni(&handle).cartella = Some(scelta);
    }
    finestra_esporta(handle)
}

/// Il nome del file scritto; `None` se annullata. `numero` distingue questa esportazione.
#[tauri::command(async)]
fn esporta(
    handle: AppHandle,
    eventi: bool,
    media: Option<u32>,
    numero: u64,
    avanzamento: Channel<u8>,
) -> Result<Option<String>, String> {
    let (cartella, _) = destinazione(&handle)?;
    let scelte = Scelte { eventi, media };
    // La notte si libera subito: scrivendo non si tiene ferma.
    let pacchetto = consultazione(&handle).pacchetto(scelte)?;
    let mut mostrato = None;
    let scritto = pacchetto.scrivi(&cartella, &mut |percento| {
        if mostrato != Some(percento) {
            mostrato = Some(percento);
            let _ = avanzamento.send(percento);
        }
        !handle.state::<Annullamenti>().annullata(numero)
    })?;
    let nome = scritto
        .as_ref()
        .and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned()));
    if scritto.is_some() {
        esportazioni(&handle).ultimo = scritto;
    }
    Ok(nome)
}

#[tauri::command(async)]
fn annulla_esportazione(handle: AppHandle, numero: u64) {
    handle.state::<Annullamenti>().annulla(numero);
}

/// Apre la cartella con l'ultimo pacchetto scritto, selezionato dove il sistema lo permette.
#[tauri::command(async)]
fn mostra_esportato(handle: AppHandle) -> Result<(), String> {
    let file = esportazioni(&handle).ultimo.clone();
    let file = file
        .filter(|f| f.exists())
        .ok_or("Il file non c'è più nella cartella.")?;
    mostra(&file)
}

/// Apre la cartella della sessione aperta: quale sia lo decide Rust.
#[tauri::command(async)]
fn mostra_sessione(handle: AppHandle) -> Result<(), String> {
    let cartella = consultazione(&handle).cartella_sessione()?;
    mostra(&cartella)
}

/// Nel gestore dei file, selezionato dove il sistema lo permette.
fn mostra(percorso: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let esito = Command::new("open").arg("-R").arg(percorso).status();
    #[cfg(windows)]
    let esito = {
        let mut scelto = std::ffi::OsString::from("/select,");
        scelto.push(percorso);
        Command::new("explorer").arg(scelto).status()
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let esito = Command::new("xdg-open")
        .arg(percorso.parent().unwrap_or(percorso))
        .status();
    esito
        .map(drop)
        .map_err(|_| "Non riesco ad aprire la cartella.".into())
}

#[tauri::command(async)]
fn shift(handle: AppHandle) -> Result<Shift, String> {
    consultazione(&handle).scarto()
}

#[tauri::command(async)]
fn salva_scarto(handle: AppHandle, secondi: i64) -> Result<(), String> {
    consultazione(&handle).salva_scarto(secondi)
}

#[tauri::command(async)]
fn sensore(handle: AppHandle) -> Result<Sensore, String> {
    consultazione(&handle).sensore()
}

#[tauri::command(async)]
fn salva_sensore(handle: AppHandle, nome: String) -> Result<(), String> {
    consultazione(&handle).salva_sensore(&nome)
}

fn main() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(Importazione::new(
            TimeZone::system(),
            Timestamp::now,
        )))
        .manage(Mutex::new(Consultazione::new(TimeZone::system())))
        .manage(Mutex::new(Esportazioni::default()))
        .manage(Annullamenti::default())
        .invoke_handler(tauri::generate_handler![
            stato,
            scegli,
            sposta,
            imposta_ora,
            crea,
            cambia_cartella,
            chiudi_sessione,
            elenco,
            apri,
            riapri_creata,
            grafico,
            valore,
            voci,
            dati,
            salva_nota,
            rimuovi_nota,
            shift,
            salva_scarto,
            sensore,
            salva_sensore,
            finestra_esporta,
            scegli_cartella_esportazione,
            esporta,
            annulla_esportazione,
            mostra_esportato,
            mostra_sessione,
            cancella,
            ripristina
        ]);
    // Il menu predefinito di macOS è in inglese e ha voci che qui non farebbero nulla.
    #[cfg(target_os = "macos")]
    let builder = builder.menu(|handle| {
        use tauri::menu::{Menu, PredefinedMenuItem as Item, Submenu};
        let app = Submenu::with_items(
            handle,
            "EMGPAP",
            true,
            &[
                &Item::hide(handle, Some("Nascondi EMGPAP"))?,
                &Item::separator(handle)?,
                &Item::quit(handle, Some("Esci da EMGPAP"))?,
            ],
        )?;
        let window = Submenu::with_items(
            handle,
            "Finestra",
            true,
            &[
                &Item::minimize(handle, Some("Riduci a icona"))?,
                &Item::close_window(handle, Some("Chiudi finestra"))?,
            ],
        )?;
        Menu::with_items(handle, &[&app, &window])
    });
    builder
        .run(tauri::generate_context!())
        .expect("avvio dell'app non riuscito");
}
