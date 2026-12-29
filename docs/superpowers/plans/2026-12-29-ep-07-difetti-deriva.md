# EP-07: difetti del segnale e deriva - piano di implementazione

> **Per gli agenti:** si segue il "Ciclo di una PR" di `AGENTS.md`, con `tdd` e `ponytail`. I passi hanno la casella `- [ ]`.

Issue #7. Specifica: [piano](2026-12-29-emgpap.md), sezione 3; wireframe `#revisione`.

In parole semplici: l'app segna i tratti non affidabili, stima il livello di riposo che si sposta lentamente e lo toglie dai calcoli. Il file originale resta com'è.

**Architettura:** un modulo nuovo di sole funzioni (`difetti.rs`), calcolato all'apertura della sessione. La Revisione disegna difetti e riposo. Nessun file nuovo nella sessione.

**Tecnica:** Rust e JavaScript già in uso, nessuna dipendenza nuova.

## Vincoli

- Soglie fisse, costanti in testa a `difetti.rs`, non modificabili dall'app.
- Nessuna lisciatura. I buchi restano buchi.
- Formato di sessione invariato: i difetti si ricalcolano a ogni apertura.
- Solo dati sintetici; testi in italiano, trattino `-`, niente emoji; colori solo da `tokens.css`.

## Regole approvate dal proprietario

| Cosa | Regola |
|---|---|
| Elettrodi staccati | `mv >= 2500`, allargato di 1 s prima e dopo |
| Saturazione | `mv <= 5` oppure `mv >= 3000` |
| Salto isolato | un campione lontano più di 200 mV da entrambi i vicini, che tra loro differiscono meno di 50 mV |
| Campioni persi | i buchi già trovati alla lettura |
| Riposo | 10° percentile su 60 s dei soli campioni buoni; con meno di metà finestra vale il riposo valido più vicino |

## Dettagli fissati qui (da approvare)

- Finestra centrata, ricalcolata ogni 1 s. "Metà" = meno di 3000 campioni buoni. Percentile = elemento `(n - 1) * 10 / 100` dei valori ordinati, come in `tools/riepilogo_segnale.py`.
- Senza nessuna finestra valida (per esempio meno di 30 s di segnale buono) il riposo manca: niente linea e niente valori corretti.
- Il salto si cerca solo dentro un tratto senza buchi e non su campioni già staccati o saturi.
- Tipi diversi possono sovrapporsi (saturo dentro staccati); lo stesso tipo sovrapposto o adiacente si unisce.
- "Campioni persi" comprende anche la pausa di un riavvio; un indice saltato senza tempo perso dura 10 ms.
- La finestra va per tempo, anche a cavallo di un riavvio.

## Da controllare nella revisione

1. Stretta forte tra 1700 e 2499 mV: non è un difetto ed entra nei calcoli.
2. Sessione tutta staccata: si apre, mostra il difetto, nessun riposo, nessun errore.
3. Vista di 10 s tutta dentro un distacco: la scala comprende anche la linea del riposo.
4. Sessione più corta di 30 s: si apre senza riposo.
5. Otto ore: l'apertura non diventa sensibilmente più lenta.

## File

| File | Cosa |
|---|---|
| `app/src-tauri/src/difetti.rs` (nuovo), `lib.rs` | Difetti, riposo, valori corretti |
| `app/src-tauri/tests/difetti.rs` (nuovo) | Test del modulo |
| `consultazione.rs`, `main.rs` | Calcolo all'apertura, tabella, dati del grafico |
| `app/src-tauri/tests/consultazione.rs` | Test di tabella e grafico |
| `app/ui/index.html`, `revisione.js`, `consultazione.js` | Tabella "Difetti", fasce e linea |
| `app/README.md`, `docs/design/wireframe/README.md` | Regole, limiti, linea del riposo non presente nel wireframe |

## Compito 1: trovare i difetti

**Produce:**

```rust
pub struct Punto { pub ms: i64, pub mv: i16, pub tratto: u32 } // spostato da consultazione.rs
pub enum Tipo { Staccati, Saturazione, Salto, Persi }
pub struct Difetto { pub tipo: Tipo, pub da_ms: i64, pub a_ms: i64 } // semiaperto
pub fn trova(punti: &[Punto], buchi: &[(i64, i64)]) -> Vec<Difetto> // in ordine di inizio
```

- [ ] Test che falliscono, uno per comportamento: `staccati_da_2500_con_un_secondo_di_margine`, `una_stretta_a_2499_non_e_un_difetto`, `saturazione_ai_limiti` (5, 6, 2999, 3000), `un_salto_isolato` (201 sì, 200 no, vicini a 50 no, due campioni no, a cavallo di un buco no), `un_campione_staccato_non_e_anche_un_salto`, `i_buchi_sono_campioni_persi` (anche di durata zero), `lo_stesso_tipo_si_unisce`.
- [ ] `cargo test --locked --test difetti`: falliscono.
- [ ] Implementare `trova`.
- [ ] Test verdi e commit `feat: difetti del segnale (EP-07)`.

