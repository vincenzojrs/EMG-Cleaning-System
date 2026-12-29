# App EMGPAP

App Tauri 2 in sviluppo. C'è una sola area, Consultazione: si importano i file del logger (l'app crea una cartella per sessione), si riapre una sessione, si guardano il segnale originale e quello normalizzato, si indica la prova di massima stretta, si confermano o scartano le contrazioni proposte, si scrivono note e si esporta un file ZIP per Sleep Guardian.

## Compilare e provare

Servono Rust 1.97 o successivo e, per il pacchetto, `cargo install tauri-cli --version "^2"`.

Da `app/src-tauri/`:

```sh
cargo test --locked                  # test
cargo run --locked                   # apre l'app
cargo tauri build --bundles app      # crea target/release/bundle/macos/EMGPAP.app
cargo run --example genera_notte -- <cartella>   # file sintetici per provare l'app
cargo test --release --locked otto_ore -- --ignored --nocapture   # tempi su 8 ore sintetiche
```

### Prova in Sleep Guardian

Solo in locale: non è nei controlli automatici. Serve un checkout di [Sleep Guardian](https://github.com/vincenzojrs/SleepGuardian) con Playwright e Chromium già installati (`npm ci && npx playwright install chromium`); si legge soltanto.

```sh
cargo run --example prova_completa -- <cartella vuota>    # da app/src-tauri/
node tools/prova_sleep_guardian.js <SleepGuardian> <la stessa cartella>    # dalla radice
python3 <SleepGuardian>/tools/validate_sensor.py <la stessa cartella>/senza_scarto.zip
```

La prima scrive tre pacchetti (senza shift, con +120 s, solo originale) e `attesi.json` da una notte sintetica. La seconda li collega a una notte PAP sintetica, nei due archivi di Sleep Guardian, confronta orari, pause, eventi, shift e reimportazioni, scrive ciò che si vede ed esce con 0 se tutto coincide; le schermate vanno in `schermate/`.

## Importazione

L'app si apre sull'elenco delle sessioni. "Importa file EMG..." (nell'elenco e nell'elenco vuoto) mostra la proposta già fatta, altrimenti apre la scelta dei file; "Torna all'elenco" non perde la proposta.

1. Si scelgono i CSV `EMGnnn.CSV` della microSD. L'app li apre in sola lettura.
2. Controlla la proposta. "Sta in" sposta un file intero in un'altra registrazione, in una nuova o in "Non importare". I file che il lettore rifiuta sono elencati con il motivo; gli altri proseguono. Due file con lo stesso nome (anche con maiuscole diverse) non si accettano.
3. L'ora vale per accensione e per il primo campione letto. "Scrivi l'ora" o "Correggi l'ora" la segnano come inserita a mano; resta finché l'accensione ha gli stessi file, e quando cade l'app avvisa di ricontrollarla. L'ora ricevuta dal logger viene da internet (`ora_ntp`) o, se l'accensione non ne ha, dal Mac (`ora_mac`): a video si legge quale. Confermarla senza cambiarla la lascia com'è. L'ora è quella del fuso del computer: se quella notte è esistita due volte l'app chiede quale. Rifiuta un'ora che non è esistita, che precede il 2000 o con cui la registrazione finirebbe dopo adesso. Con gli stessi limiti l'ora ricevuta non si propone: va scritta, e l'app lo dice.
4. "Crea sessioni": al primo uso si sceglie la cartella di lavoro, che viene ricordata (`preferenze.json` nella cartella di configurazione) e si cambia con "Cambia cartella". La prima sessione si apre, resta in "Sessione aperta" fino a "Chiudi sessione" e si vede con "Apri la notte".

"Crea sessioni" è fermo, con il motivo scritto, se manca un'ora, se due accensioni della stessa registrazione si sovrappongono o se una registrazione non ha campioni.

## Consultazione

1. L'elenco mostra le sessioni della cartella di lavoro, la più recente in alto, con inizio, durata, contrazioni ("3 da rivedere", "2 confermate" o "Da aprire", da ciò che è stato ricordato: l'elenco non analizza le notti; "-" se `decisioni.json` non si legge o la sessione non si apre) e normalizzazione ("% del massimo" o "Volte il riposo": dice solo se la prova è salvata, quindi "Non disponibile" si vede aprendo la notte). La durata si ricava dai primi e dagli ultimi 64 KB di ogni originale. Le cartelle nascoste ed estranee si ignorano; un `sessione.json` rovinato o di una versione più recente resta in elenco con il motivo, senza "Apri".
2. "Apri" ricalcola le impronte degli originali: se uno manca o è cambiato la sessione non si apre, e resta aperta quella di prima. "Apri" sulla notte già aperta e già mostrata la rivede com'era, bozze comprese: le impronte non si ricontrollano finché non la chiudi. L'unione dei file è quella scritta in `sessione.json`.
3. Si vede il segnale originale in mV e, sotto, quello normalizzato. Come si guardano è in "Zoom, cursore e durate".
4. Manca il segnale dove salta un indice `campione`, passano più di 15 ms o cambia l'accensione: la linea si interrompe e un avviso dice quanti tratti sono nel tratto visibile e quanto durano. Nelle viste lunghe ogni colonna di pixel mostra minimo e massimo, e un buco tutto dentro una colonna non si vede: c'è solo nell'avviso.
5. Gli orari sono nel fuso scritto nella sessione; se non è riconosciuto, in quello del computer. I triangoli sull'asse sono i marcatori del logger. Un marcatore fino a circa 80 secondi prima del primo campione o dopo l'ultimo (campioni persi) allarga la notte intera per mostrarlo, con l'ora calcolata; più lontano è un indice rovinato e non si vede.

