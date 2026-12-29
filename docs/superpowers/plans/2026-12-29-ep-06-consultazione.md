# EP-06 - Consultazione con grafici

## Context

In parole semplici: oggi EMGPAP crea le cartelle di sessione, ma poi non le sa riaprire. Con EP-06 vedi l'elenco delle sessioni, ne apri una e guardi il segnale, dalla notte intera fino a 10 secondi. Serve anche a EP-07 ed EP-09, che lavorano su questi grafici.

Repository `EMG-Cleaning-System`, issue #6, ramo `feat/ep-06-consultazione` da `origin/main` (`27e3727` o successivo), una PR con `Closes #6`. EP-05 è unito, PP-10 di PolarPAP pure, la issue non è assegnata. Il formato su disco non cambia e non servono dipendenze nuove.

## Decisioni prese con te

| Tema | Scelta |
|---|---|
| Segnale normalizzato | Ora solo l'originale in mV. Il secondo grafico passa a EP-08, scritto nella PR |
| Punto dello zoom | Quello scelto con clic o frecce, se è visibile; altrimenti il centro di ciò che vedi |
| Ampiezze | Notte intera, 10 minuti, 10 secondi |

## Scelte da approvare con il piano

1. **Elenco:** colonne Sessione, Inizio, Durata, Apri. "Inizio" non è nel wireframe: distingue due sessioni della stessa notte con l'ora corretta. "Normalizzazione" arriva con EP-08.
2. **Cartella dell'elenco:** è quella di lavoro già ricordata; "Cambia cartella" vale anche qui. Senza cartella o senza sessioni si vede lo stato vuoto, con "Vai a Importazione".
3. **Sessioni non leggibili:** restano in elenco con il motivo e senza "Apri". Vale per `sessione.json` rovinato o di una versione più recente.
4. **Originali cambiati:** all'apertura si ricalcolano le impronte. Se un file manca o è diverso, la sessione non si apre e l'app dice quale file.
5. **Buchi:** c'è un buco quando manca un indice `campione`, passano oltre 15 ms (come nel piano generale) o cambia l'accensione. La linea si interrompe. Un avviso dice quanti sono nel tratto visibile e quanto durano in tutto, perché 1 secondo su 8 ore non si vede.
6. **Viste lunghe:** per ogni colonna di pixel si disegnano minimo e massimo, così nessuno scatto sparisce.
7. **Orari:** nel fuso scritto nella sessione; se non è riconosciuto, in quello del computer.
8. **Notte più corta dell'ampiezza:** quel pulsante è spento.
9. **Una sola sessione aperta** per tutta l'app. Dopo "Crea sessioni" la prima è aperta davvero e compare "Apri in Consultazione".

## File

Percorsi relativi a `EMG-Cleaning-System/`.

| File | Modifica |
|---|---|
| `app/src-tauri/src/sessione.rs` | Lettura di `sessione.json`, elenco della cartella, apertura con controllo delle impronte |
| `app/src-tauri/src/consultazione.rs` | Nuovo: sessione aperta, righe dell'elenco, intervallo, curva ridotta, tacche, marcatori, testi |
| `app/src-tauri/src/logger.rs` | `unisci` diventa pubblica; l'ora di un campione dal suo indice si ricava dalla logica di `inizio`. Le regole non cambiano |
| `app/src-tauri/src/importazione.rs` | `aperta` passa a `consultazione.rs`; `crea` dice quale cartella aprire; `titolo` e `durata` condivisi |
| `app/src-tauri/src/main.rs`, `lib.rs` | Comandi asincroni `elenco`, `apri`, `grafico`; `crea` e `chiudi_sessione` aggiornati |
| `app/ui/index.html`, `style.css`, `importazione.js`, `consultazione.js` (nuovo) | Menu attivo, elenco, vuoto, grafico; solo colori di `tokens.css` |
| `app/src-tauri/tests/consultazione.rs` (nuovo), `sessione.rs`, `importazione.rs`, `ui.rs` | Casi sotto; `ui.rs` controlla anche il nuovo script |
| `app/README.md`, `docs/design/wireframe/README.md` | Uso, limiti, commit di origine del codice copiato; scelte 1-9 e punti aperti chiusi |
| `docs/superpowers/plans/2026-12-29-ep-06-consultazione.md` | Copia di questo piano, senza percorsi locali |

**Da riusare, da PolarPAP `origin/main` (`00271a6`):** `Grid::curve`, `ticks`, `hms` di `view.rs`; `paint`, `timeAt` e il ridisegno per larghezza e tema di `consultazione.js`. Niente ECG, HRV, ZIP, medie. PolarPAP si legge con `git show`: lì c'è lavoro in corso e non si tocca.

## Come funziona