## Compito 2: riposo e valori corretti

**Consuma:** `Punto`, `Difetto`.
**Produce:**

```rust
pub struct Riposo { /* un valore ogni secondo dal primo campione */ }
pub fn riposo(punti: &[Punto], difetti: &[Difetto]) -> Riposo
impl Riposo { pub fn a(&self, ms: i64) -> Option<i16> }
/// Per ogni punto `mv - riposo`; `None` se difettoso o senza riposo. Lo usa EP-08.
pub fn corretti(punti: &[Punto], difetti: &[Difetto], riposo: &Riposo) -> Vec<Option<i16>>
```

- [ ] Test che falliscono: `il_riposo_segue_la_deriva` (rampa lenta: corretti a riposo entro 5 mV da 0), `una_stretta_di_20_secondi_non_alza_il_riposo`, `i_difetti_non_entrano_nel_riposo` (distacco di 10 minuti: stesso valore prima e durante), `meno_di_meta_finestra_usa_il_piu_vicino`, `senza_finestre_valide_il_riposo_manca`, `i_corretti_sono_vuoti_nei_difetti`.
- [ ] Verificare che falliscano.
- [ ] Implementare con un istogramma dei valori buoni (6-2499 mV) che scorre con la finestra: ordinare ogni finestra sarebbe troppo lento su una notte.
- [ ] Test verdi e commit `feat: riposo e deriva (EP-07)`.

## Compito 3: la sessione aperta

**Consuma:** tutto quanto sopra.
**Produce:**

```rust
pub struct RigaDifetto { pub n: String, pub tipo: String, pub inizio: String, pub durata: String, pub inizio_ms: i64 }
pub fn difetti(&self) -> Result<Vec<RigaDifetto>, String>  // Consultazione, comando `difetti`
// Grafico: pub difetti: Vec<Segno> (quelli in vista, "D1"...), pub riposo: Vec<[f64; 2]>,
// pub scala_riposo: Vec<i32> (scala allargata al riposo)
```

`tipo`: "Elettrodi staccati", "Saturazione", "Salto isolato", "Campioni persi". `durata`: "un campione" per il salto, "meno di 1 s" sotto il secondo, altrimenti `importazione::durata`. `riposo`: punti `[ms, mv]`, al massimo quanti le colonne; la scala lo comprende solo in Revisione.

- [ ] Test che falliscono in `tests/consultazione.rs`: `la_tabella_dei_difetti_ha_tipo_ora_e_durata`, `il_grafico_porta_i_difetti_in_vista_e_il_riposo`, `la_scala_comprende_il_riposo`, `una_sessione_tutta_staccata_si_apre`, `i_difetti_non_toccano_i_file` (impronte uguali prima e dopo).
- [ ] Verificare che falliscano.
- [ ] Implementare: calcolo una volta in `Notte::new`.
- [ ] `cargo test --locked`: tutto verde, anche `otto_ore_in_consultazione` (annotare il tempo prima e dopo). Commit `feat: difetti e riposo nella sessione aperta (EP-07)`.

## Compito 4: Revisione

- [ ] `index.html` e `revisione.js`: riquadro "Difetti" sopra "Note", colonne N., Difetto, Inizio, Durata; clic sul numero chiama `vistaGrafico.vai(inizio_ms)`; senza difetti "Non ci sono difetti.".
- [ ] `consultazione.js`, solo in Revisione: fasce grigie numerate (almeno 2 px), linea tratteggiata del riposo, spiegazione scritta di entrambe ed elenco dei difetti in vista nell'`aria-label`. In Consultazione il grafico non cambia.
- [ ] `cargo test --locked --test ui`: verde.
- [ ] Prova a mano con `cargo run --example genera_notte -- <cartella>`, nei due temi.
- [ ] README aggiornati e commit `feat: difetti in Revisione (EP-07)`.

## Consegna

PR `Closes #7` con comandi, esiti, limiti, rischio, come tornare indietro, modelli e skill. Revisore indipendente con `ponytail-review` sul commit finale, massimo tre cicli. Il merge è del proprietario.

## Limiti

- Soglie provvisorie: nessun dato vero con strette massime.
- Un distacco parziale sotto 2500 mV passa per segnale buono.
- Una contrazione tonica più lunga di circa 50 s può alzare il riposo.

## Fuori perimetro

Normalizzazione (EP-08), contrazioni (EP-10), lettura di `ora_ntp` (ticket a parte).
