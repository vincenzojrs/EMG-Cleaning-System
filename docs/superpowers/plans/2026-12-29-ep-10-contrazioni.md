# EP-10: contrazioni proposte e revisione - piano di implementazione

> **Per gli agenti:** si segue il "Ciclo di una PR" di `AGENTS.md`, con `tdd` e `ponytail`.

Issue #10. Specifica: [piano](2026-12-29-emgpap.md), sezioni 2, 3 e 5; [prototipo](../../design/prototipo/README.md), `Notte`, `Notte-Gruppi`, `Notte-Rivedi`, `Notte-Regola`, `Elenco`.

In parole semplici: l'app propone i momenti in cui sembra che tu abbia stretto, e decidi tu uno alla volta o a gruppi. Si tengono solo quelli confermati. Non è una diagnosi.

## Regola proposta (da approvare)

| Parametro | Valore | Da dove viene |
|---|---|---|
| Scatto | da 0,25 a 2 s | criteri di Lavigne 1996, da fonti secondarie |
| Serie di scatti | almeno 3 | idem |
| Stretta prolungata | oltre 2 s | idem |
| Mista | scatti e stretta nello stesso episodio | idem |
| Pausa massima nello stesso episodio | meno di 3 s | convenzione riportata dalle fonti, non verificata sull'originale |
| Soglia con prova di massimo | 10% del massimo volontario | la più usata secondo uno studio del 2025 |
| Soglia senza prova | 3 volte il riposo | scelta nostra: le fonti usano almeno 2 volte il segnale di fondo, qui con margine |
| Calo ignorato dentro uno scatto o una stretta | meno di 0,1 s | scelta nostra contro lo sfarfallio attorno alla soglia |

Limiti: i valori della letteratura sono per EMG da laboratorio con polisonnografia, non per l'inviluppo di questo sensore. "Volte il riposo" di EP-08 (0 = riposo, 1 = mediana del segnale corretto) non è la stessa misura del "segnale di fondo" delle fonti. L'articolo originale del 1996 non è stato letto.

Fonti:
- Maeda e altri, J Prosthodont Res 64(1):90-97 (solo riassunto letto): scatti oltre 2 volte il fondo e da 0,25 s; prove al 5-20% del massimo. https://www.jstage.jst.go.jp/article/jpr/64/1/64_90/_article/-char/en
- Criteri AASM riportati in fonti secondarie (solo estratti di ricerca): ampiezza almeno doppia del fondo, 0,25-2 s, 3 scatti o 1 oltre 2 s. https://pmc.ncbi.nlm.nih.gov/articles/PMC8397703
- Soglia al 10% (solo estratto di ricerca): https://link.springer.com/doi/10.1007/s00784-025-06394-2

## Comportamento

- Un episodio non attraversa difetti, buchi o punti senza riposo.
- Un tratto sopra soglia sotto 0,25 s non conta. Uno o due scatti isolati non sono una proposta.
- Box "Regola delle contrazioni": valori modificabili, le due soglie separate (si mostra quella del metodo in uso), "Ricalcola le proposte", spiegazione a parole.
- Una proposta che si sovrappone a una decisione (confermata o scartata) non compare: le confermate restano con il loro intervallo, le scartate non ricompaiono, anche cambiando regola o metodo.
- Scelta del proprietario dopo la revisione: la regola di sovrapposizione resta, e l'app avvisa quante proposte nasconde che hanno almeno la durata minima di uno scatto fuori da ogni decisione.
- Tabella unica: righe C1, C2... con Conferma e Scarta, selezione a gruppi, filtri Contrazioni e Scartate. "Annulla" su una decisa la riporta da rivedere (si toglie la decisione).
- "Rivedi le N contrazioni": 30 secondi di segnale attorno, Conferma o Scarta, poi la successiva da rivedere.
- Sui due grafici: da rivedere e confermate distinte, anche senza il solo colore.

## Persistenza (formato da approvare)

- `decisioni.json` resta `versione` 1. Ogni voce di `decisioni`: `inizio_unix_ns`, `fine_unix_ns`, `tipo` (`scatti`, `stretta`, `mista`), `esito` (`confermata`, `scartata`), `regola` (1).
- La regola modificata sta in `sessione.json`, campo `regola_contrazioni`; vale per quella notte. Assente: valori della tabella.
- Scrittura come per `prova_massimo`: solo se il file sul disco è quello letto, poi temporaneo e rinomina. Se è illeggibile la notte si apre, lo si dice e non si sovrascrive.

## Colonna "Contrazioni" dell'elenco (da approvare)

Proposta: quando apri una notte, o cambi decisioni, regola o prova, `decisioni.json` ricorda `da_rivedere`. L'elenco mostra "N da rivedere" o "N confermate" senza analizzare nulla; per le notti mai aperte "Da aprire".

## File

| File | Cosa |
|---|---|
| `app/src-tauri/src/contrazioni.rs` (nuovo), `lib.rs` | Regola, proposte, decisioni |
| `sessione.rs` | `regola_contrazioni` |
| `consultazione.rs`, `main.rs` | Voci, segni sui grafici, comandi, elenco |
| `app/ui/` | Box, righe, selezione, revisione |
| `app/src-tauri/tests/` | `contrazioni.rs` (nuovo), `consultazione.rs`, `ui.rs` |
| `app/README.md` | Regola, fonti, formato, limiti |

## Punti di test

| Criterio | Casi |
|---|---|
| Regola | Episodi sintetici con inizio, fine e tipo noti; 2 scatti; scatto troppo breve; pausa sotto e sopra 3 s; le due soglie |
| Difetti | Nessuna proposta dentro o a cavallo di difetti e buchi |
| Decisioni | Singole e a gruppi; scartate assenti dopo il cambio di regola; annulla; riapertura uguale |
| Persistenza | File cambiato da fuori, scrittura fallita, file rovinato; originali invariati |

Verifica: `cargo test --locked`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, CI verde.

## Fuori perimetro

Esportazione (EP-11), indici per notte. Ritorno: revert della PR; le versioni precedenti ignorano i dati nuovi.
