# EP-12 - Prova completa con Sleep Guardian e guida d'uso

Ticket: #12. Piano generale: `2026-12-29-emgpap.md`, verifica "Da capo a fondo". Approvato dal proprietario il 29/12/2026, con le prove tenute nel repository.

In parole semplici: si controlla che ciò che EMGPAP esporta arrivi giusto in Sleep Guardian, e si scrive come si usa l'app.

## Vincoli

- Solo dati sintetici. Gli originali non si modificano.
- Sleep Guardian si usa da `origin/main` in sola lettura: ogni modifica là ha un ticket in quella repository.
- Niente dipendenze nuove: Playwright e Chromium sono quelli già installati in Sleep Guardian.
- La nuova prova gira solo in locale, non nei controlli automatici di GitHub.

## Task 1 - Pacchetti di prova

- Create: `app/src-tauri/examples/prova_completa.rs`
- Uso: `cargo run --example prova_completa -- <cartella vuota>`
- Con le stesse funzioni che usa l'app: importa una notte sintetica (`tests/sintetico`) con un buco, contrazioni, elettrodi staccati, un marcatore e una nota con virgola; conferma alcune contrazioni; scrive `senza_scarto.zip`, `scarto.zip` (+120 s) e `attesi.json` (inizio e fine dei tratti, eventi con ora, tipo e testo).

## Task 2 - Prova in Sleep Guardian

- Create: `tools/prova_sleep_guardian.js`
- Uso: `node tools/prova_sleep_guardian.js <cartella SleepGuardian> <cartella dei pacchetti>`
- Crea una notte PAP sintetica alle stesse ore, apre la pagina in Chromium, collega il pacchetto e confronta con `attesi.json`. Schermate in locale.

| Controllo | Atteso |
|---|---|
| Orari | Inizio, fine ed eventi coincidono |
| Buchi | Le pause di Sleep Guardian sono quelle della notte sintetica |
| Scarto | Con `scarto.zip` tutto è avanti di 120 s, non di 240; si legge "scarto di 120 s già applicato" |
| Reimporto | Stessa registrazione aggiornata: una sola, senza eventi doppi |
| Reimporto senza eventi o normalizzato | Non restano quelli di prima |
| Nomi, testo e durata degli eventi | Si annota cosa si vede |

Una differenza dovuta a EMGPAP si corregge in questo ticket, con prima un test che fallisce. Se cambia il formato esportato mi fermo e chiedo.

## Task 3 - Ticket in Sleep Guardian

Dal codice letto (da confermare con la prova): l'elenco degli eventi del sensore mostra ora, tipo e durata ma non `value`, quindi il testo delle note non si vede; i tipi `contrazione`, `difetto` e `nota` compaiono in minuscolo. Una sola issue in `vincenzojrs/SleepGuardian`, con dati sintetici, aperta dopo la prova. Nessun codice là in questo ticket.

## Task 4 - Guida d'uso

- Create: `docs/guida.md` - dalla microSD a Sleep Guardian: importare, guardare, prova di massima stretta, contrazioni, note, shift, esportare, collegare in Sleep Guardian, problemi comuni, limiti.
- Modify: `README.md` (collega la guida e toglie "per ora importa i file"), `app/README.md` (uso delle due prove, esito in "Esportazione").

## Verifiche

- `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo fmt --check`.
- La prova completa esce con 0; `tools/validate_sensor.py` di Sleep Guardian esce con 0 sui due ZIP.
- Ciclo di `AGENTS.md`: sviluppo con subagente leggero, revisione indipendente con `ponytail-review`, PR con `Closes #12`.

## Fuori perimetro e limiti

- I clic nella finestra di EMGPAP non sono coperti: restano al proprietario, con la notte vera (vincenzojrs/SleepGuardian#102).