Aprendo una notte l'app scrive al massimo `da_rivedere` in `decisioni.json`, se è cambiato; guardare non scrive altro.

## Zoom, cursore e durate

Gesti e tasti sono quelli di PolarPAP e Sleep Guardian e valgono uguali sui due grafici.

| Cosa | Regola |
|---|---|
| Durate | Notte intera, 1 ora, 10, 5 e 2 minuti, 30 e 10 secondi. Una durata più lunga della notte è spenta. Si centra sul punto, se si vede, altrimenti sul centro |
| Trascinare | Ingrandisce sul tratto scelto, minimo 10 secondi. Parte dopo 5 px: prima vale come clic |
| Maiusc e trascinare | Sposta la vista senza cambiare durata |
| Vista ingrandita | "Dalle ... alle ..." (con i secondi sotto i 10 minuti), "Indietro" e "Avanti" (80 per cento della vista), "Annulla zoom" (ultimi 50 ingrandimenti; gli spostamenti non contano) |
| Passaggio del mouse | Linea con ora e valore, su entrambi i grafici |
| Clic | Fissa il punto: ora e valore restano. "Annota" apre la nota a quell'ora. Con la nota aperta scrive invece l'ora nella nota |
| Doppio clic | Apre una nota in quel punto (non durante la prova di massimo; con una nota già aperta non la riapre né la azzera) |
| Esc | Libera il punto, poi torna alla notte intera. Non agisce nei campi né con un dialogo aperto |
| Frecce | Sinistra e destra spostano la vista. Non nei campi |
| Maiusc e frecce, Invio | Spostano il punto di 1/100 della vista (almeno 1 s); Invio sul grafico lo fissa, al centro se non c'è |
| Inizio, Fine | Sul grafico, portano il punto ai bordi |
| Nota aperta | Un clic, o Invio sul grafico, scrive l'inizio e svuota la fine; trascinare compila inizio e fine. A secondi interi |
| Prova di massimo aperta | Trascinare aggiunge un tratto; due clic o Invio restano |

