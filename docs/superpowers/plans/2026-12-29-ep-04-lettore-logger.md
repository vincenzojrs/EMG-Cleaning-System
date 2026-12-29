# EP-04 - Lettore del logger, ricomposizione dei file e dati sintetici

## Context

In parole semplici: una notte può finire in più file sulla microSD, con pezzi ripetuti o senza ora. In questo ticket l'app impara a leggerli, a capire quali vanno insieme e a dire che cosa non torna. Non si vede ancora nulla a schermo: la vista Importazione è EP-05.

Repository `EMG-Cleaning-System`, issue #4, un ramo `feat/ep-04-lettore-logger` da `origin/main` aggiornato, una PR con `Closes #4`. EP-01, che lo bloccava, è chiuso. L'esito aperto di EP-02 non incide: qui il segnale non si interpreta.

## Che cosa ho verificato nel codice del logger v2

Letto dalla copia che avevi incollato in una sessione precedente, non da un file vero.

| In parole semplici | Dettaglio |
|---|---|
| Ogni file dice se è l'inizio di un'accensione | Apre con `# evento,avvio,<campione>,<causa>`. Campione 0: accensione nuova. Maggiore di 0: è ripartita solo la microSD |
| La causa non basta per separare | La stessa causa si riscrive anche quando riparte solo la microSD |
| I doppioni nascono solo dal logger che riscrive | Riparte da `inizioBlocco`, al massimo 2048 byte (circa 100 righe), con gli stessi valori |
| I campioni persi vengono contati | `campione` continua a crescere, con l'evento `persi` |
| L'ora può riferirsi a un campione non ancora scritto | `ora_mac` usa il prossimo campione, che può finire nel file dopo |
| L'ordine dei nomi non è garantito | Il logger usa il primo numero libero: se cancelli un file vecchio, il numero si riusa |

## Scelte da approvare

1. **Stessa accensione:** `avvio` maggiore di 0, stessa causa, e `campione` e `tempo_ms` coerenti con un'accensione già letta (10 ms per campione, tolleranza 1 s). Si cerca tra tutte le accensioni, non solo nel file prima.
2. **Errore proprio nel primo blocco:** anche il file nuovo riparte da 0. È la stessa accensione solo se tutti i campioni in comune sono identici; altrimenti è un riavvio.
3. **Riavvio:** causa 1 propone una registrazione nuova, le altre la stessa notte del file precedente per nome. Ogni accensione conserva la propria ora: se manca, va chiesta solo per quella.
4. **`avvio` assente o illeggibile:** registrazione nuova con avviso. Meglio separare che unire notti diverse; potrai spostare il file.
5. **Doppioni diversi:** vale il file successivo, con conteggio e intervallo segnalati, come nel wireframe. Il logger non dovrebbe produrli, quindi indicano un file rovinato.
6. **Ora:** vale il primo `ora_mac`, con lo scostamento dell'ultimo, senza soglia. Se il campione manca si usa il successivo, corretto di 10 ms per campione mancante (ADR 0004). Se non ce n'è uno successivo si usa l'ultimo presente, sempre corretto: l'ADR non lo prevede, lo aggiungo io.
7. **Contatori che tornano indietro dentro un file:** una singola riga incoerente si scarta e si conta. Se il salto persiste, il file si rifiuta con un messaggio chiaro, per non perdere in silenzio mezza notte.
8. **Cambio d'ora legale:** qui i tempi sono solo UTC, quindi la notte resta continua. L'ora inserita a mano, ambigua in quella notte, si decide in EP-05 insieme alla schermata.

Nessuna dipendenza nuova e nessun formato salvato su disco.

## File

| File | Contenuto |
|---|---|
| `app/src-tauri/src/lib.rs` | Nuovo: `pub mod logger;`, come in PolarPAP, per provarlo dai test |
| `app/src-tauri/src/logger.rs` | Nuovo: lettura, proposta, ricomposizione |
| `app/src-tauri/tests/logger.rs` | Nuovo: casi sotto |
| `app/src-tauri/tests/sintetico/mod.rs` | Nuovo: generatore, a seme fisso. Imita il logger: intestazione, eventi, blocchi riscritti, riavvii |
| `app/src-tauri/examples/genera_notte.rs` | Nuovo: scrive i file sintetici in una cartella scelta, senza sovrascrivere. Riusa il generatore, servirà in EP-05 e EP-12 |
| `docs/design/wireframe/README.md` | Scelta 5: tolto "Da verificare in EP-04" |
| `docs/superpowers/plans/2026-12-29-ep-04-lettore-logger.md` | Copia di questo piano, senza percorsi locali |

