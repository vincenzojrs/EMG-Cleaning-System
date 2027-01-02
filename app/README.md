# App EMGPAP

App Tauri 2 in sviluppo. C'è una sola area, Consultazione: si importano i file del logger (l'app crea una cartella per sessione), si riapre una sessione, si guarda il segnale, l'attività si trova da sola e riceve un tipo, si eliminano i segnaposti che non servono, si scrivono note e si esporta un file ZIP per Sleep Guardian.

## Compilare e provare

Servono Rust 1.97 o successivo e, per il pacchetto, `cargo install tauri-cli --version "^2"`.

Da `app/src-tauri/`:

```sh
cargo test --locked                  # test
node --test ../ui-tests/*.test.js    # componenti comuni, gesti e schermate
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

1. L'elenco mostra le sessioni della cartella di lavoro, la più recente in alto, con inizio e durata. La durata si ricava dai primi e dagli ultimi 64 KB di ogni originale. Le cartelle nascoste ed estranee si ignorano; un `sessione.json` rovinato o di una versione più recente resta in elenco con il motivo, senza "Apri".
2. "Apri" ricalcola le impronte degli originali: se uno manca o è cambiato la sessione non si apre, e resta aperta quella di prima. "Apri" sulla notte già aperta e già mostrata la rivede com'era, bozze comprese: le impronte non si ricontrollano finché non la chiudi. L'unione dei file è quella scritta in `sessione.json`.
3. Si vede il segnale in mV. Come si guardano è in "Zoom e cursore".
4. Manca il segnale dove salta un indice `campione`, passano più di 15 ms o cambia l'accensione: la linea si interrompe e un avviso dice quanti tratti sono nel tratto visibile e quanto durano. Nelle viste lunghe ogni colonna di pixel mostra minimo e massimo, e un buco tutto dentro una colonna non si vede: c'è solo nell'avviso.
5. Gli orari sono nel fuso scritto nella sessione; se non è riconosciuto, in quello del computer. La scritta "Marcatore" sopra il grafico è un marcatore del logger. Un marcatore fino a circa 80 secondi prima del primo campione o dopo l'ultimo (campioni persi) allarga la notte intera per mostrarlo, con l'ora calcolata; più lontano è un indice rovinato e non si vede.

Aprire e guardare una notte non scrive nulla.

## Sensore

La matita accanto al titolo del grafico, "Segnale (mV, 100 Hz)", rinomina il sensore: testo libero (una riga, al massimo 60 caratteri), con i nomi già usati nella cartella di lavoro come suggerimento; le unità restano fuori dal campo. Invio o la spunta salvano, Esc o la croce annullano. Il titolo diventa "<nome> (mV, 100 Hz)" e il campo ne prende il posto: nulla si sposta. Diventa il nome del canale in Sleep Guardian (vuoto resta "EMG massetere") e parte del nome dello ZIP. Uso consigliato con più sensori: un logger con la sua SD per sensore, etichettati uguali, e una scheda importata alla volta.

## Media mobile

Sopra il grafico: la casella "Media mobile" (spenta all'apertura) e l'ampiezza da 1 a 60 secondi, partendo da 10. È la media dei mV in una finestra centrata, calcolata in Rust sui soli campioni buoni: non attraversa i buchi e si ferma sui difetti. La curva è nel blu dell'app (`--accento`); l'originale passa in grigio chiaro sotto.

## Zoom e cursore

Gesti e tasti del grafico sono quelli di PolarPAP e Sleep Guardian.

| Cosa | Regola |
|---|---|
| Navigatore | Pannello su una riga, in sovraimpressione a 48 px dal fondo, solo mentre il grafico è a schermo: da sinistra "Annota", gli strumenti e la notte in piccolo con il riquadro blu del tratto mostrato. Il riquadro si trascina, dai bordi si ingrandisce; un clic fuori centra lì la vista |
| "+" e "-" | Dimezzano e raddoppiano il tratto, attorno al punto fissato se si vede, altrimenti al centro |
| "<" e ">" | Voce precedente e successiva in tutta la notte (segnaposti del filtro non eliminati, note, marcatori), senza cambiare la durata |
| "Notte intera" | Torna a tutta la notte |
| Trascinare | Ingrandisce sul tratto scelto, minimo 10 secondi. Parte dopo 5 px: prima vale come clic |
| Maiusc e trascinare | Sposta la vista senza cambiare durata |
| Passaggio del mouse | Linea con ora, mV e "+N mV sopra il riposo" |
| Clic | Fissa il punto: ora e valore restano. Con la nota aperta scrive invece l'ora nella nota |
| "Annota" (nel navigatore) o il tasto A | Apre una nota sul punto fissato; senza punto il pulsante è spento |
| Doppio clic | Apre una nota in quel punto (con una nota già aperta non la riapre né la azzera) |
| Esc | Libera il punto, poi torna alla notte intera. Non agisce nei campi né con un dialogo aperto |
| Frecce | Sinistra e destra spostano la vista. Non nei campi |
| Maiusc e frecce, Invio | Spostano il punto di 1/100 della vista (almeno 1 s); Invio sul grafico lo fissa, al centro se non c'è |
| Inizio, Fine | Sul grafico, portano il punto ai bordi |
| Nota aperta | Un clic, o Invio sul grafico, scrive l'inizio e svuota la fine; trascinare compila inizio e fine. A secondi interi |

- Il valore è quello del campione più vicino all'ora del cursore, non della riga disegnata: nelle viste sopra i 30 secondi una colonna riunisce più campioni. In un buco è "non disponibile"; nei difetti e senza riposo mancano i mV sopra il riposo.
- Fino a 30 secondi nessun campione si unisce a un altro.
- Un clic su una riga, in colonna o in tabella, fissa lì il punto e non cambia la durata. Dalla tabella, se la voce non si vede, la vista scorre fin lì; la pagina resta dov'è, e in colonna scorre solo l'elenco fino alla riga scelta. Di una voce iniziata prima del tratto visibile la colonna porta il punto al bordo.
- Se il grafico non si ricarica resta la vista di prima e compare l'errore. Cambiando sessione si azzerano vista e punto.
- Una notte più corta di 10 secondi si vede solo intera.

## La notte aperta

La disposizione è quella comune con PolarPAP. Dall'alto:

1. La testata della notte: "Elenco", il titolo ("Notte tra il 15 e il 16 gennaio 2026" se è iniziata dalle 18:00 alle 04:59, altrimenti il giorno), "Mostra nella cartella", "Esporta" e, in piccolo, numero dei difetti, ora di inizio e sua origine, fuso, file originali e cartella (sotto 1000 px chiusi in "Dettagli"). Se le note non si leggono, lo dice lì.
2. Avvisi, solo se c'è un problema (nessun riposo, segnaposti eliminati non leggibili).
3. Tre box: Durata, Avvenimenti (quanti in elenco, e quanti rilevati) e Segnale non usabile (i difetti sovrapposti contano una volta sola; conta anche i campioni persi, quindi pure le pause tra un'accensione e l'altra). Sotto il totale, quanti tratti senza campioni ci sono in tutta la notte.
4. "Shift temporale", chiuso all'apertura, con il valore e la freccia a destra. Da aperto, gli orari di inizio e fine "Originale" e "Con lo shift".
5. Il riquadro del segnale e, da 1000 px in su, il menu di destra, largo 320 px. Sotto i 1000 px il menu non c'è, la legenda sta in una riga sopra il grafico e al posto del menu vale la tabella.
6. Il box "Avvenimenti della notte", chiuso all'apertura, con quanti avvenimenti sono in elenco e quanti eliminati, e la freccia a destra.

In basso sta il navigatore, descritto in "Zoom e cursore".

Gli avvenimenti sono di quattro famiglie: Rilevati (i segnaposti), Tuoi (note e marcatori), Sospetto (saturazione, salto isolato, Wi-Fi acceso) e Assente (elettrodi staccati, interruzioni).

Sul grafico: il segnale, il riposo (tratteggiato) e la soglia (riposo più 5 mV, nel colore del testo con un alone). I Rilevati sono le barrette in alto (entro circa 8 px il mouse ne legge tipo e durata, un clic le prende e quella del punto fissato è contornata). I Tuoi hanno un triangolo e una scritta nella riga sotto (il testo della nota, o "Marcatore"), con una linea su un istante e una fascia chiara su un intervallo; le scritte che si toccherebbero diventano un numero, con l'elenco al passaggio del mouse, e ingrandendo si separano. Sospetto è rigato e Assente grigio pieno: il mouse ne legge il motivo. La scala segue i campioni buoni in vista, il riposo e la soglia: i difettosi escono dal bordo. Se in vista non c'è nessun campione buono, li comprende.

Il menu di destra ha in cima "Riepilogo avvenimenti", quanti avvenimenti di ogni famiglia sono nel tratto visibile, e sotto "Nel tratto visibile": i segnaposti (senza il limite di 500 della tabella), anche gli eliminati, le note e i marcatori. Il filtro Tutte, Lunghe, Brevi, Punte vale per i soli segnaposti e parte da "Lunghe"; sotto si legge quanti altri segnaposti del tratto, fuori dal filtro, andranno comunque in export. Accanto al titolo si contano gli avvenimenti in elenco e gli eliminati. Ogni riga ha l'ora e il testo della nota, o il tipo. Con Tab si entra in una sola riga. Un segnaposto ha la croce che lo elimina: la riga resta barrata e la freccia circolare lo recupera. Una nota ha la matita e la croce; i marcatori non hanno pulsanti. Un clic su una riga e le frecce su e giù spostano solo il punto, così l'elenco non cambia mentre lo si scorre. Fissare il punto su un segnaposto ne sceglie la riga.

La tabella è in ordine di ora (alla stessa ora segnaposti, note, marcatori, difetti), con i filtri Tutto, Rilevati, Tuoi, Sospetto, Assente ed Eliminati ("Tutto" lascia fuori gli eliminati); con "Rilevati" c'è anche il tipo (Tutti, Lunghe, Brevi, Punte), lo stesso filtro del menu. Colonne: Inizio, Fine, Avvenimento, Dettaglio (per un segnaposto "2,3 s, +38 mV, forza 60") e i tasti tondi: matita e croce per le note, croce o freccia circolare per i segnaposti. Tutta la riga si clicca e fissa il punto. Mostra al massimo 500 righe e sotto dice "Altri N: restringi con i filtri". Sotto 1000 px, senza menu, un segnaposto si elimina da qui.

## Segnaposti

Un segnaposto è un tratto in cui il segnale sta almeno 5 mV sopra il riposo per almeno 50 ms, contati dopo aver unito le pause sotto 1 s. La regola è larga e fissa: si scarta in Sleep Guardian ciò che non serve. Non è una diagnosi. Il motore è in `src/attivita.rs`.

| Cosa | Regola |
|---|---|
| Riposo | la mediana dei campioni buoni su 60 s centrati, ogni secondo; riparte a ogni accensione e a ogni `wifi_spento`. Servono almeno 5 s buoni |
| Episodio | pause sotto 1 s restano dentro; un buco, un difetto o un punto senza riposo lo chiude |
| Tipo | dalla sola durata: `punta` sotto 0,25 s, `breve` da 0,25 a 2 s compresi, `lunga` oltre 2 s |
| Forza | la somma dei mV sopra il riposo nei campioni sopra soglia, in mV per secondi (un gradino di +20 mV per 1 s vale 20) |
| Eliminare | La croce in tabella, o la croce della sua riga nel menu di destra. Il segnaposto resta fuori se almeno metà della sua durata cade in un tratto eliminato. "Recupera" (in tabella anche nel filtro "Eliminati", nel menu con la freccia circolare) riporta solo il segnaposto scelto |

## Difetti

I difetti si ricalcolano a ogni apertura: la cartella di sessione e gli originali restano com'erano. Le soglie sono fisse (in `src/difetti.rs`) e provvisorie. Si vedono sul grafico come zone Sospetto o Assente, nella tabella e nel totale "Segnale non usabile".

| Difetto | Regola |
|---|---|
| Elettrodi staccati | 2500 mV o più, oppure da `segnale_perso` a `segnale_ok` (senza, fino alla fine dell'accensione); allargato di 1 s prima e dopo, senza uscire dalla registrazione |
| Saturazione | 5 mV o meno, oppure 3000 mV o più |
| Salto isolato | un campione lontano più di 200 mV da entrambi i vicini, che tra loro differiscono meno di 50 mV; non dove è già staccato o saturo |
| Campioni persi | i buchi trovati alla lettura, anche la pausa di un riavvio; un indice saltato senza tempo perso dura 10 ms |
| Wi-Fi acceso | di ogni accensione, dall'inizio al primo `wifi_spento`; senza l'evento, o se cade oltre i campioni letti, non si esclude nulla |

Difetti dello stesso tipo sovrapposti o adiacenti si uniscono; tipi diversi possono sovrapporsi.

## Le note

1. Doppio clic sul grafico, "Annota" o il tasto A: si apre una finestrella a sinistra del cursore (a destra se non c'è posto), con l'ora di inizio del punto. Le scelte rapide ("Testo rapido": Artefatto, Picco, Nota e Risveglio) scrivono la parola nel testo. Invio salva; Esc chiude, chiedendo prima se si è scritto qualcosa. Con la finestrella aperta, un clic sul grafico scrive l'inizio e svuota la fine, trascinare compila inizio e fine; sul grafico si vede il tratto o l'istante scelto. Testo obbligatorio su una riga (al massimo 200 caratteri), ora di fine facoltativa: senza, la nota è su un istante.
2. Le ore si scrivono come `hh:mm:ss`, nel fuso della sessione, e devono cadere nella notte; la fine viene dopo l'inizio. Se un'ora c'è stata due volte (cambio d'ora, registrazione oltre 24 h) l'app chiede "La prima volta" o "La seconda volta". Un'ora saltata dal cambio d'ora si rifiuta. Modificando una nota, un'ora lasciata com'era non fa domande e resta quella al millisecondo: in una nota scritta da un altro programma le frazioni sotto il millisecondo si perdono e `segment` si svuota.
3. Le note si modificano con la matita, nel menu o in tabella. I nomi dei loro pulsanti, letti da un lettore di schermo, le numerano N1, N2... in ordine di inizio; sul grafico si legge il testo.
4. La croce, nel menu o in tabella, non chiede conferma: la riga resta barrata per 5 secondi con "Ripristina", poi la nota va via. "Apri" un'altra sessione, "Chiudi sessione" ed "Esporta" rimuovono subito; se la rimozione non riesce il comando non parte e l'errore compare in cima; ci va anche quando il box o il menu da cui si è partiti non si vedono più. L'errore comincia con "La nota non è stata eliminata". Uscendo dall'app prima dei 5 secondi la nota resta. Con un testo non salvato, la croce sulla nota che si sta modificando, "Esporta", "Chiudi sessione" e l'apertura di un'altra sessione prima chiedono se scartarlo; "Continua a scrivere" torna alla nota, anche dall'elenco.

Di tutta la cartella di sessione, l'app riscrive solo `annotations.csv` e i campi `attivita`, `scarto_pap_ns` e `sensore` di `sessione.json`.

## Cartella di sessione (versione 1)

```
EMGPAP-2026-01-15T21-15-00.000Z-3fa91c/
  originali/EMG012.CSV ...   copie identiche
  sessione.json
  annotations.csv            start_unix_ns,type,end_unix_ns,value,quality,segment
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
- `attivita` è facoltativo e `versione` resta 1: `{"regola":1,"cancellati":[{"inizio_unix_ns":"...","fine_unix_ns":"..."}]}`. Senza il campo non ci sono cancellati. `soglia_mv` e `durata_ms` scritti da EP-18 si ignorano e spariscono alla prima scrittura; con una `regola` diversa da 1 il campo vale come illeggibile. `attivita` in `preferenze.json` non si legge più. Salvando si riscrive solo quel campo: gli altri, anche sconosciuti, restano e il file si riordina in ordine alfabetico; in un campo sconosciuto, numeri decimali o interi molto lunghi possono essere riscritti con meno cifre. Si scrive solo se `sessione.json` è ancora quello letto, con file temporaneo e rinomina. Se non si legge, la notte si apre, l'app lo dice e non lo sovrascrive.
- `scarto_pap_ns` è facoltativo e `versione` resta 1: i nanosecondi, come testo con segno, da sommare ai tempi esportati, multipli di un secondo, al massimo 24 ore. Senza shift il campo non c'è. Si scrive come `attivita`; se non si legge la notte si apre, l'app lo dice, non lo sovrascrive e non esporta.
- `sensore` è facoltativo e `versione` resta 1: il nome del sensore come testo. Vuoto, il campo non c'è. Si scrive come `attivita`; se non si legge la notte si apre, l'app lo dice, non lo sovrascrive e non esporta.
- `decisioni.json`, `prova_massimo` e `regola_contrazioni` delle versioni precedenti si ignorano e non si cancellano.
- I marcatori restano negli originali, non si copiano in `annotations.csv`.
- Chi riscrive `sessione.json` deve conservare i campi che non conosce.
- La cartella si scrive accanto a quella finale con un nome nascosto e poi si rinomina. Ogni copia si confronta con l'impronta presa alla scelta, prima e dopo la scrittura.
- Se una cartella con lo stesso nome c'è già non si tocca. L'app confronta solo `originali` e `accensioni` di `sessione.json` (fuso, versione e campi sconosciuti non contano) e, se coincidono, ricalcola le impronte dei file in `originali/`: dice "c'era già" solo se ci sono tutti e identici.
- Se con più sessioni una fallisce, quelle complete restano e l'app dice quali sono.

