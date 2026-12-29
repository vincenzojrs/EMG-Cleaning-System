// Senza console su Windows nelle build di rilascio.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let builder = tauri::Builder::default();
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