- Il valore è quello del campione più vicino all'ora del cursore, non della riga disegnata: nelle viste sopra i 30 secondi una colonna riunisce più campioni. In un buco, e nel normalizzato anche nei difetti, è "non disponibile".
- Fino a 30 secondi nessun campione si unisce a un altro.
- Un clic sull'ora in tabella mostra 10 minuti e fissa il punto lì.
- Se il grafico non si ricarica resta la vista di prima e compare l'errore. Cambiando sessione si azzerano vista, punto e storia.
- Una notte più corta di 10 secondi si vede solo intera.

## La notte aperta

In alto: la data, i messaggi (note, decisioni o regola non leggibili, prova non usabile, nessun riposo), "Rivedi le N contrazioni", quante sono confermate e da rivedere, durata, numero dei difetti, segnale non usabile (i difetti sovrapposti contano una volta sola; conta anche i campioni persi, quindi pure le pause tra un'accensione e l'altra) e i dati della sessione (ora di inizio e sua origine, fuso, originali, cartella). Sotto, le box "Normalizzazione" (metodo, riposo, deriva, prova di massimo), "Regola delle contrazioni" e "Contrazioni, difetti, note e marcatori", chiuse all'apertura, con nel titolo il metodo, la regola in breve e il numero delle voci; poi i due grafici.

La tabella è una sola, in ordine di ora (alla stessa ora D, C, N, M), con i filtri Tutto, Contrazioni, Difetti, Note, Marcatori e Scartate ("Tutto" lascia fuori le scartate). Il clic sull'ora porta i grafici lì, a 10 minuti. Difetti (fasce grigie), note e marcatori stanno su entrambi i grafici; sulla fascia degli elettrodi staccati c'è il nome.

La scala dell'originale segue i campioni buoni in vista e il riposo: i difettosi escono dal bordo. Se in vista non c'è nessun campione buono, li comprende.

## Normalizzazione

Il segnale normalizzato ha lo stesso asse del tempo, gli stessi segni e lo stesso punto fissato dell'originale. Il metodo è sempre scritto nel titolo. Le regole (in `src/normalizza.rs`) sono provvisorie.

| Cosa | Regola |
|---|---|
| Valore corretto | `mv - riposo`; vuoto nei difetti e senza riposo, mai zero; i negativi restano |
| Volte il riposo (`x`) | corretto / unità. L'unità è la mediana dei corretti di tutta la notte (con un numero pari di valori, la più bassa delle due centrali), mai meno di 3 mV. 0 = riposo |
| % del massimo volontario | 100 * corretto / massimo |
| Massimo | la media più alta su 500 ms (50 campioni buoni di fila, senza buchi) dentro i tratti scelti |
| Tratto rifiutato | senza 500 ms buoni di fila, o con media massima non positiva; l'app scrive il motivo |

- Nella box "Normalizzazione", "Indica la prova" (o "Cambia i tratti"): su uno dei due grafici si trascina sul tratto, oppure un clic per l'inizio e uno per la fine, in qualsiasi ordine (da tastiera: Invio sul punto fissato). "Usa questi tratti" salva, "Annulla" lascia tutto com'era, salvare senza tratti toglie la prova. Finché non si salva il grafico normalizzato non cambia.
- Un tratto salvato che non ha più 500 ms buoni (soglie cambiate) si ignora; se nessuno vale il metodo torna "volte il riposo". La colonna "Normalizzazione" dell'elenco guarda solo se la prova è salvata.
- Senza riposo (nessun minuto con 30 s buoni) il grafico normalizzato è vuoto, ha per titolo "Non disponibile" e dice perché.

## Contrazioni

L'app propone i momenti in cui sembra che tu abbia stretto e decidi tu; si tengono i confermati. Non è una diagnosi. La regola è in `src/contrazioni.rs` ed è spiegata a video.

