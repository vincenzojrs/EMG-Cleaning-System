// Senza console su Windows nelle build di rilascio.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use emgpap::cartella;
use emgpap::importazione::{Destinazione, Importazione, Quale, Stato};
use jiff::{tz::TimeZone, Timestamp};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

type Scelta<'a> = State<'a, Mutex<Importazione>>;

fn lavoro<'a>(scelta: &'a Scelta) -> MutexGuard<'a, Importazione> {
    scelta.lock().unwrap_or_else(|e| e.into_inner())
}

fn ricordata(handle: &AppHandle) -> Option<PathBuf> {
    cartella::ricordata(&handle.path().app_config_dir().ok()?)
}

/// Aggiunge allo stato la cartella di lavoro.
fn completo(handle: &AppHandle, mut stato: Stato) -> Stato {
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
    completo(&handle, lavoro(&scelta).chiudi_sessione())
}

fn main() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(Importazione::new(
            TimeZone::system(),
            Timestamp::now,
        )))
        .invoke_handler(tauri::generate_handler![
            stato,
            scegli,
            sposta,
            imposta_ora,
            crea,
            cambia_cartella,
            chiudi_sessione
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