- **Interfaccia di `Consultazione`:** `elenco(cartella)`, `apri(cartella, nome)`, `grafico(ampiezza, centro_ms, colonne)`, `chiudi()`. Restituiscono testi già in italiano; la pagina disegna e basta.
- **Durata nell'elenco:** non è in `sessione.json`. Si leggono solo i primi e gli ultimi 64 KB di ogni originale, passati a `leggi`. Così l'elenco non rilegge tutte le notti e il formato resta uguale.
- **Apertura:**
  1. `nome` deve essere una sessione della cartella; i nomi degli originali devono essere semplici nomi di file, mai percorsi.
  2. Lettura in sola lettura, controllo delle impronte, `leggi`.
  3. `unisci` sui gruppi scritti in `accensioni.file`: l'unione confermata non si ricalcola.
  4. Ora di un campione = `inizio_unix_ns` dell'accensione + `tempo_ms` - `tempo_ms` del primo campione.
  5. Se qualcosa fallisce, resta aperta la sessione di prima.
- **Intervallo:** calcolato in Rust attorno al centro e tenuto dentro la notte. "Indietro" e "Avanti" spostano di mezza schermata e si spengono ai bordi.
- **Curva:** come in PolarPAP, ma un buco tutto dentro una colonna non la spezza. La quantità di dati resta legata ai pixel anche con molti buchi.
- **Scala verticale:** adattata al tratto visibile, con valori tondi sull'asse. I marcatori sono triangoli sull'asse del tempo; se il loro campione manca, vale l'ora calcolata.
- **Tastiera:** il grafico prende il focus. Frecce per spostare il punto, Inizio e Fine per i bordi; l'ora del punto è scritta e letta dallo screen reader. Tutto il resto sono pulsanti, e il focus non si perde dopo un comando.

## Passi

1. `git fetch`, ramo da `origin/main`, copia del piano.
2. Un subagente leggero con `tdd` e `ponytail`, un commit per parte: lettura ed elenco, `consultazione.rs`, comandi e schermata, documenti.
3. Prova nell'app vera, poi PR con criteri, comandi ed esiti, limiti, rischio, ritorno, modelli e skill. Un commento sulla issue #8 ricorda il secondo grafico.
4. Revisore indipendente di fascia alta, contesto pulito, con `ponytail-review` sul commit finale. Massimo tre cicli. Il merge è tuo.

## Punti di test (da approvare con il piano)

Tramite `Consultazione`, su cartelle temporanee create con `sessione::crea` e il generatore `tests/sintetico/mod.rs`:

| Criterio | Casi |
|---|---|
| Elenco | Più recente in alto; ora a mano; cartelle nascoste ed estranee ignorate; JSON rovinato o versione futura con motivo; durata uguale a quella dopo l'apertura; cartella vuota o assente |
| Apertura | Unione presa da `sessione.json`; originale mancante o cambiato; nome con percorso rifiutato; errore che lascia aperta la sessione di prima; originali identici prima e dopo |
| Intervalli | Notte intera, 10 minuti, 10 secondi; centro vicino ai bordi; Indietro e Avanti; notte più corta; notte con cambio d'ora legale |
| Buchi | 1 s perso, riavvio, riga scartata: tratti separati, nessun valore a zero; conteggio nel tratto visibile; buco dentro una colonna |
| Curva | Minimo e massimo conservati (uno scatto di un solo campione si vede nella notte intera); a 10 secondi tutti i campioni; punti limitati dalle colonne; valore costante |
| Marcatori | Ora giusta, anche con il campione mancante e dopo un riavvio |
| Dopo l'importazione | La prima sessione creata è aperta; "Chiudi sessione" la chiude ovunque |

I test di `importazione.rs` che oggi controllano `aperta` si spostano sulla nuova posizione, con le stesse asserzioni.

## Verifica

- Da `app/src-tauri/`: `cargo test --locked`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`.
- `cargo run --example genera_notte -- <cartella temporanea>`, poi nell'app vera: importare, "Apri in Consultazione", le tre ampiezze, il secondo perso, il riavvio, il marcatore, chiudere e riaprire l'app e la sessione. `shasum -a 256` sugli originali prima e dopo.
- Schermata a 900, 1120 e 1440 px, tema chiaro e scuro, mouse e sola tastiera, accanto al wireframe.
- Otto ore sintetiche in release: tempi di elenco, apertura e grafico riportati nella PR.
- CI verde su macOS e compilazione Windows.

Ciò che non riesco a provare nell'app vera lo scrivo nella PR come non provato: in EP-05 questa prova era rimasta aperta.

## Fuori perimetro, limiti e ritorno

- Fuori: normalizzato (EP-08), difetti (EP-07), note (EP-09), cancellare o rinominare sessioni, ore scritte a mano per l'intervallo, zoom trascinando.
- Limite: gli elettrodi staccati si vedono nell'originale (circa 2750 mV) e allargano la scala della notte intera, finché EP-07 non li riconosce.
- Limite: provato solo con dati sintetici; il file vero lo provi tu alla fine, come deciso.
- Ritorno: revert della PR. Nessun file su disco viene scritto o cambiato da questa vista.