## Esportazione per Sleep Guardian

Nel riquadro del titolo "Mostra nella cartella" mostra nel Finder la cartella della sessione. Accanto, "Esporta" scrive un solo file ZIP nel formato di scambio dei sensori di Sleep Guardian (ADR 0004). Nella finestra si sceglie che cosa aggiungere al segnale originale ("Note e avvenimenti", cioè note, rilevati, marcatori e difetti; le medie mobili, se accese sul grafico), si vedono conteggi, shift, nome del file e cartella (`Documenti/SleepGuardian`; "Cambia..." vale fino alla chiusura dell'app). La scrittura ha un avanzamento e si annulla; alla fine "Mostra nella cartella". Se non riesce si può cambiare cartella e premere "Riprova" con le stesse scelte.

| Nel pacchetto | Contenuto |
|---|---|
| `manifest.json` | `format` `sleep-guardian-sensor`, `version` 1, `id` (il nome della cartella di sessione: reimportando, la registrazione si aggiorna), `source` EMGPAP e versione, `time_zone`, `applied_shift_ns`, canali ed eventi con impronte SHA-256 |
| `originale_NNN.bin` | Canale `originale`: `int16` little-endian, mV, 100 Hz, tutti i campioni, senza `valid_range` |
| `media_NNN.bin` | A scelta ("Medie mobili"): secondo canale `media`, `float32` little-endian, mV, 100 Hz, con l'ampiezza del grafico. Nei difetti non ha campioni: un file per ogni tratto buono |
| `events.csv` | A scelta: `start_unix_ns,type,end_unix_ns,value`, con i segnaposti non cancellati (`type` è `punta`, `breve` o `lunga`, `value` come "3.4 s; +38 mV; forza 60"), `marcatore`, `nota` e `difetto` (compreso "Wi-Fi acceso"). Il tipo sta in `type` perché Sleep Guardian mostra il tipo e la durata, non il testo |

- Un file per tratto. Un tratto nuovo a ogni buco (pausa oltre 15 ms, accensione, campioni persi) e a ogni ritardo di oltre 15 ms rispetto a `inizio + i * 10 ms`; un anticipo (il recupero dopo un ritardo, un orologio veloce) non ne apre.
- Un tratto non comincia nel file prima dell'ultimo campione nominale del precedente: se serve l'inizio si sposta in avanti. Gli eventi tengono l'ora vera.
- Se l'ora di un campione nel file andrebbe avanti di oltre 1 secondo sulla vera, l'esportazione si ferma: i campioni sono più fitti di 100 al secondo.
- Se due accensioni hanno campioni nello stesso intervallo, la finestra lo dice all'apertura e non si esporta.
- In `value` le virgole diventano `;` (i decimali di un segnaposto hanno il punto), le virgolette apici, gli a capo spazi e il carattere di sostituzione (U+FFFD) `?`. `annotations.csv` non cambia.
- "Shift temporale" (box nella notte aperta): l'orologio del PAP avanti vuol dire `+`, e tutti i tempi di canali ed eventi si spostano in avanti. Al massimo 24 ore.
- Il nome è `AAAA-MM-GG_HHMMSS_EMG_export.zip`, o `..._EMG_<sensore>_export.zip` (lettere e cifre del nome, il resto diventa `-`, al massimo 40 caratteri), con l'ora locale dell'inizio spostata; se esiste, `_2`, `_3`: non si sovrascrive mai. Si scrive un file temporaneo nella stessa cartella e poi prende il nome: annullando o con un errore non resta nulla a metà. Sui dischi senza collegamenti fisici (exFAT, rete) tra il controllo del nome e la rinomina un altro programma potrebbe creare lo stesso file.
- Se `annotations.csv` o il campo `attivita` non si leggono, con "Note e avvenimenti" non si esporta; senza sì.
- Se il fuso della sessione non è riconosciuto nel manifest va quello del computer, e la finestra lo dice.
- Prima di EP-18, importazione provata con la versione in sviluppo di Sleep Guardian (commit `4b4e23e`) e la notte sintetica di "Prova in Sleep Guardian": inizio, fine, pausa ed eventi coincidono; con +120 s tutto si sposta una volta sola; reimportando resta una registrazione, e ciò che il nuovo file non contiene sparisce. Là gli eventi mostrano ora, tipo e durata ma non `value`, quindi il testo delle note non si vede: vedi la [guida](../docs/guida.md#che-cosa-si-vede-là).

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
- Prima di scrivere si controlla che il file sia ancora quello letto; poi si scrive un file temporaneo e si rinomina. Se non riesce, la finestrella resta compilata.
- Verso Sleep Guardian: l'ADR 0004 non legge un campo con una virgola dentro. Qui il testo resta intatto; lo adatta l'esportazione.

## Limiti

- Provata solo con dati sintetici.
- I segnaposti non sono misure né diagnosi: regola, tipi e forza non sono stati verificati su questo sensore. La durata mostrata ha un decimale: 2,04 s si legge "2 s" ed è `lunga`.
- Chiudendo l'app prima di "Crea sessioni" la proposta si perde; i file sulla microSD no.
- Non si cancellano né si rinominano sessioni; per guardare il segnale non si scrivono a mano le ore di un intervallo.
- Per passare una nota dalla prima alla seconda volta della stessa ora va rimossa e ricreata. Di un'ora esistita più di due volte (oltre 48 h) si scelgono solo le prime due.
- Trascinando gli orari di una nota dentro un'ora esistita due volte, l'app chiede quale al salvataggio.
- Della finestra "Esporta", dei gesti, del menu, della tabella e delle rimozioni si provano i casi di `ui-tests/`, in un DOM finto; del box "Shift temporale" solo il valore che non vale.
- Sotto 1000 px, senza colonna, un segnaposto si elimina solo dalla tabella, che si ferma a 500 righe per filtro.
- Le note vanno su una sessione per volta e, passati i 5 secondi, una rimozione non si annulla.
- Con gli elettrodi staccati per tutta la vista la scala è quella del distacco (circa 2750 mV).
- Le soglie dei difetti non sono state provate su strette massime vere.
- Un distacco parziale sotto 2500 mV passa per segnale buono.
- Una stretta più lunga di circa 30 s può alzare il riposo.
- L'importazione dei pacchetti con gli eventi `punta`, `breve` e `lunga` in Sleep Guardian non è stata riprovata.
- "Note non leggibili" si vede aprendo la notte, non in elenco.
- Con più di 64 KB di righe illeggibili in testa o in coda a un originale la durata in elenco può essere sbagliata.
- La chiusura forzata durante la creazione può lasciare nella cartella di lavoro una cartella nascosta `.EMGPAP-....tmp`, che si può eliminare.
- I file scelti stanno in memoria fino alla creazione.
- Chiudendo l'app mentre scrive il pacchetto può restare nella cartella scelta un file nascosto `.…_EMG_export.….tmp`, che si può eliminare.
- Windows viene solo compilato nei controlli automatici: non è stato provato.
- Il pacchetto per Mac è firmato solo in locale (ad hoc), non notarizzato. Richiede macOS 14 o successivo.
- Icona provvisoria.
- Non è per diagnosi.

## File comuni da Sleep Guardian

`ui/tokens.css`, `ui/componenti.css`, `ui/fonts/`, `gesti.js`, `avvenimenti`, `navigatore`, `annota` ed `etichette` (in `ui/`), con i loro test in `ui-tests/`, e la skill `.agents/skills/modifica-interfaccia/SKILL.md` nella radice della repository, sono copie identiche degli originali di [vincenzojrs/SleepGuardian](https://github.com/vincenzojrs/SleepGuardian), comuni a Sleep Guardian, PolarPAP ed EMGPAP. Il commit di origine e le impronte sono in `ui-tests/design.json` e `ui-tests/design.test.js` fallisce se una copia è stata modificata. Non si modificano qui: si cambiano là e si ricopiano con `node tools/design.js copia <cartella ui>` di quella repository. Il carattere ha la sua licenza in `ui/fonts/OFL.txt`. Il collegamento con l'app è in `ui/consultazione.js` e `ui/revisione.js`; gli aggiustamenti stanno solo in `ui/style.css`.

## Codice adattato da PolarPAP

Da [vincenzojrs/ECG-Polar-Recording-System](https://github.com/vincenzojrs/ECG-Polar-Recording-System), commit `00271a6`: la riduzione a minimo e massimo per colonna (`Grid::curve`), `ticks` e `hms` di `app/src-tauri/src/view.rs` sono in `src/consultazione.rs`; `paint`, `timeAt` e il ridisegno per larghezza e tema di `app/ui/consultazione.js` sono in `ui/consultazione.js`. Dal commit `486d3e4`: il lettore di `app/src-tauri/src/csv.rs` è in `src/csv.rs`; la scrittura atomica e la riga di annotazione di `session.rs`, le righe conservate di `night.rs` e la gestione delle note di `library.rs` sono in `src/annotazioni.rs`. Qui si possono modificare.
