# EP-05 - Importazione e cartella di lavoro

## Context

In parole semplici: scegli i file della microSD, l'app propone come riunirli e a che ora sono iniziati, tu confermi o correggi. Poi crea una cartella per sessione con copie identiche dei file. È la prima funzione visibile di EMGPAP e fissa il formato su cui poggiano tutti i ticket dopo.

Repository `EMG-Cleaning-System`, issue #5, ramo `feat/ep-05-importazione` da `origin/main` (`baa38c5` o successivo), una PR con `Closes #5`. I blocchi #3 e #4 sono chiusi e la issue non è assegnata. L'esito aperto di EP-02 non incide: qui il segnale non si interpreta.

## Formato persistente (da approvare)

```
EMGPAP-2026-01-15T21-15-00.000Z-3fa91c/
  originali/EMG012.CSV ...
  sessione.json
  annotations.csv     solo l'intestazione: start_unix_ns,type,end_unix_ns,value,quality,segment
  decisioni.json      {"versione":1,"decisioni":[]}
```

```json
{"versione":1,"app":"0.1.0","fuso":"Europe/Rome","inizio_unix_ns":"1768511700000000000",
 "originali":[{"nome":"EMG012.CSV","byte":123,"sha256":"..."}],
 "accensioni":[{"file":["EMG012.CSV","EMG013.CSV"],"causa":1,
                "inizio_unix_ns":"1768511700000000000","origine_ora":"mac"}]}
```

- `origine_ora`: `mac` oppure `mano`. Con un file senza campioni ora e origine sono `null`.
- L'ora sta per accensione, perché dopo un riavvio ognuna ha la sua. Vale per il primo campione letto.
- `file` conserva l'unione confermata: riaprendo la sessione non si ricalcola con regole forse cambiate.
- I 6 caratteri finali non vengono dal caso: sono i primi 6 dello SHA-256 delle impronte degli originali, in ordine alfabetico, seguite per ogni accensione (in ordine dei nomi dei file) da un a capo e `inizio_unix_ns,origine_ora`, con `null` se mancano (deciso dal proprietario il 29/12/2026).
- I marcatori del logger restano negli originali: copiarli in `annotations.csv` creerebbe due versioni della stessa cosa.
- Parametri e prova di massimo si aggiungono in EP-07 e EP-08, il contenuto delle decisioni in EP-10. Chi riscrive `sessione.json` conserva i campi che non conosce.

## Scelte da approvare

1. **Dove si salva:** al primo "Crea sessioni" l'app chiede la cartella e la ricorda. La vista la mostra, con "Cambia cartella". Nel wireframe non c'era.
2. **Correggere l'ora del Mac:** "Correggi l'ora" su ogni accensione, non solo su quelle senza ora. L'ora corretta diventa "ora inserita a mano".
3. **Cambio d'ora legale:** se l'ora scritta esiste due volte, l'app chiede "prima" o "seconda"; se non esiste, la rifiuta. Il fuso è quello del computer. Un'ora futura si rifiuta.
4. **"Non importare":** voce in più nel menu "Sta in", per copie incomplete e file che non servono.
5. **Quando "Crea sessioni" è fermo**, con il motivo scritto: manca un'ora, due accensioni della stessa registrazione si sovrappongono, una registrazione non ha campioni.
6. **File rifiutati dal lettore:** elencati con il motivo; gli altri proseguono. Due file scelti con lo stesso nome: si chiede di scegliere di nuovo.
7. **Stessa sessione già creata:** non si duplica e non si sovrascrive; l'app dice che c'è già. Con un'ora diversa nasce una cartella nuova.
8. **Errore a metà di più sessioni:** quelle complete restano, quella fallita non lascia cartelle a metà, e l'app dice quali sono riuscite. Riprovando, le prime risultano già presenti.
9. **Titolo:** inizio dalle 18:00 o prima delle 05:00 = "Notte tra 15 e 16 gennaio 2026"; altrimenti data e ora.
10. **Dopo la creazione** la prima sessione compare in "Sessione aperta", con "Chiudi sessione". "Apri in Consultazione" arriva con EP-06.