| Parametro | Valore di partenza | Da dove viene |
|---|---|---|
| Scatto | da 0,25 a 2 s | criteri di Lavigne 1996, da fonti secondarie |
| Serie di scatti | almeno 3 | idem |
| Stretta prolungata | oltre 2 s | idem |
| Mista | scatti e stretta nello stesso episodio | idem |
| Pausa nello stesso episodio | meno di 3 s | convenzione riportata dalle fonti, non verificata sull'originale |
| Soglia con prova di massimo | 10 % del massimo volontario | la più usata secondo uno studio del 2025 |
| Soglia senza prova | 3 volte il riposo | scelta dell'app: le fonti usano almeno 2 volte il segnale di fondo, qui con margine |
| Calo ignorato dentro uno scatto o una stretta | meno di 0,1 s (fisso) | scelta dell'app contro lo sfarfallio attorno alla soglia |

Fonti del piano di EP-10:

- Maeda e altri, J Prosthodont Res 64(1):90-97 (solo riassunto letto): scatti oltre 2 volte il fondo e da 0,25 s; prove al 5-20 % del massimo. https://www.jstage.jst.go.jp/article/jpr/64/1/64_90/_article/-char/en
- Criteri AASM riportati in fonti secondarie (solo estratti di ricerca): ampiezza almeno doppia del fondo, 0,25-2 s, 3 scatti o 1 oltre 2 s. https://pmc.ncbi.nlm.nih.gov/articles/PMC8397703
- Soglia al 10 % (solo estratto di ricerca): https://link.springer.com/doi/10.1007/s00784-025-06394-2

- Si guarda il segnale normalizzato, sopra la soglia del metodo in uso (stretta: oltre, non uguale). La durata di un tratto va dal primo campione sopra soglia a 10 ms dopo l'ultimo.
- Un tratto oltre il valore della stretta è una stretta; altrimenti, tra la durata minima e la massima, è uno scatto; il resto non conta, né allunga l'episodio.
- Un episodio non attraversa difetti, buchi o punti senza riposo: lì si chiude. Stretta sola, serie (almeno 3 scatti) o mista (almeno uno scatto e una stretta).
- "Regola delle contrazioni": i valori si cambiano e valgono per quella notte; le due soglie sono separate e si vede quella del metodo in uso. "Ricalcola le proposte" li salva.
- Una proposta che si sovrappone a una decisione (confermata o scartata) non compare: le confermate restano con il loro intervallo, le scartate non ricompaiono, anche cambiando regola o metodo. Se una proposta così ha almeno la durata minima di uno scatto (0,25 s) che nessuna decisione copre, l'app avvisa quante sono, nella box della tabella (e nel suo titolo) e dopo "Ricalcola le proposte"; quelle che coincidono con il già deciso non contano. "Annulla" toglie la decisione: torna da rivedere ciò che la regola di adesso propone.
- Nella revisione un doppio clic, l'Invio tenuto premuto o un clic entro mezzo secondo dal cambio di contrazione non decidono.
- Conferma e scarto dalla tabella, uno o a gruppi (tutte o per tipo), oppure con "Rivedi le N contrazioni": 30 secondi di segnale attorno (di più se l'episodio è lungo), poi la successiva da rivedere.
- Sui due grafici: riquadro tratteggiato con "C1?" se da rivedere, pieno con "C1" se confermata; le scartate non si disegnano.
- C1, C2... numerano in ordine di inizio tutte le righe, scartate comprese; il numero può cambiare quando cambiano le proposte.

## Difetti e riposo

I difetti e il riposo si ricalcolano a ogni apertura: la cartella di sessione e gli originali restano com'erano. Le soglie sono fisse (in `src/difetti.rs`) e provvisorie.

| Difetto | Regola |
|---|---|
| Elettrodi staccati | 2500 mV o più, allargato di 1 s prima e dopo, senza uscire dalla registrazione |
| Saturazione | 5 mV o meno, oppure 3000 mV o più |
| Salto isolato | un campione lontano più di 200 mV da entrambi i vicini, che tra loro differiscono meno di 50 mV; non dove è già staccato o saturo |
| Campioni persi | i buchi trovati alla lettura, anche la pausa di un riavvio; un indice saltato senza tempo perso dura 10 ms |

- Difetti dello stesso tipo sovrapposti o adiacenti si uniscono; tipi diversi possono sovrapporsi. Più salti uniti (per esempio due valori alternati) restano "Salto isolato", con la durata vera al posto di "un campione".
- Il riposo è il 10° percentile dei campioni buoni su 60 s, ogni secondo. Con meno di metà finestra (3000 campioni) vale il riposo valido più vicino; senza nessuna finestra valida (per esempio meno di 30 s buoni) non c'è.
- La tabella numera i difetti D1, D2... in ordine di inizio. Il riposo è una linea tratteggiata sull'originale.

## Le note

1. "Annota": l'ora di inizio è già quella del punto fissato sul grafico (senza punto, il centro della vista). Con il modulo aperto, un clic su un grafico scrive l'inizio e svuota la fine, trascinare compila inizio e fine; sui grafici si vede il tratto o l'istante scelto. Testo obbligatorio su una riga (al massimo 200 caratteri), ora di fine facoltativa: senza, la nota è su un istante.
2. Le ore si scrivono come `hh:mm:ss`, nel fuso della sessione, e devono cadere nella notte; la fine viene dopo l'inizio. Se un'ora c'è stata due volte (cambio d'ora, registrazione oltre 24 h) l'app chiede "La prima volta" o "La seconda volta". Un'ora saltata dal cambio d'ora si rifiuta. Modificando una nota, un'ora lasciata com'era non fa domande e resta quella al millisecondo: in una nota scritta da un altro programma le frazioni sotto il millisecondo si perdono e `segment` si svuota.
3. Sui grafici un intervallo è una fascia e un istante una linea tratteggiata, con il numero N1, N2... della tabella, in ordine di inizio. "Annota" sta accanto alle durate e il modulo sotto di loro.
4. "Rimuovi" chiede conferma.

