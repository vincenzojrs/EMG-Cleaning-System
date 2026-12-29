# App EMGPAP

App Tauri 2 in sviluppo. Funziona la vista Importazione: si scelgono i file del logger e l'app crea una cartella per sessione. Consultazione, Revisione ed Esportazione sono ancora disattivate.

## Compilare e provare

Servono Rust 1.97 o successivo e, per il pacchetto, `cargo install tauri-cli --version "^2"`.

Da `app/src-tauri/`:

```sh
cargo test --locked                  # test
cargo run --locked                   # apre l'app
cargo tauri build --bundles app      # crea target/release/bundle/macos/EMGPAP.app
cargo run --example genera_notte -- <cartella>   # file sintetici per provare l'importazione
cargo test --release --locked otto_ore -- --ignored --nocapture   # tempi su 8 ore sintetiche
```

## Importazione

1. "Scegli i file...": i CSV `EMGnnn.CSV` della microSD. L'app li apre in sola lettura.
2. Controlla la proposta. "Sta in" sposta un file intero in un'altra registrazione, in una nuova o in "Non importare". I file che il lettore rifiuta sono elencati con il motivo; gli altri proseguono. Due file con lo stesso nome (anche con maiuscole diverse) non si accettano.
3. L'ora vale per accensione e per il primo campione letto. "Scrivi l'ora" o "Correggi l'ora" la segnano come inserita a mano; resta finché l'accensione ha gli stessi file, e quando cade l'app avvisa di ricontrollarla. Confermare l'ora del Mac senza cambiarla la lascia com'è. L'ora è quella del fuso del computer: se quella notte è esistita due volte l'app chiede quale. Rifiuta un'ora che non è esistita, che precede il 2000 o con cui la registrazione finirebbe dopo adesso. Con gli stessi limiti l'ora del Mac non si propone: va scritta, e l'app lo dice.
4. "Crea sessioni": al primo uso si sceglie la cartella di lavoro, che viene ricordata (`preferenze.json` nella cartella di configurazione) e si cambia con "Cambia cartella". La prima sessione resta in "Sessione aperta" fino a "Chiudi sessione".

"Crea sessioni" è fermo, con il motivo scritto, se manca un'ora, se due accensioni della stessa registrazione si sovrappongono o se una registrazione non ha campioni.

## Cartella di sessione (versione 1)

```
EMGPAP-2026-01-15T21-15-00.000Z-3fa91c/
  originali/EMG012.CSV ...   copie identiche
  sessione.json
  annotations.csv            per ora solo l'intestazione: start_unix_ns,type,end_unix_ns,value,quality,segment
  decisioni.json             {"versione":1,"decisioni":[]}
```

```json
{"versione":1,"app":"0.1.0","fuso":"Europe/Rome","inizio_unix_ns":"1768511700000000000",
 "originali":[{"nome":"EMG012.CSV","byte":123,"sha256":"..."}],
 "accensioni":[{"file":["EMG012.CSV","EMG013.CSV"],"causa":1,
                "inizio_unix_ns":"1768511700000000000","origine_ora":"mac"}]}
```

- Nel nome: l'inizio in UTC e i primi 6 caratteri di uno SHA-256. Si calcola sulle impronte degli originali, in ordine alfabetico e concatenate, seguite per ogni accensione (in ordine dei nomi dei file) da un a capo e `inizio_unix_ns,origine_ora`, con `null` se mancano. Correggere l'ora di una qualsiasi accensione crea quindi una cartella nuova.
- I nanosecondi sono testo. `inizio_unix_ns` della sessione è il primo tra quelli delle accensioni, elencate in ordine di inizio con quelle senza ora in fondo.
- `origine_ora` è `mac` o `mano`. Per un'accensione senza campioni ora e origine sono `null`; `causa` è `null` se manca l'evento di avvio.
- `file` è l'unione confermata: riaprendo la sessione non si ricalcola.
- I marcatori restano negli originali, non si copiano in `annotations.csv`.
- Chi in futuro riscriverà `sessione.json` deve conservare i campi che non conosce.
- La cartella si scrive accanto a quella finale con un nome nascosto e poi si rinomina. Ogni copia si confronta con l'impronta presa alla scelta, prima e dopo la scrittura.
- Se una cartella con lo stesso nome c'è già non si tocca. L'app confronta solo `originali` e `accensioni` di `sessione.json` (fuso, versione e campi sconosciuti non contano) e, se coincidono, ricalcola le impronte dei file in `originali/`: dice "c'era già" solo se ci sono tutti e identici.
- Se con più sessioni una fallisce, quelle complete restano e l'app dice quali sono.

## Limiti

- Provata solo con dati sintetici.
- Chiudendo l'app prima di "Crea sessioni" la proposta si perde; i file sulla microSD no.
- Non si elencano né si riaprono le sessioni, e non si vedono grafici.
- La chiusura forzata durante la creazione può lasciare nella cartella di lavoro una cartella nascosta `.EMGPAP-....tmp`, che si può eliminare.
- I file scelti stanno in memoria fino alla creazione.
- Windows viene solo compilato nei controlli automatici: non è stato provato.
- Il pacchetto per Mac è firmato solo in locale (ad hoc), non notarizzato. Richiede macOS 14 o successivo.
- Icona provvisoria.
- Non è per diagnosi.

## File copiati da Sleep Guardian

`ui/tokens.css`, `ui/componenti.css` e `ui/fonts/` sono copie identiche di `app/tokens.css`, `app/componenti.css` e `app/fonts/` di [vincenzojrs/SleepGuardian](https://github.com/vincenzojrs/SleepGuardian), commit `83521bd87461920cc550ae6792fc077f6e6fb0d5`. Non si modificano qui: si cambiano là e si ricopiano. Il carattere ha la sua licenza in `ui/fonts/OFL.txt`.
