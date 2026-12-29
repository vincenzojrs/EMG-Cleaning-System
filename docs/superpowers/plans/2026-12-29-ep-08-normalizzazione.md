# EP-08: normalizzazione - piano di implementazione

> **Per gli agenti:** si segue il "Ciclo di una PR" di `AGENTS.md`, con `tdd` e `ponytail`.

Issue #8. Specifica: [piano](2026-12-29-emgpap.md), sezioni 3 e 5; wireframe `#cons-notte`, `#rev-massimo`.

In parole semplici: sotto il grafico originale compare il segnale normalizzato, in percentuale della stretta massima oppure in "volte il riposo". Il file originale resta com'è.

## Regole approvate dal proprietario

| Cosa | Regola |
|---|---|
| Valore corretto | `mv - riposo` (`difetti::corretti`); vuoto nei difetti e senza riposo, mai zero; i negativi restano |
| "Volte il riposo" | corretto / unità. Unità: mediana dei corretti di tutta la notte, mai meno di 3 mV. 0 = riposo |
| "% del massimo volontario" | 100 * corretto / massimo |
| Massimo | la media più alta su 500 ms (50 campioni buoni consecutivi, stesso tratto senza buchi) dentro i tratti scelti |
| Tratto rifiutato | senza 500 ms buoni consecutivi, o con media massima non positiva; l'app scrive il motivo |
| Prova salvata | in `sessione.json`, campo `prova_massimo`: `[{"inizio_unix_ns":"...","fine_unix_ns":"..."}]`; `versione` resta 1 |

## Comportamento

- Due grafici con lo stesso asse del tempo, in Consultazione e in Revisione. Sopra il secondo il metodo è sempre scritto: "Segnale normalizzato - metodo: volte il riposo" oppure "... % del massimo volontario". Assi con "x" o "%".
- Il secondo grafico segue ampiezze, spostamenti, punto scelto, marcatori e buchi del primo.
- Senza riposo (meno di 30 s buoni) il secondo grafico è vuoto e spiega perché.
- Revisione, "Indica la prova" (o "Cambia i tratti"): un clic sul grafico originale per l'inizio e uno per la fine (da tastiera: Invio sul punto scelto), in qualsiasi ordine; uno o più tratti P1, P2... disegnati tratteggiati, in tabella con Inizio, Fine, "Togli". "Usa questi tratti" salva, "Annulla" lascia tutto com'era. Salvare senza tratti toglie la prova.
- Elenco di Consultazione: colonna "Normalizzazione" (dalla presenza di `prova_massimo`).
- Se un tratto salvato non ha più 500 ms buoni (soglie cambiate) si ignora; se nessuno vale, il metodo torna "volte il riposo".

## Protezione di `sessione.json`

- Si riscrive solo il campo `prova_massimo`; gli altri campi, anche sconosciuti, restano.
- Prima di scrivere si controlla che il file sia quello letto; poi file temporaneo e rinomina, come in `annotazioni.rs`. Se fallisce il file resta com'era e i tratti scelti restano a schermo.
- Un `prova_massimo` illeggibile non impedisce di aprire la sessione: si mostra il motivo, si usa "volte il riposo" e il campo non si sovrascrive.
- Gli originali non si toccano.

## File

| File | Cosa |
|---|---|
| `app/src-tauri/src/normalizza.rs` (nuovo), `lib.rs` | Unità, massimo, valori normalizzati |
| `sessione.rs` | Lettura e scrittura di `prova_massimo` |
| `consultazione.rs`, `main.rs` | Secondo grafico, tratti della prova, colonna in elenco |
| `app/ui/` | Secondo grafico, scelta dei tratti |
| `app/src-tauri/tests/` | `normalizza.rs` (nuovo), `consultazione.rs`, `sessione.rs`, `ui.rs` |
| `app/README.md`, `docs/design/wireframe/README.md` | Regole, limiti, scelte di EP-08 |

## Punti di test

| Criterio | Casi |
|---|---|
| Calcoli | Valori noti nei due metodi; unità al minimo di 3 mV; picco isolato che non diventa il massimo; difetti e notte senza riposo vuoti |
| Scelta dei tratti | Un tratto e più tratti; tratto troppo corto, difettoso, fuori dalla notte; salvataggio vuoto |
| Persistenza | Riapertura uguale; campi sconosciuti conservati; file cambiato da fuori o scrittura fallita; campo rovinato |
| Originali e identità | Impronte uguali; reimportando la stessa notte risulta ancora "già presente" |

Verifica: `cargo test --locked`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, CI verde.

## Limiti e fuori perimetro

Regole provvisorie, non provate su strette massime vere. Contrazioni (EP-10) ed esportazione (EP-11) fuori perimetro. Ritorno: revert della PR; il campo `prova_massimo` è ignorato dalle versioni precedenti.