Di tutta la cartella di sessione, l'app riscrive solo `annotations.csv`, `decisioni.json` e i campi `prova_massimo`, `regola_contrazioni` e `scarto_pap_ns` di `sessione.json`.

## Cartella di sessione (versione 1)

```
EMGPAP-2026-01-15T21-15-00.000Z-3fa91c/
  originali/EMG012.CSV ...   copie identiche
  sessione.json
  annotations.csv            start_unix_ns,type,end_unix_ns,value,quality,segment
  decisioni.json             {"versione":1,"decisioni":[]}
```

```json
{"versione":1,"app":"0.1.0","fuso":"Europe/Rome","inizio_unix_ns":"1768511700000000000",
 "originali":[{"nome":"EMG012.CSV","byte":123,"sha256":"..."}],
 "accensioni":[{"file":["EMG012.CSV","EMG013.CSV"],"causa":1,
                "inizio_unix_ns":"1768511700000000000","origine_ora":"mac"}]}
```

- Nel nome: l'inizio in UTC e i primi 6 caratteri di uno SHA-256. Si calcola sulle impronte degli originali, in ordine alfabetico e concatenate, seguite per ogni accensione (in ordine dei nomi dei file) da un a capo e `inizio_unix_ns,origine_ora`, con `null` se mancano. Correggere l'ora di una qualsiasi accensione crea quindi una cartella nuova.
- I nanosecondi sono testo. `inizio_unix_ns` della sessione è il primo tra quelli delle accensioni, elencate in ordine di inizio con quelle senza ora in fondo.
- `origine_ora` è `ntp` (da internet), `mac` o `mano`. Per un'accensione senza campioni ora e origine sono `null`; `causa` è `null` se manca l'evento di avvio.
- `file` è l'unione confermata: riaprendo la sessione non si ricalcola.
- `prova_massimo` è facoltativo e `versione` resta 1: `[{"inizio_unix_ns":"...","fine_unix_ns":"..."}]`, intervalli semiaperti, in ordine di inizio. Senza tratti il campo non c'è.
- Salvando la prova si riscrive solo quel campo: gli altri, anche sconosciuti, restano e il file si riordina in ordine alfabetico; in un campo sconosciuto, numeri decimali o interi molto lunghi possono essere riscritti con meno cifre. Si scrive solo se `sessione.json` è ancora quello letto, con file temporaneo e rinomina. Un `prova_massimo` illeggibile non impedisce di aprire: l'app lo dice, usa "volte il riposo" e non lo sovrascrive.
- `regola_contrazioni` è facoltativo e `versione` resta 1: `{"scatto_minimo_s":0.25,"scatto_massimo_s":2.0,"scatti_minimi":3,"stretta_oltre_s":2.0,"pausa_massima_s":3.0,"soglia_riposo":3.0,"soglia_massimo":10.0}`. Con i valori di partenza il campo non c'è. Si scrive come `prova_massimo`; se non si legge (o ha valori non validi) la notte si apre con i valori di partenza, l'app lo dice e non lo sovrascrive.
- `scarto_pap_ns` è facoltativo e `versione` resta 1: i nanosecondi, come testo con segno, da sommare ai tempi esportati, multipli di un secondo, al massimo 24 ore. Senza shift il campo non c'è. Si scrive come `prova_massimo`; se non si legge la notte si apre, l'app lo dice, non lo sovrascrive e non esporta.
- `decisioni.json` resta `versione` 1:

