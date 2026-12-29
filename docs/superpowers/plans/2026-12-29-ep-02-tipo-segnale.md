# EP-02 - Verificare il tipo di segnale: inviluppo o grezzo

## Context

In parole semplici: prima di decidere come pulire l'EMG bisogna sapere che cosa scrive il sensore. L'inviluppo è una curva già lisciata che sale quando stringi; il grezzo oscilla sopra e sotto il riposo. Uno script legge un file vero sul tuo Mac, stampa solo numeri riassuntivi e propone un esito.

Repository `EMG-Cleaning-System`, issue #2, ramo `feat/ep-02-tipo-segnale`, una PR. Blocca EP-07: se è grezzo ci si ferma lì, perché a 100 Hz sarebbe deformato.

Stato delle informazioni:

- Modulo, uscita collegata a D34 ed eventuali medie nel codice del logger non sono noti: li stai chiedendo all'agente che lo ha scritto.
- Il riposo dichiarato è circa 1380 mV. Fa pensare al grezzo, perché un inviluppo di solito riposa vicino a zero. È un indizio, non entra nel calcolo.
- Lo script sul file vero lo lanci tu. Io non apro né cerco registrazioni.

## Scelte da approvare

1. **Solo Python standard**, nessuna dipendenza (`numpy` sul Mac non c'è).
2. **Tre esiti più uno:** `inviluppo`, `grezzo`, `incerto`, `dati insufficienti`. Se i due indicatori non concordano lo script non sceglie.
3. **Soglie di partenza**, scelte da me e non prese dalla letteratura: sono nella tabella sotto, come costanti in testa al file.
4. **Controlli automatici:** un passo in più nel job macOS di `verify.yml`, che lancia i test Python.
5. **Chiusura della issue:** la PR usa `Refs #2` e non `Closes #2`, in deroga ad `AGENTS.md`. Altrimenti il merge chiuderebbe il ticket prima dell'esito sul file vero.

## File

| File | Contenuto |
|---|---|
| `tools/riepilogo_segnale.py` | Nuovo. `python3 tools/riepilogo_segnale.py <file>` |
| `tools/test_riepilogo_segnale.py` | Nuovo. `unittest`, con i segnali sintetici generati nel test da un seme fisso |
| `.github/workflows/verify.yml` | Un passo: `python3 -m unittest discover -s tools -p 'test_*.py'` |
| `docs/superpowers/plans/2026-12-29-ep-02-tipo-segnale.md` | Copia di questo piano |

Formato in ingresso: "CSV del logger" nell'ADR 0004 di SleepGuardian (`docs/architecture/decisions/0004-formato-di-scambio-dei-sensori.md`). Il lettore vero dell'app resta a EP-04, in Rust: qui basta una lettura minima.

## Come decide

1. **Lettura:** righe `#` a parte, si usa il primo canale. Le righe illeggibili si scartano e si contano.
2. **Tratti:** si spezza a ogni salto di `campione`, `tempo_ms` che torna indietro o intervallo oltre 15 ms.
3. **Finestre di 1 s**, intere e dentro un solo tratto. Si esclude quella con almeno metà campioni a 1700 mV o più (elettrodi staccati, soglia del logger) o a 5 mV o meno. Si esclude la finestra e non il singolo campione, altrimenti si taglierebbero i picchi del grezzo e l'asimmetria sarebbe falsata.
4. **Riposo:** mediana delle finestre valide in ogni blocco di 60 s.
5. **Finestre attive:** scostamento medio assoluto dal riposo oltre 3 volte quello mediano di tutte le finestre valide, e almeno 5 mV. Ne servono almeno 10.
6. **Indicatori, solo sulle finestre attive** (a riposo c'è rumore simmetrico in entrambi i casi):
   - **Asimmetria** = (somma sopra - somma sotto) / (somma sopra + somma sotto). Vicina a 1: sale soltanto. Vicina a 0: oscilla.
   - **Somiglianza** = mediana dell'autocorrelazione tra campioni vicini, tolta la media della finestra.

| Esito | Asimmetria | Somiglianza |
|---|---|---|
| inviluppo | almeno 0,6 | almeno 0,7 |
| grezzo | tra -0,3 e 0,3 | al massimo 0,5 |
| incerto | ogni altro caso | |

**Regola aggiunta, approvata dal proprietario dopo la revisione:** `grezzo` richiede anche che la mediana di |asimmetria della singola finestra attiva|, calcolata rispetto al riposo del blocco, sia al massimo 0,3 (finestra senza scostamenti = 0). Altrimenti l'esito è `incerto`. Il motivo: in un inviluppo con poche strette e un riposo che si abbassa, salite e discese si compensano nella somma e l'asimmetria complessiva sembra quella di un grezzo.

**Stampa:** percentili 5, 25, 50, 75 e 95 in mV, asimmetria, somiglianza, frequenza reale, numero e durata totale delle pause, righe scartate, finestre valide, escluse e attive, esito. Mai minimo e massimo, campioni, date, `ora_mac`, nome o percorso del file. Non scrive file.

**Errori:** file illeggibile o senza intestazione `campione,tempo_ms`: messaggio senza contenuto né percorso, uscita 1. Ogni esito, anche incerto, esce con 0.

## Passi

1. Ramo e copia del piano nella repository.
2. Un subagente leggero, con `tdd` e `ponytail`, scrive prima i test e poi lo script. Interfaccia: `riepiloga(righe) -> dict` e `main(argv) -> int`. Casi:
   - inviluppo sintetico (rumore rettificato e lisciato, sopra 1380 mV) -> `inviluppo`;
   - grezzo sintetico (rumore a media zero attorno a 1380 mV) -> `grezzo`;
   - entrambi con deriva lenta del riposo -> stesso esito;
   - entrambi con un lungo tratto a elettrodi staccati -> stesso esito, finestre escluse contate;
   - onde simmetriche ma lisce, come un movimento -> `incerto`;
   - solo riposo -> `dati insufficienti`;
   - pausa, salto di `campione`, evento prima dei suoi campioni, ultima riga troncata -> conteggi e frequenza giusti;
   - intestazione assente -> uscita 1;
   - l'uscita non contiene nome del file, valore di `ora_mac` o righe di campioni, e la cartella non cambia.
3. Passo nei controlli automatici.
4. PR con comandi, esiti, limiti, modelli e skill usati. Revisore indipendente con `ponytail-review` sul commit finale, massimo tre cicli. Il merge è tuo.
5. Lanci lo script sul file vero e mi incolli i numeri. Li confronto con la risposta dell'agente del logger.
6. Nella issue #2 si scrive solo `inviluppo` o `grezzo`, poi si chiude. Se è grezzo mi fermo prima di EP-07 e decidiamo insieme sulla modifica del logger. Se è incerto o i dati non bastano, la issue resta aperta e ne parliamo.

## Il file da usare

Meglio una prova breve da sveglio che una notte intera, dove i movimenti possono coprire le strette: 1 minuto fermo, 15 strette da 2 secondi con 6 secondi di pausa, 1 minuto fermo. Sono circa 4 minuti.

## Limiti

- Se il logger salva medie di più letture, un grezzo può sembrare più liscio: per questo conta la risposta dell'altro agente. Se conferma le medie, rivediamo le soglie prima di fidarci dell'esito.
- Una stretta che resta oltre 1700 mV per più di mezzo secondo in una finestra viene esclusa come elettrodo staccato. Il conteggio delle escluse lo rende visibile.
- I dati sintetici provano che lo script distingue i due modelli, non che il sensore vero somigli a uno dei due.

## Verifica

- `python3 -m unittest discover -s tools -p 'test_*.py'` dalla radice: tutti verdi.
- `cargo test --locked` da `app/src-tauri/`: invariato.
- Script lanciato a mano su un file sintetico per tipo, uscita riportata nella PR.
- File sintetico di 8 ore (circa 2,9 milioni di righe): finisce senza errori, tempo riportato nella PR.
- CI verde su macOS e Windows.

## Come tornare indietro

Si annulla la PR: lo script è separato dall'app e non tocca nessun dato.