**Dipendenze nuove:** `serde`, `serde_json`, `jiff` (fusi e cambio d'ora) e `tauri-plugin-dialog` (finestre di sistema), già usate in PolarPAP; `sha2`, già prevista dal piano generale. Niente `uuid`.

## File

Percorsi relativi a `EMG-Cleaning-System/`.

| File | Modifica |
|---|---|
| `app/src-tauri/src/logger.rs` | `Accensione` dice anche da quali file viene; le regole di unione non cambiano |
| `app/src-tauri/src/importazione.rs` | Nuovo: file scelti, spostamenti, ore, blocchi, testo per la pagina |
| `app/src-tauri/src/sessione.rs` | Nuovo: formato, copia, impronte, creazione della cartella |
| `app/src-tauri/src/cartella.rs` | Nuovo: cartella ricordata, da `folder.rs` di PolarPAP |
| `app/src-tauri/src/main.rs`, `lib.rs`, `Cargo.toml`, `Cargo.lock`, `tauri.conf.json` | Comandi asincroni, finestre di sistema, dipendenze, `withGlobalTauri` |
| `app/ui/index.html`, `style.css`, `importazione.js` (nuovo) | Stati del wireframe da `#importa-vuoto` a `#importa-fatto-mano`, con i soli token |
| `app/src-tauri/tests/importazione.rs`, `sessione.rs` (nuovi), `ui.rs` | Casi sotto; `ui.rs` controlla anche il nuovo script |
| `app/README.md`, `docs/design/wireframe/README.md` | Formato, uso, limiti; scelte 1-10 e cambio d'ora tolto dai punti aperti |
| `docs/superpowers/plans/2026-12-29-ep-05-importazione.md` | Copia di questo piano, senza percorsi locali |

Da riusare: `leggi`, `proponi`, `ricomponi` di `logger.rs`; il generatore in `tests/sintetico/mod.rs`; da PolarPAP `folder.rs`, lo schema di `replace_file` (`session.rs`) e i comandi con finestra di sistema di `main.rs`. PolarPAP non si tocca.

## Come funziona

- **Interfaccia di `Importazione`:** `scegli(percorsi)`, `sposta(file, destinazione)`, `imposta_ora(accensione, data, ora, quale)`, `crea(cartella)`. Ognuna restituisce lo stato completo già in italiano; la pagina disegna e basta. Fuso e ora attuale si passano da fuori, così i test non dipendono dal computer.
- **Spostare un file** ricalcola le accensioni. Un'ora scritta a mano resta solo se l'accensione ha ancora gli stessi file.
- **Creazione:**
  1. Cartella temporanea nascosta accanto a quella finale.
  2. Copia dei file, con l'impronta calcolata sui byte letti. Se è diversa da quella della scelta, il file è cambiato e ci si ferma.
  3. Rilettura della copia e confronto dell'impronta.
  4. Scrittura dei tre file di sessione e sincronizzazione su disco.
  5. Se la cartella finale non esiste, rinomina. In caso di errore si toglie solo la temporanea creata ora.
- Gli originali si aprono in sola lettura. Lettura e copia stanno fuori dal thread della finestra; i pulsanti restano fermi finché non finiscono.

## Passi

1. `git fetch`, ramo da `origin/main`, copia del piano.
2. Un subagente leggero con `tdd` e `ponytail`, un commit per parte: `sessione.rs`, `importazione.rs`, comandi e schermata, documenti.
3. PR con criteri, comandi ed esiti, limiti, rischio, ritorno, modelli e skill.
4. Revisore indipendente di fascia alta, contesto pulito, con `ponytail-review` sul commit finale. Massimo tre cicli. Il merge è tuo.

## Punti di test (da approvare con il piano)

Tramite `Importazione` e la creazione della sessione, su cartelle temporanee e dati sintetici:

| Criterio | Casi |
|---|---|
| Proposta e conferma | Notte in due file più riavvio; spostamento, nuova registrazione, "Non importare"; file rifiutato accanto a file buoni; nomi uguali; file senza campioni |
| Ora a mano | Resta `mano` in `sessione.json`; correzione di un'ora del Mac; ora mancante, futura, inesistente e doppia (prima e seconda); accensioni sovrapposte |
| Impronte | Sorgenti identiche prima e dopo; copie uguali alle sorgenti; file cambiato dopo la scelta: rifiuto |
| Scrittura | Errore a metà: nessuna cartella finale né temporanea; seconda sessione fallita: la prima resta; sessione già presente: intatta |
| Formato | Contenuto esatto dei tre file; nome in UTC; notte a cavallo del cambio d'ora |

## Verifica

- Da `app/src-tauri/`: `cargo test --locked`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`.
- `cargo run --example genera_notte -- <cartella temporanea>`, poi importazione nell'app vera: riavvio senza ora, ora a mano, creazione, `shasum -a 256` su sorgenti e copie.
- Schermata a 900, 1120 e 1440 px, tema chiaro e scuro, mouse e sola tastiera, accanto al wireframe.
- Otto ore sintetiche: tempo di lettura e di creazione riportati nella PR.
- CI verde su macOS e compilazione Windows.

## Fuori perimetro, limiti e ritorno

- Fuori: elenco e riapertura delle sessioni, grafici (EP-06), cancellare o rinominare sessioni.
- Limite: provato solo con dati sintetici; il file vero lo provi tu alla fine, come deciso.
- Limite: chiudendo l'app prima di "Crea sessioni" la proposta si perde; i file sulla microSD no.
- Ritorno: revert della PR. Le cartelle già create restano, con gli originali leggibili da qualsiasi programma.