```json
{"versione":1,"da_rivedere":2,
 "decisioni":[{"inizio_unix_ns":"1768511700000000000","fine_unix_ns":"1768511704000000000",
               "tipo":"stretta","esito":"confermata","regola":1}]}
```

- `tipo` è `scatti`, `stretta` o `mista`; `esito` è `confermata` o `scartata`; `regola` è la versione della regola (1). Intervalli semiaperti. `da_rivedere` serve solo all'elenco. I campi sconosciuti restano.
- Si scrive solo se il file è ancora quello letto, con file temporaneo e rinomina. Se non si legge (anche per una fine che non viene dopo l'inizio, o viene da una versione più recente) la notte si apre, le proposte si vedono ma non si decidono, l'app lo dice e il file non si tocca.
- I marcatori restano negli originali, non si copiano in `annotations.csv`.
- Chi riscrive `sessione.json` deve conservare i campi che non conosce.
- La cartella si scrive accanto a quella finale con un nome nascosto e poi si rinomina. Ogni copia si confronta con l'impronta presa alla scelta, prima e dopo la scrittura.
- Se una cartella con lo stesso nome c'è già non si tocca. L'app confronta solo `originali` e `accensioni` di `sessione.json` (fuso, versione e campi sconosciuti non contano) e, se coincidono, ricalcola le impronte dei file in `originali/`: dice "c'era già" solo se ci sono tutti e identici.
- Se con più sessioni una fallisce, quelle complete restano e l'app dice quali sono.

## Esportazione per Sleep Guardian

"Esporta", accanto al titolo della notte, scrive un solo file ZIP nel formato di scambio dei sensori di Sleep Guardian (ADR 0004). Nella finestra si sceglie che cosa aggiungere al segnale originale (normalizzato; contrazioni, difetti e note), si vedono conteggi, contrazioni ancora da rivedere, shift, nome del file e cartella (`Documenti/SleepGuardian`; "Cambia..." vale fino alla chiusura dell'app). La scrittura ha un avanzamento e si annulla; alla fine "Mostra nella cartella".

| Nel pacchetto | Contenuto |
|---|---|
| `manifest.json` | `format` `sleep-guardian-sensor`, `version` 1, `id` (il nome della cartella di sessione: reimportando, la registrazione si aggiorna), `source` EMGPAP e versione, `time_zone`, `applied_shift_ns`, canali ed eventi con impronte SHA-256 |
| `originale_NNN.bin` | Canale `originale`: `int16` little-endian, mV, 100 Hz, tutti i campioni, senza `valid_range` |
| `normalizzato_NNN.bin` | Canale `normalizzato`, a scelta: `float32`, unità `x` o `%`, il nome dice il metodo; NaN dove il segnale corretto manca, mai zero. Senza riposo stimato non si include |
| `events.csv` | A scelta: `start_unix_ns,type,end_unix_ns,value`, con `difetto`, `contrazione` (solo confermate), `marcatore` e `nota` |

- Un file per tratto. Un tratto nuovo a ogni buco (pausa oltre 15 ms, accensione, campioni persi) e a ogni ritardo di oltre 15 ms rispetto a `inizio + i * 10 ms`; un anticipo (il recupero dopo un ritardo, un orologio veloce) non ne apre.
- Un tratto non comincia nel file prima dell'ultimo campione nominale del precedente: se serve l'inizio si sposta in avanti. Gli eventi tengono l'ora vera.
- Se l'ora di un campione nel file andrebbe avanti di oltre 1 secondo sulla vera, l'esportazione si ferma: i campioni sono più fitti di 100 al secondo.
- Se due accensioni hanno campioni nello stesso intervallo, la finestra lo dice all'apertura e non si esporta.
- In `value` le virgole diventano `;` (il decimale del picco di una contrazione ha il punto), le virgolette apici, gli a capo spazi e il carattere di sostituzione (U+FFFD) `?`. `annotations.csv` non cambia.
- "Shift" (box nella notte aperta): l'orologio del PAP avanti vuol dire `+`, e tutti i tempi di canali ed eventi si spostano in avanti. Al massimo 24 ore.
- Il nome è `AAAA-MM-GG_HHMMSS_EMG_export.zip`, con l'ora locale dell'inizio spostata; se esiste, `_2`, `_3`: non si sovrascrive mai. Si scrive un file temporaneo nella stessa cartella e poi prende il nome: annullando o con un errore non resta nulla a metà. Sui dischi senza collegamenti fisici (exFAT, rete) tra il controllo del nome e la rinomina un altro programma potrebbe creare lo stesso file.
- Se `annotations.csv` o `decisioni.json` non si leggono, con contrazioni, difetti e note non si esporta; senza sì.
- Se il fuso della sessione non è riconosciuto nel manifest va quello del computer, e la finestra lo dice.
- Importazione provata con la versione in sviluppo di Sleep Guardian (commit `4b4e23e`) e la notte sintetica di "Prova in Sleep Guardian": inizio, fine, pausa ed eventi coincidono; con +120 s tutto si sposta una volta sola; reimportando resta una registrazione, e ciò che il nuovo file non contiene sparisce. Là gli eventi mostrano ora, tipo e durata ma non `value`, quindi il testo delle note non si vede: vedi la [guida](../docs/guida.md#che-cosa-si-vede-là).

## `annotations.csv`

Intestazione `start_unix_ns,type,end_unix_ns,value,quality,segment`; una nota dell'app è così:

```
1768500000000000000,manual,1768500060000000000,"Mi sono svegliato, poi acqua",manual,
```

| Colonna | Valore nelle note |
|---|---|
| `start_unix_ns`, `end_unix_ns` | Nanosecondi; fine vuota per un istante, intervallo semiaperto |
| `type` | `manual`, come in PolarPAP: è l'unico valore che l'app scrive |
| `value` | Il testo, sempre tra virgolette, con le virgolette raddoppiate |
| `quality` | `manual` |
| `segment` | Vuoto |

- L'app mostra e modifica solo le righe con `type` e `quality` uguali a `manual`. Le altre restano com'erano; riscrivendo il file le righe si mettono in ordine di inizio e finiscono tutte con LF.
- Se il file manca non ci sono note. Se non si legge (intestazione diversa, riga senza sei campi, ora non numerica, virgolette aperte) la sessione si apre lo stesso, le note non si modificano e il file non si tocca.
- Prima di scrivere si controlla che il file sia ancora quello letto; poi si scrive un file temporaneo e si rinomina. Se non riesce, il modulo resta compilato.
- Verso Sleep Guardian: l'ADR 0004 non legge un campo con una virgola dentro. Qui il testo resta intatto; lo adatta l'esportazione.

## Limiti

- Provata solo con dati sintetici.
- Le contrazioni sono proposte, non misure: i valori della letteratura sono per EMG da laboratorio con polisonnografia, non per l'inviluppo di questo sensore. "Volte il riposo" (0 = riposo, 1 = mediana del segnale corretto) non è il "segnale di fondo" delle fonti. L'articolo originale del 1996 non è stato letto.
- La colonna "Contrazioni" dice quante erano da rivedere all'ultima apertura o modifica.
- Chiudendo l'app prima di "Crea sessioni" la proposta si perde; i file sulla microSD no.
- Non si cancellano né si rinominano sessioni; per guardare il segnale non si scrivono a mano le ore di un intervallo.
- Per passare una nota dalla prima alla seconda volta della stessa ora va rimossa e ricreata. Di un'ora esistita più di due volte (oltre 48 h) si scelgono solo le prime due.
- Note troppo vicine sul grafico: si scrive il numero della prima; in tabella ci sono tutte.
- Trascinando gli orari di una nota dentro un'ora esistita due volte, l'app chiede quale al salvataggio.
- I gesti, la finestra "Esporta" e il box "Shift" non hanno test automatici del comportamento.
- Le note vanno su una sessione per volta e non si annulla una rimozione.
- La normalizzazione non è provata su strette massime vere. I valori possono superare il 100 % se i tratti scelti non sono i più forti.
- Sulla notte intera un difetto più stretto di una colonna di pixel non interrompe la linea del normalizzato.
- Con gli elettrodi staccati per tutta la vista la scala è quella del distacco (circa 2750 mV).
- Le soglie dei difetti non sono state provate su strette massime vere.
- Un distacco parziale sotto 2500 mV passa per segnale buono.
- Una contrazione tonica più lunga di circa 50 s può alzare il riposo.
- Con molti difetti la tabella è lunga (ha i filtri ma non le pagine) e sulla notte intera le fasce si addensano.
- "Note non leggibili" si vede aprendo la notte, non in elenco.
- Con più di 64 KB di righe illeggibili in testa o in coda a un originale la durata in elenco può essere sbagliata.
- La chiusura forzata durante la creazione può lasciare nella cartella di lavoro una cartella nascosta `.EMGPAP-....tmp`, che si può eliminare.
- I file scelti stanno in memoria fino alla creazione.
- Chiudendo l'app mentre scrive il pacchetto può restare nella cartella scelta un file nascosto `.…_EMG_export.….tmp`, che si può eliminare.
- Windows viene solo compilato nei controlli automatici: non è stato provato.
- Il pacchetto per Mac è firmato solo in locale (ad hoc), non notarizzato. Richiede macOS 14 o successivo.
- Icona provvisoria.
- Non è per diagnosi.

## File copiati da Sleep Guardian

`ui/tokens.css`, `ui/componenti.css` e `ui/fonts/` sono copie identiche di `app/tokens.css`, `app/componenti.css` e `app/fonts/` di [vincenzojrs/SleepGuardian](https://github.com/vincenzojrs/SleepGuardian), commit `27859372336c950d39d480a377660dba29b76ac8` (SG-68). Non si modificano qui: si cambiano là e si ricopiano. Il carattere ha la sua licenza in `ui/fonts/OFL.txt`.

## Codice adattato da PolarPAP

Da [vincenzojrs/ECG-Polar-Recording-System](https://github.com/vincenzojrs/ECG-Polar-Recording-System), commit `00271a6`: la riduzione a minimo e massimo per colonna (`Grid::curve`), `ticks` e `hms` di `app/src-tauri/src/view.rs` sono in `src/consultazione.rs`; `paint`, `timeAt` e il ridisegno per larghezza e tema di `app/ui/consultazione.js` sono in `ui/consultazione.js`. Dal commit `486d3e4`: il lettore di `app/src-tauri/src/csv.rs` è in `src/csv.rs`; la scrittura atomica e la riga di annotazione di `session.rs`, le righe conservate di `night.rs` e la gestione delle note di `library.rs` sono in `src/annotazioni.rs`. Qui si possono modificare.
