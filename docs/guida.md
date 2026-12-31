# Guida d'uso: dalla microSD a Sleep Guardian

EMGPAP prende i file che il logger scrive sulla microSD, ti fa controllare la notte e prepara un file ZIP da collegare in Sleep Guardian, accanto ai dati del PAP. Non è per diagnosi.

Per avere l'app vedi [Compilare e provare](../app/README.md#compilare-e-provare). Le regole complete (difetti, normalizzazione, contrazioni, formati) sono in [app/README.md](../app/README.md).

## 1. Importare

1. Inserisci la microSD e premi "Importa file EMG...".
2. Scegli i file `EMGnnn.CSV` della notte. L'app li legge soltanto: gli originali non si modificano.
3. In "Controlla la proposta" guarda come sono stati riuniti. Con "Sta in" sposti un file in un'altra registrazione, in una nuova o in "Non importare".
4. Se manca l'ora premi "Scrivi l'ora"; se è sbagliata "Correggi l'ora". Poi "Conferma l'ora".
5. Premi "Crea sessioni". La prima volta scegli la cartella di lavoro, che si cambia con "Cambia cartella".
6. Premi "Apri la notte". In seguito la ritrovi nell'elenco, con "Apri".

## 2. Guardare

- In alto ci sono durata, contrazioni, difetti e segnale non usabile. Sotto, il segnale originale e quello normalizzato.
- Nel navigatore in basso "+" e "-" cambiano il tratto, il riquadro blu si trascina, "<" e ">" vanno alla voce prima e dopo, "Notte intera" torna a tutto. Puoi anche trascinare sul grafico per ingrandire, con Maiusc per spostarti.
- Un clic fissa il punto e mostra ora e valore; Esc lo libera e poi torna alla notte intera.
- Le fasce grigie D1, D2... sono i difetti trovati in automatico. "Marcatore", sopra il grafico, è una pressione del pulsante del logger.

## 3. Prova di massima stretta

Serve per leggere il segnale in "% del massimo volontario". Senza, è in "volte il riposo".

1. Prima di dormire stringi forte qualche volta, premendo il pulsante del logger per ritrovare il punto.
2. Apri la box "Normalizzazione" e premi "Indica la prova".
3. Su un grafico trascina sul tratto in cui hai stretto (puoi sceglierne più di uno).
4. Premi "Usa questi tratti".

## 4. Contrazioni

L'app propone, tu decidi. Solo le confermate vengono esportate.

- "Rivedi le N contrazioni" le mostra una alla volta: "Conferma" o "Scarta", con "Precedente" e "Successiva" per muoverti.
- Nella box "Contrazioni, difetti, note e marcatori" puoi decidere anche dalla tabella, una per volta o con "Conferma selezionate" e "Scarta selezionate". "Annulla" toglie una decisione.
- Nella box "Regola delle contrazioni" puoi cambiare i valori e premere "Ricalcola le proposte".

## 5. Note

1. Fai doppio clic sul grafico, oppure fissa un punto e premi "Annota", in basso, o il tasto A.
2. Scrivi l'ora di inizio, l'ora di fine se serve e il testo, poi "Salva" o Invio.
3. Dalla tabella le correggi con "Modifica" o le togli con "Rimuovi".

## 6. Shift temporale

Se l'orologio del PAP è avanti o indietro, apri la box "Shift temporale" e scrivi verso, ore, minuti e secondi. "+" vuol dire PAP avanti: gli orari esportati si spostano in avanti. I grafici di EMGPAP restano com'erano.

Correggi l'orario in un posto solo: se lo fai qui, in Sleep Guardian lascia lo scarto a 0.

## 7. Esportare

1. Premi "Esporta".
2. Scegli se aggiungere "Segnale normalizzato" e "Contrazioni, difetti e note" (questa comprende anche i marcatori). Il segnale originale c'è sempre.
3. Controlla shift, nome del file e cartella (`Documenti/SleepGuardian`, oppure "Cambia...").
4. Premi "Esporta", poi "Mostra nella cartella".

## 8. Collegare in Sleep Guardian

1. Importa prima i dati del PAP di quella notte ("Importa dati PAP"): senza, il sensore non si può collegare.
2. Premi "Aggiungi altri dati", poi "Dati di un sensore (CSV, ZIP o file)", e scegli lo ZIP senza aprirlo.
3. In "Collega i dati di un sensore" controlla orari, scarto e notte. Con lo shift di EMGPAP si legge, per esempio, "scarto di 120 s già applicato" e il campo "Scarto da sommare in secondi" resta a 0.
4. Premi "Collega 2 canali" (o "Collega 1 canale").
5. In "Notti" apri la notte. I grafici sono nel gruppo "Sensori"; l'elenco di eventi e pause è nella scheda "Regolazioni", sotto "Sensori". Premendo una voce i grafici vanno lì.

Se cambi note, contrazioni o shift, esporta di nuovo e collega il nuovo file: la registrazione si aggiorna, senza doppioni. Ciò che non includi nel nuovo file sparisce anche da Sleep Guardian.

L'ora di inizio è diversa. Si corregge solo importando di nuovo i file: nasce un'altra sessione, senza le note e le decisioni della precedente, e Sleep Guardian la tiene come seconda registrazione. Togli la vecchia con "Nascondi", nella scheda "Regolazioni" sotto "Sensori". Se basta spostare tutti gli orari della stessa quantità, usa invece lo "Shift temporale".

### Che cosa si vede là

| Cosa | In Sleep Guardian |
|---|---|
| Nomi degli eventi | `contrazione`, `difetto`, `nota` (in minuscolo) e "Marcatore" |
| Testo | Non si vede: né il testo delle note, né il tipo di difetto, né il dettaglio della contrazione |
| Durata | Nell'elenco e passando sul grafico, per esempio "nota · 20 s" |
| Sui grafici | Una linea tratteggiata all'inizio, con lo stesso simbolo per tutti; l'intervallo non è colorato |
| Buchi | Righe oblique ("Nessun dato") e, in elenco, "pausa di ...". Nel normalizzato le righe oblique coprono anche i difetti |

Per leggere il testo delle note riapri la sessione in EMGPAP.

## Problemi comuni

| Problema | Che cosa fare |
|---|---|
| "Crea sessioni" è spento | Sopra il pulsante c'è il motivo: di solito manca un'ora o due accensioni si sovrappongono |
| Un file è in "File non letti" | Accanto c'è il motivo; gli altri proseguono |
| La sessione non si apre | Un file in `originali/` manca o è cambiato: ricopia in `originali/` quel file dalla microSD. Importarlo di nuovo non ripara la sessione |
| "Esporta" è fermo per gli eventi | Note o decisioni non si leggono: togli la spunta a "Contrazioni, difetti e note" |
| Il normalizzato è "Non disponibile" | Non c'è un minuto con almeno 30 s di segnale buono: controlla gli elettrodi |
| In Sleep Guardian "Nessuna notte si sovrappone" | Manca la notte PAP, oppure l'ora della sessione o lo shift sono sbagliati. Se correggi l'ora reimportando e la vecchia registrazione era già collegata, toglila con "Nascondi" |

## Limiti

- Provato solo con dati sintetici.
- Il collegamento è stato provato con la versione in sviluppo di Sleep Guardian (commit `4b4e23e`), in Chromium; non con la v1.
- Le contrazioni sono proposte, non misure.
- Windows è solo compilato, non provato.
- Gli altri limiti sono in [app/README.md](../app/README.md#limiti).
