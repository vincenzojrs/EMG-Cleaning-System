# EP-21: segnaposti automatici con tipo, senza pad - piano di implementazione

> **Per gli agenti:** si segue il "Ciclo di una PR" di `AGENTS.md`, con `tdd` e `ponytail`.

Piano approvato dal proprietario il 2026-12-30. Parte da [EP-18](2026-12-30-ep-18-touchpad.md) e usa il
motore di [EP-16](2026-12-29-ep-16-attivita.md). Sostituisce EP-20, che si ferma.

## Contesto

In parole semplici: oggi i segnaposti dipendono da un pad che si regola a mano. Una prova del
proprietario su una notte vera (fuori dal repository) ha mostrato che non serve regolare nulla: una regola
larga e fissa isola da sola i candidati, e la scrematura si fa in Sleep Guardian, dove i falsi positivi
costano poco.

Che cosa ha mostrato la prova:
- Il rumore fa punte alte ma brevissime; molte attivazioni sono basse e durano secondi. Conta la durata
  più dell'intensità: una soglia alta perde gran parte degli episodi.
- Ai minimi del pad (5 mV, 50 ms) i candidati di una notte sono pochi abbastanza da rivederli tutti.
- Lisciatura e doppia soglia non trovano nulla in più: resta il motore di EP-16.
- Distinguere gli episodi "a raffica" non regge: quasi ogni episodio lungo ha molte piccole salite.

Decisioni del proprietario: EP-20 si ferma e il pad sparisce; tre tipi solo per durata; il tipo va
nella colonna `type` di `events.csv`, perché in Sleep Guardian il testo dell'evento non si vede (solo nome
del tipo e durata); "Wi-Fi acceso" è un difetto a tutti gli effetti; qualche cancellato di EP-18 può
ricomparire; nessuna compatibilità all'indietro del formato.

## Approcci considerati

1. **Regola larga fissa e tipo dalla durata** - scelto: nessun lavoro ogni mattina, tipi leggibili.
2. Pad di EP-20 già compilati: resta un passaggio manuale con conferma, e più interfaccia.
3. Gruppi trovati dai dati: con pochi episodi per notte cambiano da una notte all'altra.

## Comportamento

- **Regola fissa**: un segnaposto è un tratto con almeno 5 mV sopra il riposo, lungo almeno 50 ms dopo
  la fusione delle pause sotto 1 s. Sono i minimi di oggi del pad: `attivita::trova` non cambia logica.
- **Tipo**: `punta` sotto 0,25 s, `breve` da 0,25 a 2 s compresi, `lunga` oltre 2 s.
- **Forza**: somma dei mV sopra il riposo nei campioni sopra soglia, in mV per secondi.
- **Wi-Fi acceso**: il tratto prima di `wifi_spento` diventa zona grigia e non produce segnaposti. Senza
  `wifi_spento` non si esclude nulla. "Wi-Fi acceso" è un difetto contato ed esportato come `difetto`.
- **Grafico**: restano riposo, fasce e zone grigie; la linea di soglia è fissa a riposo + 5 mV.
- **Dati della notte**: "Segnaposti: 12 (3 punte, 5 brevi, 4 lunghe)".
- **Tabella**: il dettaglio diventa "lunga, +38 mV, forza 60"; filtro per tipo. Ordine per ora, come oggi.
- **Cancella e Ripristina** sul singolo segnaposto restano come sono.
- Alcuni segnaposti cancellati con EP-18 possono ricomparire, perché con la regola più larga lo stesso
  episodio è più lungo e il tratto cancellato può coprirne meno di metà.
- **Esportazione**: `type` = `punta`, `breve` o `lunga` al posto di `attivita`, testo "3.4 s; +38 mV;
  forza 60". In Sleep Guardian il testo non si vede. `difetto`, `marcatore` e `nota` non cambiano.
- Via: pad, cursori, punti del pad, regolazione per notte e regolazione ricordata.

## Formato salvato (cambia, approvato)

- `sessione.json`, campo `attivita`: `{"regola":1,"cancellati":[...]}`. `soglia_mv` e `durata_ms` dei
  file già scritti si ignorano e spariscono alla prima scrittura; i cancellati restano validi.
- `preferenze.json`, campo `attivita`: non si legge né si scrive più; resta dov'è.
- Scritture come oggi (`sessione::scrivi_attivita`, niente sovrascrittura se il file è cambiato).

## File (in `app/`)

| File | Cosa |
|---|---|
| `src-tauri/src/attivita.rs` | costanti della regola; `Attivita` prende `forza`; `Tipo` e `tipo(durata_ms)` |
| `src-tauri/src/difetti.rs` | zona grigia prima di `wifi_spento`, accanto a quella di `segnale_perso` |
| `src-tauri/src/sessione.rs`, `cartella.rs` | via `Regolazione`, `regolazione`, `ricorda_regolazione`; formato qui sopra |
| `src-tauri/src/consultazione.rs`, `main.rs` | via `punti_pad`, `muovi`, `salva_regolazione`; tipo e forza in `riga_segnaposto`, `eventi`, `Dati` |
| `ui/pad.js` | rimosso |
| `ui/index.html`, `consultazione.js`, `revisione.js`, `style.css` | via la scheda del pad; conteggi e filtro per tipo |
| `examples/prova_completa.rs`, `README.md`, `../tools/prova_sleep_guardian.js` | adeguati al tipo e al testo nuovi |

## Test (prima il test che fallisce, solo segnali sintetici)

- Tipo: 240 ms `punta`, 250 ms e 2,00 s `breve`, 2,01 s `lunga`.
- Forza: gradino di +20 mV per 1 s = 20; i campioni sotto soglia dentro una pausa non contano.
- Regola fissa: +5 mV per 50 ms trovato, +4 mV o 40 ms no.
- Wi-Fi: nulla prima di `wifi_spento`; notte senza `wifi_spento` trovata per intero.
- Formato: file di EP-18 riletto con i suoi cancellati; scrittura nuova senza soglia e durata.
- Esportazione: `type` `punta`, `breve` e `lunga`, testo con forza e senza tipo; riga `difetto`
  "Wi-Fi acceso".
- Interfaccia: nessun pad, conteggi per tipo presenti.
- Tempi: apertura di 8 ore senza peggiorare (il test `ignored` di EP-16).

I test del pad e della regolazione si tolgono con le funzioni; la PR li elenca. Nessun altro si allenta.

## Passi

1. Issue "[EP-21] Segnaposti automatici con tipo"; ramo `feat/ep-21-automatico` da `origin/main` in un
   worktree; piano in `docs/superpowers/plans/`.
2. Subagente Sonnet (`tdd`, `ponytail`): prima Rust, poi interfaccia.
3. Revisione indipendente con Opus (`ponytail-review`) sul commit finale, massimo tre giri.
4. Push e PR. Il merge è del proprietario.

## Verifica

`cargo test --locked`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`node --check` sui file di `ui/`, CI verde, prova nell'app con la notte sintetica. Resta del proprietario
la prova sulla notte vera.

## Fuori perimetro

- Cali periodici verso il basso visti nel segnale: sembrano del logger e non creano segnaposti. Da
  indagare a parte.
- Un classificatore addestrato sulle decisioni prese in Sleep Guardian.
- Guida e prova guidata (EP-19).

Ritorno: revert della PR. Attenzione: le notti in cui dopo EP-21 si è cancellato o ripristinato un segnaposto hanno il campo `attivita` nel formato nuovo, che la versione di EP-18 non legge: lì la notte si apre, ma segnaposti ed eventi non si possono modificare né esportare finché il campo non si toglie a mano. Nessun dato si perde.
