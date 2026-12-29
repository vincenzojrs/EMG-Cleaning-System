# EP-15: zoom, cursore e durate - piano di implementazione

> **Per gli agenti:** si segue il "Ciclo di una PR" di `AGENTS.md`, con `tdd` e `ponytail`.

Issue #29 (blocco #28 chiuso). Specifica: [piano](2026-12-29-emgpap.md); gesti e schermate: [prototipo](../../design/prototipo/README.md).

In parole semplici: ingrandisci i grafici trascinando, fissi un punto e leggi ora e valore. File salvati, calcoli e importazione non cambiano.

Regola del proprietario: EMGPAP, PolarPAP e Sleep Guardian devono restare una famiglia. Dove il prototipo o la issue dicono altro dalle due app, vale il comportamento comune.

## Comportamento

| Cosa | Regola |
|---|---|
| Durate | Notte intera, 1 ora, 10, 5 e 2 minuti, 30 e 10 secondi. Una durata più lunga della notte è spenta. Si centra sul punto, se visibile, altrimenti sul centro |
| Trascinare | Ingrandisce sul tratto scelto, minimo 10 secondi. Parte dopo 5 px: prima vale come clic |
| Maiusc e trascinare | Sposta la vista senza cambiare durata |
| Vista ingrandita | "Dalle ... alle ...", "Indietro", "Avanti" (80 per cento della vista, come le altre due), "Annulla zoom" (ultimi 50 ingrandimenti; gli spostamenti non contano) |
| Passaggio del mouse | Linea con ora e valore, su entrambi i grafici |
| Clic | Fissa il punto: ora e valore restano. "Annota" apre la nota a quell'ora. Con la nota aperta vale la riga "Nota aperta" |
| Doppio clic | Apre una nota in quel punto (non durante la prova di massimo) |
| Esc | Libera il punto, poi torna alla notte intera. Non agisce nei campi né con un dialogo aperto |
| Frecce | Sinistra e destra spostano la vista, come le altre due. Non nei campi |
| Maiusc e frecce, Invio | Come PolarPAP: spostano il punto di 1/100 della vista (almeno 1 s, nella vista); Invio sul grafico lo fissa, al centro se non c'è |
| Inizio, Fine | Portano il punto ai bordi, come oggi |
| Nota aperta | Un clic, o Invio sul grafico, scrive l'inizio e svuota la fine, senza fissare il punto; trascinare compila inizio e fine. A secondi interi. Il doppio clic non la riapre né la azzera (approvato dal proprietario il 29/12/2026) |
| Prova di massimo aperta | Trascinare aggiunge un tratto; due clic o Invio restano |
| Originale e normalizzato | Stessi gesti e tastiera su entrambi |

Un clic sull'ora in tabella continua a mostrare 10 minuti.

## Invarianti e casi di errore

- Nessuna scrittura nuova nella cartella di sessione; nessuna dipendenza nuova.
- Una richiesta superata si scarta. Trascinando c'è una sola richiesta in corso, poi l'ultima.
- Se il grafico non si ricarica, resta la vista di prima e compare l'errore.
- Cambiando sessione si azzerano vista, punto, storia e trascinamento in corso.
- Notte più corta di 10 secondi: si vede solo intera.

## File

| File | Cosa |
|---|---|
| `app/src-tauri/src/consultazione.rs` | `grafico(finestra: Option<(i64, i64)>, colonne)` al posto di `Ampiezza` e centro; il risultato ha `notte_ms` al posto di `ampiezza`, `dieci_minuti`, `dieci_secondi` |
| `app/src-tauri/src/consultazione.rs` | `valore(ms)`: mV e normalizzato del campione più vicino; nessun valore in un buco |
| `app/src-tauri/src/main.rs` | Argomenti del comando `grafico`, comando `valore` |
| `app/ui/gesti.js` (nuovo) | Mouse e tastiera sui due grafici |
| `app/ui/consultazione.js` | Vista, storia, disegno di punto, valore e selezione |
| `app/ui/revisione.js` | Orari della nota e tratti della prova da trascinamento |
| `app/ui/index.html`, `style.css` | Sette durate, riga dello zoom, "Annota" |
| `app/src-tauri/tests/consultazione.rs`, `ui.rs` | Test |
| `app/README.md` | Gesti e limiti |

## Punti di test (da approvare con il piano)

| Cosa | Casi |
|---|---|
| Intervallo | `None` è la notte intera; durata libera; sotto 10 s diventa 10 s; oltre la notte diventa intera; oltre un bordo si sposta dentro; estremi invertiti o enormi senza errori |
| Spostamento | `indietro` e `avanti` dell'80 per cento, assenti ai bordi |
| Dettaglio | Fino a 30 s nessun campione si unisce a un altro; "Dalle ... alle ..." ha i secondi sotto i 10 minuti |
| Valore | Campione esatto a ogni durata; in un buco nessun valore; normalizzato assente nei difetti |
| Interfaccia | `gesti.js` entra nei controlli di `ui.rs` |
| Invarianti | I test esistenti di `grafico` passano alla nuova firma con le stesse asserzioni |

## Passi

1. Rust: test di intervallo, spostamento, dettaglio e valore, che falliscono; poi la nuova firma e i comandi. Le tre ampiezze attuali continuano a funzionare. Commit.
2. Sette durate, "Annulla zoom", riga dello zoom. Commit.
3. `gesti.js`: trascinare, Maiusc, clic, passaggio del mouse, doppio clic, Esc, tastiera sui due grafici. Commit.
4. Trascinamento per nota e prova di massimo. Commit.
5. README, verifiche, prova dell'app. Si aggiornano i gesti nel README del prototipo e il criterio sulle frecce nella issue #29.

## Verifica

`cargo test --locked`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, CI verde.

I gesti non hanno test automatici: si prova l'app con la notte sintetica (`genera_notte`), ogni riga di "Comportamento", a 900 e 1120 px, chiaro e scuro. Ciò che non si riesce a provare si scrive nella PR.

## Confronto con le altre due app (29/12/2026)

| Tema | PolarPAP | Sleep Guardian | EP-15 |
|---|---|---|---|
| Sette durate, "Annulla zoom", trascinare, Maiusc, Esc, doppio clic | Sì | Sì | Uguale |
| Frecce | Spostano la vista | Spostano la vista | Uguale |
| Punto da tastiera | Maiusc e frecce, Invio | Non c'è, scelta aperta (SleepGuardian#78) | Come PolarPAP |
| "Indietro" e "Avanti" | 80 per cento | 80 per cento | Uguale |
| Valore al cursore | Campione letto | Campione letto | Uguale |
| Nota aperta, clic e trascinare ne scelgono gli orari | Sì | Sì | Uguale |

La prova di massimo esiste solo qui: trascinare aggiunge un tratto, come per la nota, e restano i due clic.

"Vai all'ora" c'è in Sleep Guardian ma non in PolarPAP: resta fuori da questo ticket.

Ritorno: revert della PR; nessun dato salvato cambia.
