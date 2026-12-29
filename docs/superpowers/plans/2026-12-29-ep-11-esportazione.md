# EP-11 - Esportazione per Sleep Guardian, con scarto

Ticket: #11. Piano generale: `2026-12-29-emgpap.md`, sezione 4. Approvato dal proprietario il 29/12/2026.

In parole semplici: un pulsante "Esporta" scrive un solo file ZIP che Sleep Guardian apre già, con segnale, contrazioni confermate, difetti, marcatori e note.

## Pacchetto

Contratto: ADR 0004 di Sleep Guardian. ZIP senza sottocartelle, dipendenza `zip` come in PolarPAP (già approvata nel ticket).

- `manifest.json`: `format` `sleep-guardian-sensor`, `version` 1, `id` = nome della cartella di sessione, `source` EMGPAP con la versione, `time_zone`, `applied_shift_ns` come stringa, `channels`, `events` se inclusi. Ogni file ha l'impronta SHA-256.
- Originale: canale `regular`, `int16` little-endian, mV, `rate` 100/1, tutti i campioni. Nessun `valid_range`.
- Normalizzato (a scelta): `regular`, `float32`, unità `x` o `%`, il nome dice il metodo; NaN dove il segnale corretto manca, mai zero. Se manca il riposo stimato non si include, e la finestra lo dice.
- Un file per tratto. Un tratto nuovo solo per cambio di `tratto` (pausa oltre 15 ms, accensione, campioni persi) o per un ritardo di oltre 15 ms rispetto a `inizio + i * 10 ms`, mai per un anticipo.
- Inizio esportato di un tratto: il maggiore tra l'ora reale del primo campione e l'ultimo campione nominale del tratto precedente. Il ritardo si misura da quell'inizio.
- Se l'ora esportata di un campione va avanti di oltre 1 secondo sulla vera, l'esportazione si ferma: i campioni sono più fitti di 100 al secondo.
- Accensioni che si sovrappongono nel tempo: l'esportazione si ferma con un messaggio che dice di controllare le ore delle accensioni, visibile già all'apertura della finestra.

Modifica approvata dal proprietario dopo la revisione indipendente: la regola precedente (scostamento in entrambi i versi) bloccava l'esportazione a ogni recupero di un ritardo.
- `events.csv` (a scelta): colonne `start_unix_ns,type,end_unix_ns,value`. `type`: `difetto`, `contrazione` (solo confermate), `marcatore`, `nota`. `value` senza virgole, virgolette e a capo: la virgola diventa `;`, il decimale usa il punto. `annotations.csv` non cambia.
- Scarto: sommato a tutti i tempi (canali ed eventi). + vuol dire orologio PAP avanti e tempi spostati in avanti.

## Scrittura

- Nome: `AAAA-MM-GG_HHMMSS_EMG_export.zip`, ora locale dell'inizio con lo scarto. Se esiste: `_2`, `_3`. Mai sovrascrivere.
- File temporaneo nella stessa cartella, poi pubblicazione col nome finale. Errore o annullamento: non resta nulla a metà.
- Gli originali non si toccano.
- `annotations.csv` o `decisioni.json` illeggibili: con gli eventi attivi l'esportazione si blocca; senza si può esportare.

## Interfaccia (come il prototipo)

- Box "Shift": verso + o -, ore, minuti, secondi, nuovo inizio e nuova fine, al massimo 24 ore. Ricordato in `sessione.json`, campo nuovo `scarto_pap_ns` (stringa in ns, assente se zero), con le stesse protezioni di `prova_massimo`. Un campo illeggibile non si sovrascrive e blocca l'esportazione con un messaggio.
- "Esporta": contenuto (originale sempre incluso; normalizzato; gruppo contrazioni, difetti, marcatori e note), conteggi, avviso sulle contrazioni da rivedere, scarto, nome del file, cartella (predefinita `Documenti/SleepGuardian`, "Cambia..." vale fino alla chiusura dell'app), avanzamento, "Annulla", esito con "Mostra nella cartella".
- Fuso della sessione non riconosciuto: si usa quello del computer e la finestra lo dice.

## Verifiche

- Test prima del codice, con dati sintetici: contenuto e impronte, tratti, NaN, sole confermate, virgole, scarto nei due versi, `id` stabile, nome già presente, annullamento ed errore senza resti, sovrapposizione, originali invariati, `scarto_pap_ns`.
- `cargo test --locked` da `app/src-tauri/`.
- `python3 tools/validate_sensor.py <zip>` di Sleep Guardian esce con 0 su ZIP sintetici (in locale, riportato nella PR).
- `app/README.md` aggiornato.

Fuori perimetro: la prova dentro Sleep Guardian (EP-12).
