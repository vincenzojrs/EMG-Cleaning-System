# Guida d'uso: dalla microSD a Sleep Guardian

EMGPAP prende i file che il logger scrive sulla microSD, ti fa controllare la notte e prepara un file ZIP da collegare in Sleep Guardian, accanto ai dati del PAP. Non è per diagnosi.

Per avere l'app vedi [Compilare e provare](../app/README.md#compilare-e-provare). Le regole complete (difetti, segnaposti, formati) sono in [app/README.md](../app/README.md).

## 1. Importare

1. Inserisci la microSD e premi "Importa file EMG...".
2. Scegli i file `EMGnnn.CSV` della notte. L'app li legge soltanto: gli originali non si modificano.
3. In "Controlla la proposta" guarda come sono stati riuniti. Con "Sta in" sposti un file in un'altra registrazione, in una nuova o in "Non importare".
4. Se manca l'ora premi "Scrivi l'ora"; se è sbagliata "Correggi l'ora". Poi "Conferma l'ora".
5. Premi "Crea sessioni". La prima volta scegli la cartella di lavoro, che si cambia con "Cambia cartella".
6. Premi "Apri la notte". In seguito la ritrovi nell'elenco, con "Apri".

## 2. Guardare

- In alto ci sono durata, avvenimenti (e quanti sono rilevati) e segnale non usabile. Sotto, il grafico del segnale in mV.
- Nel navigatore in basso "+" e "-" cambiano il tratto, il riquadro blu si trascina, "<" e ">" vanno all'avvenimento prima e dopo, "Notte intera" torna a tutto. Puoi anche trascinare sul grafico per ingrandire, con Maiusc per spostarti.
- Un clic fissa il punto e mostra ora e valore; Esc lo libera e poi torna alla notte intera.
- Le zone rigate (sospetto) e grigie (assente) sono i difetti trovati in automatico. "Marcatore", sopra il grafico, è una pressione del pulsante del logger.

## 3. Rilevati

L'app segna da sola i tratti di attività: punte, brevi e lunghe. Quelli che non servono si eliminano, dal menu di destra o dal box "Avvenimenti della notte", e si possono recuperare. Gli altri vengono esportati.

## 4. Note

1. Fai doppio clic sul grafico, oppure fissa un punto e premi "Annota", in basso, o il tasto A.
2. Scrivi l'ora di inizio, l'ora di fine se serve e il testo, poi "Salva" o Invio.
3. Dalla tabella e dal menu di destra le correggi con la matita e le togli con la croce. Per 5 secondi puoi ripensarci con "Ripristina".

## 5. Shift temporale

Se l'orologio del PAP è avanti o indietro, apri la box "Shift temporale" e scrivi verso, ore, minuti e secondi. "+" vuol dire PAP avanti: gli orari esportati si spostano in avanti. I grafici di EMGPAP restano com'erano.

Correggi l'orario in un posto solo: se lo fai qui, in Sleep Guardian non spostarlo di nuovo.

## 6. Esportare

1. Premi "Esporta".
2. Con una nota scritta e non salvata l'app prima chiede se scartarla. Poi scegli se aggiungere "Note e avvenimenti" e "Medie mobili" (solo se la media è accesa sul grafico). Il segnale originale c'è sempre.
3. Controlla shift, nome del file e cartella (`Documenti/SleepGuardian`, oppure "Cambia...").
4. Premi "Esporta", poi "Mostra nella cartella". Se non riesce puoi cambiare cartella con "Cambia..." e premere "Riprova": le scelte restano.

## 7. Collegare in Sleep Guardian

1. Importa prima i dati del PAP di quella notte ("Importa dati PAP"): senza, il sensore non si può collegare.
2. Premi "Aggiungi altri dati", poi "Dati di un sensore (CSV, ZIP o file)", e scegli lo ZIP senza aprirlo.
3. In "Collega i dati di un sensore" controlla orari, scarto e notte. Con lo shift di EMGPAP si legge, per esempio, "scarto di 120 s già applicato" e il campo "Scarto da sommare in secondi" resta a 0.
4. Premi "Collega 2 canali" (o "Collega 1 canale").
5. In "Notti" apri la notte. I grafici sono nel gruppo "Sensori"; l'elenco di eventi e pause è nella scheda "Regolazioni", sotto "Sensori". Premendo una voce i grafici vanno lì.

Se cambi note, avvenimenti o shift, esporta di nuovo e collega il nuovo file: la registrazione si aggiorna, senza doppioni. Ciò che non includi nel nuovo file sparisce anche da Sleep Guardian.

L'ora di inizio è diversa. Si corregge solo importando di nuovo i file: nasce un'altra sessione, senza le note e gli avvenimenti eliminati della precedente, e Sleep Guardian la tiene come seconda registrazione. Togli la vecchia con "Nascondi", nella scheda "Regolazioni" sotto "Sensori". Se basta spostare tutti gli orari della stessa quantità, usa invece lo "Shift temporale".

### Che cosa si vede là

| Cosa | In Sleep Guardian |
|---|---|
| Nomi degli eventi | `punta`, `breve`, `lunga`, `difetto`, `nota` (in minuscolo) e "Marcatore" |
| Testo | Non si vede: né il testo delle note, né il tipo di difetto, né il dettaglio del segnaposto |
| Durata | Nell'elenco e passando sul grafico, per esempio "nota · 20 s" |
| Sui grafici | Una linea tratteggiata all'inizio, con lo stesso simbolo per tutti; l'intervallo non è colorato |
| Buchi | Righe oblique ("Nessun dato") e, in elenco, "pausa di ..." |

Per leggere il testo delle note riapri la sessione in EMGPAP.

## Problemi comuni

| Problema | Che cosa fare |
|---|---|
| "Crea sessioni" è spento | Sopra il pulsante c'è il motivo: di solito manca un'ora o due accensioni si sovrappongono |
| Un file è in "File non letti" | Accanto c'è il motivo; gli altri proseguono |
| La sessione non si apre | Un file in `originali/` manca o è cambiato: ricopia in `originali/` quel file dalla microSD. Importarlo di nuovo non ripara la sessione |
| "Esporta" è fermo per gli eventi | Note o avvenimenti eliminati non si leggono: togli la spunta a "Note e avvenimenti" |
| In Sleep Guardian "Nessuna notte si sovrappone" | Manca la notte PAP, oppure l'ora della sessione o lo shift sono sbagliati. Se correggi l'ora reimportando e la vecchia registrazione era già collegata, toglila con "Nascondi" |

## Limiti

- Provato solo con dati sintetici.
- Il collegamento è stato provato con la versione in sviluppo di Sleep Guardian (commit `4b4e23e`), in Chromium; non con la v1.
- I rilevati non sono misure.
- Windows è solo compilato, non provato.
- Gli altri limiti sono in [app/README.md](../app/README.md#limiti).
