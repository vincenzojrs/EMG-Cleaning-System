# App EMGPAP

App Tauri 2 in sviluppo: per ora si apre e mostra le quattro viste disattivate.

## Compilare e provare

Servono Rust 1.97 o successivo e, per il pacchetto, `cargo install tauri-cli --version "^2"`.

Da `app/src-tauri/`:

```sh
cargo test --locked                  # test
cargo run --locked                   # apre l'app
cargo tauri build --bundles app      # crea target/release/bundle/macos/EMGPAP.app
```

## Limiti

- Nessuna funzione: non legge file e non modifica nulla.
- Windows viene solo compilato nei controlli automatici: non è stato provato.
- Il pacchetto per Mac è firmato solo in locale (ad hoc), non notarizzato. Richiede macOS 14 o successivo.
- Icona provvisoria.
- Non è per diagnosi.

## File copiati da Sleep Guardian

`ui/tokens.css`, `ui/componenti.css` e `ui/fonts/` sono copie identiche di `app/tokens.css`, `app/componenti.css` e `app/fonts/` di [vincenzojrs/SleepGuardian](https://github.com/vincenzojrs/SleepGuardian), commit `83521bd87461920cc550ae6792fc077f6e6fb0d5`. Non si modificano qui: si cambiano là e si ricopiano. Il carattere ha la sua licenza in `ui/fonts/OFL.txt`.
