# EP-14: una sola area - piano di implementazione

> **Per gli agenti:** si segue il "Ciclo di una PR" di `AGENTS.md`, con `tdd` e `ponytail`.

Issue #28. Specifica: [piano](2026-12-29-emgpap.md); schermate: [prototipo](../../design/prototipo/README.md).

In parole semplici: importi, guardi e annoti senza cambiare schermata. Le regole di importazione, i calcoli e i file salvati restano come sono.

## Comportamento

| Cosa | Regola |
|---|---|
| Menu | Solo "Consultazione". Spariscono Importazione, Revisione ed Esportazione (spenta): l'esportazione torna come pulsante con EP-11 |
| Avvio | L'app si apre sull'elenco |
| Importa | "Importa file EMG..." nell'elenco e nello stato vuoto. Se c'è già una proposta la mostra, altrimenti apre la scelta dei file. "Torna all'elenco" non perde la proposta |
| Elenco | Colonne Sessione (con inizio), Durata, Normalizzazione, Azioni |
| Notte aperta, in alto | Data, messaggio (note non leggibili, prova non usabile, nessun riposo), Durata, "Difetti", "Segnale non usabile", dati della sessione (ora e sua origine, fuso, originali, cartella) |
| Box "Normalizzazione" | Metodo, riposo, deriva, prova di massimo. La scelta dei tratti resta quella di EP-08: due clic o Invio |
| Box "Difetti, note e marcatori" | Una tabella in ordine di ora: Inizio, Voce (D, N, M), Durata, Dettaglio, Stato, Azioni. Filtri Tutto, Difetti, Note, Marcatori. Il clic sull'ora porta i grafici lì, a 10 minuti |
| Grafici | Due riquadri, stesso asse del tempo. Difetti, note e marcatori su entrambi; riposo stimato solo sull'originale |
| Scala dell'originale | Solo sui campioni buoni in vista, riposo compreso. I difettosi escono dal bordo, con "Elettrodi staccati" scritto sulla fascia. Se in vista non c'è nessun campione buono, la scala li comprende |

Restano come oggi: tre ampiezze, "Indietro" e "Avanti", clic e frecce, modulo delle note, conferma di rimozione, ordine del fuoco da tastiera.

## Fuori perimetro

- Durate, zoom, trascinamento, Esc e doppio clic: EP-15.
- Contrazioni, loro colonna, filtri e valori in alto: EP-10.
- "Esporta" e "Shift": EP-11.
- "Mostra nella cartella": richiederebbe una dipendenza nuova.
- "Note non leggibili" nell'elenco: oggi l'elenco non legge le note; si vede aprendo la notte.

## File

| File | Cosa |
|---|---|
| `app/src-tauri/src/consultazione.rs` | Elenco unico delle voci (con marcatori numerati e durata), scala sui campioni buoni, dati e totali della notte |
| `app/src-tauri/src/main.rs` | Comando delle voci al posto di `difetti` e `note`; `salva_nota` e `rimuovi_nota` rendono lo stesso elenco |
| `app/ui/` | Una sola area, importazione dentro Consultazione, box, due riquadri |
| `app/src-tauri/tests/` | `consultazione.rs`, `ui.rs` |
| `app/README.md`, `docs/design/wireframe/README.md` | Scelte di EP-14 |

`importazione.rs`, `logger.rs`, `sessione.rs` e `annotazioni.rs` non cambiano comportamento.

## Punti di test

| Cosa | Casi |
|---|---|
| Voci | Ordine di ora e numerazione; stessa ora; notte senza voci; note illeggibili: restano difetti e marcatori |
| Scala | Un tratto staccato non alza la scala; tutto staccato la scala lo comprende; saturazione e salto isolato fuori scala |
| Totali | Numero dei difetti e durata non usabile con valori noti |
| Invarianti | I test di importazione, sessione e annotazioni passano senza modifiche |

L'interfaccia non ha test automatici oltre a `ui.rs`: si avvia l'app con dati sintetici e si percorrono elenco vuoto, importazione, notte, nota, prova di massimo, a 900 e 1120 px, chiaro e scuro. Ciò che non si riesce a provare si scrive nella PR.

Verifica: `cargo test --locked`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, CI verde.

## Colonna "Normalizzazione": opzione A, approvata dal proprietario

L'elenco legge solo inizio e fine dei file, quindi non sa se una notte è tutta staccata.

| Opzione | Effetto |
|---|---|
| A (scelta) | La colonna dice solo ciò che è salvato: "% del massimo" o "Volte il riposo". "Non disponibile" si vede aprendo la notte. Il criterio della issue resta scoperto in elenco, e la PR lo dice |
| B | L'elenco legge per intero ogni notte: valore esatto, ma elenco più lento a ogni apertura, di più con molte notti |
| C | Si salva il dato in `sessione.json`: cambia il formato, contro il criterio "formato invariato" |

## Limiti e ritorno

È il ticket più largo sull'interfaccia: la revisione indipendente va fatta anche sull'app avviata. Ritorno: revert della PR; nessun dato salvato cambia.