`csv.rs` di PolarPAP non si riusa: tratta i commenti `#` come righe e una riga sbagliata ferma tutto. Qui bastano righe divise alla virgola.

## Interfaccia

```rust
pub fn leggi(nome: &str, input: &mut dyn BufRead) -> Result<FileLogger, String>
pub fn proponi(file: &[FileLogger]) -> Vec<Vec<usize>>       // gruppi di file, uno per registrazione
pub fn ricomponi(file: &[&FileLogger]) -> Vec<Accensione>    // anche dopo uno spostamento a mano
```

- `FileLogger`: nome, campioni (`campione`, `tempo_ms`, `mv` in `i16`), eventi, righe scartate.
- `Accensione`: campioni uniti in ordine, eventi senza doppioni, causa, inizio in ms Unix se noto, scostamento dell'ultima ora, doppioni identici tolti, doppioni diversi con intervallo, avvisi in italiano.
- Gli eventi sconosciuti si conservano. Un evento su un campione mancante resta con il suo indice.
- Lettura a flusso, UTF-8 non valido tollerato riga per riga. L'ultima riga senza a capo è troncata: scartata e contata.
- Errore: intestazione diversa da `campione,tempo_ms,mV`, oppure punto 7. Un file con la sola intestazione è valido, con avviso.

## Passi

1. `git fetch`, ramo da `origin/main`, copia del piano.
2. Un subagente leggero, con `tdd` e `ponytail`, scrive il generatore, poi un test alla volta e il codice minimo.
3. Riscontro dei criteri della issue, PR con comandi, esiti, limiti, modelli e skill usati.
4. Revisore indipendente di fascia alta, contesto pulito, con `ponytail-review` sul commit finale. Massimo tre cicli. Il merge è tuo.

## Test

| Criterio della issue | Casi |
|---|---|
| Eventi per indice | Evento prima dei suoi campioni; evento sul primo campione del file dopo |
| Stessa accensione | microSD ripartita con doppioni identici; doppioni diversi; buco tra i file; errore nel primo blocco; nomi in ordine inverso |
| Riavvio | Causa 1; causa 5 e 9; contatori da zero con valori diversi; `avvio` assente; file spostato a mano e ricomposto |
| `ora_mac` | Assente; ripetuta con scostamento; su campione perso; oltre l'ultimo campione; solo nel secondo file della stessa accensione; riavvio senza ora |
| Righe illeggibili | Ultima troncata; campi mancanti; numero fuori scala; byte non UTF-8; riga singola con contatore sbagliato; salto persistente, rifiutato |
| Altro | Elettrodi staccati per ore: campioni conservati; cambio d'ora legale: nessun buco |

## Verifica

- `cargo test --locked` da `app/src-tauri/` e `python3 -m unittest discover -s tools -p 'test_*.py'` dalla radice, in parallelo: tutti verdi.
- `cargo run --example genera_notte -- <cartella temporanea>`: file sintetici con doppioni e un riavvio. `tools/riepilogo_segnale.py` li legge senza errori: è un controllo indipendente del formato.
- Lettura di 8 ore sintetiche (circa 2,9 milioni di righe) in versione ottimizzata: tempo riportato nella PR.
- Impronte SHA-256 dei file sintetici uguali prima e dopo la lettura.
- CI verde su macOS e compilazione Windows.

## Limiti e ritorno

- Provato solo con dati sintetici: il file vero lo provi tu alla fine, come deciso.
- Se si riusano numeri vecchi, un riavvio con causa diversa da 1 può essere proposto con la notte sbagliata: si corregge spostando il file.
- Per tornare indietro si annulla la PR: l'app non usa ancora questo modulo.

## Modifica del 29/12/2026: la scelta 1 è sostituita

In parole semplici: due file si uniscono solo se ripetono campioni che lo provano. Cause e tempi simili non bastano più.

Il proprietario ha sostituito la scelta 1 con queste regole:

1. Serve la stessa causa di avvio e almeno un campione identico in comune, con quelli diversi non in maggioranza. Non si sceglie più l'accensione che finisce più vicino.
2. Con più di 230 campioni in comune non è un blocco riscritto e non si unisce, anche se `avvio` è 0. Fa eccezione la copia di un file, con campioni tutti uguali.
3. Se un file con `avvio` maggiore di 0 resta il primo della sua accensione, un avviso dice che l'inizio manca o non è provato.

La scelta 2 resta (con `avvio` 0 i campioni in comune devono essere tutti identici). La proposta delle registrazioni non cambia: causa 1 nuova, le altre la stessa notte.

Conseguenza: se la scrittura fallita non lascia nessuna riga nel primo file, i due file non si uniscono.
