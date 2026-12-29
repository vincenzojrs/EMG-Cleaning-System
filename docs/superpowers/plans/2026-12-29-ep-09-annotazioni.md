# EP-09: annotazioni manuali

Issue #9. Specifica: [piano](2026-12-29-emgpap.md), sezioni 2 e 5; wireframe `#rev-nota` e scelta 16.

In parole semplici: in Revisione vedi il grafico della notte e scrivi note su un istante o un intervallo. Le note restano nella cartella della sessione; i file del logger non si toccano.

## Comportamento

- Si attiva la voce "Revisione". Per ora contiene il grafico originale (lo stesso di Consultazione, con ampiezze e spostamenti) e il riquadro "Note". Contrazioni, difetti e parametri arrivano con EP-07 ed EP-10.
- Senza sessione aperta: stato vuoto che porta a Consultazione.
- Nota: testo obbligatorio su una riga (al massimo 200 caratteri), ora di inizio, ora di fine facoltativa. Si crea, si modifica, si rimuove con conferma.
- L'ora di inizio è già compilata con il punto scelto sul grafico.
- Le ore si scrivono come `hh:mm:ss`, nel fuso della sessione, e devono cadere dentro la notte. La fine viene dopo l'inizio. Se un'ora esiste due volte (cambio d'ora, registrazione oltre 24 h) l'app chiede "La prima volta" o "La seconda volta", come in Importazione.
- Sul grafico: un intervallo è una fascia, un istante una linea, con il numero N1, N2... della tabella. Clic sulla riga: il grafico va su quel punto a 10 minuti.

## Formato

`annotations.csv`, intestazione invariata `start_unix_ns,type,end_unix_ns,value,quality,segment`.

| Colonna | Valore |
|---|---|
| `start_unix_ns`, `end_unix_ns` | Nanosecondi; fine vuota per un istante, intervallo semiaperto |
| `type` | `manual`, come in PolarPAP |
| `value` | Il testo, sempre tra virgolette |
| `quality` | `manual` |
| `segment` | Vuoto |

- Le note si modificano solo se `type` e `quality` sono `manual`. Le altre righe restano come sono.
- Se il file manca è un elenco vuoto. Se è illeggibile la sessione si apre lo stesso, le note non si modificano e il file non si sovrascrive.
- Prima di scrivere si controlla che il file sia quello letto; poi file temporaneo e rinomina. Se fallisce, il modulo resta compilato.
- **Limite verso Sleep Guardian:** l'ADR 0004 non legge un campo con una virgola dentro. Qui il testo resta intatto; EP-11 lo adatta nell'`events.csv` esportato. Lo scrivo in un commento sulla issue #11.

## File

| File | Cosa |
|---|---|
| `app/src-tauri/src/annotazioni.rs` (nuovo) | Leggere, controllare e riscrivere `annotations.csv` |
| `app/src-tauri/src/csv.rs` (nuovo) | Lettore delle righe copiato da PolarPAP (commit `486d3e4`) |
| `consultazione.rs` | Note della sessione aperta, ore scritte in istanti, note nel grafico |
| `main.rs`, `lib.rs` | Comandi `note`, `salva_nota`, `rimuovi_nota` |
| `app/ui/` | `revisione.js` (modulo e tabella), `index.html`, `consultazione.js` (grafico condiviso e disegno delle note) |
| `app/README.md`, README del wireframe | Valori di `type`, limiti, scelte di EP-09 |

## Punti di test (da approvare con il piano)

Tramite `Consultazione`, su cartelle temporanee con dati sintetici:

| Criterio | Casi |
|---|---|
| Creare, modificare, rimuovere | Istante e intervallo; ordine per ora; nota inesistente |
| Riapertura | Uguali dopo chiusura e riapertura; testo con virgole, virgolette e accenti |
| Ore | Notte a cavallo di mezzanotte; fuori dalla notte; fine prima dell'inizio; ora doppia e ora inesistente |
| Protezione | File rovinato o cambiato da fuori non sovrascritto; righe di altro tipo invariate; scrittura fallita |
| Originali | Impronte uguali prima e dopo |

## Passi

1. Ramo da `origin/main` con questo piano.
2. Un subagente leggero con `tdd` e `ponytail`, un commit per parte: file delle note, ore e comandi, schermata, documenti.
3. Prova nell'app vera con la notte sintetica (chiaro e scuro, sola tastiera, 900 e 1440 px), poi PR con `Closes #9`.
4. Revisore indipendente di fascia alta, contesto pulito, con `ponytail-review`. Massimo tre cicli. Il merge è tuo.

Verifica: `cargo test --locked`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, CI verde.

Ritorno: revert della PR; le note già scritte restano nelle cartelle di sessione.
