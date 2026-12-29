# EMGPAP - prototipo

In parole semplici: le schermate da cui partire per il codice. C'è una sola area, Consultazione: importi i file, rivedi la notte accanto ai grafici ed esporti.

Apri `index.html` in un browser. Non serve la rete. Colori e carattere vengono da `app/ui/tokens.css`; il tema segue quello del dispositivo. Dati e nomi sono inventati.

| Una notte | Tema scuro | Tutti gli strumenti aperti |
|---|---|---|
| ![Una notte](screenshot/Notte.png) | ![Una notte, tema scuro](screenshot/Notte-Scuro.png) | ![Strumenti aperti](screenshot/Notte-Aperta.png) |

| Elenco | Importa | Rivedi una contrazione | Esporta |
|---|---|---|---|
| ![Elenco](screenshot/Elenco.png) | ![Importa](screenshot/Imp-Proposta.png) | ![Rivedi](screenshot/Notte-Rivedi.png) | ![Esporta](screenshot/Esporta.png) |

## Che cosa cambia rispetto al wireframe

| Wireframe | Prototipo |
|---|---|
| Quattro aree | Una: Consultazione |
| Importazione | Pulsante "Importa file EMG..." nell'elenco; proposta, ora e avvisi restano gli stessi |
| Revisione | Nella notte aperta: una tabella sola per contrazioni, difetti, note e marcatori, con filtri |
| Conferma o scarto solo in tabella | Anche con "Rivedi le N contrazioni": una alla volta, 30 secondi di segnale |
| Prova di massimo in Revisione | Box "Normalizzazione" e scelta sul grafico |
| Esportazione | Pulsante "Esporta" e box "Shift" |
| Una cartella da esportare | Un solo file ZIP, con lo stesso contenuto |
| Scarto in minuti e secondi | Anche in ore |
| Scala adattata a tutto il tratto visibile | Scala sui soli campioni buoni: un tratto con gli elettrodi staccati esce dal bordo, con il nome del difetto. Se è tutto staccato la scala lo comprende |
| Notte intera, 10 minuti, 10 secondi | Notte intera, 1 ora, 10, 5 e 2 minuti, 30 e 10 secondi, come in PolarPAP |

Le altre scelte approvate nel [README del wireframe](../wireframe/README.md) restano valide.

## Gesti

- Trascinare su un grafico ingrandisce; con Maiusc sposta la vista. "Indietro" e "Avanti" spostano dell'80 per cento della vista, "Annulla zoom" torna all'ingrandimento di prima.
- Un clic fissa il punto: ora e valore restano fermi, e "Annota" apre la nota a quell'ora. Il doppio clic apre una nota.
- Esc libera il punto, poi torna alla notte intera. Le frecce spostano la vista; Maiusc e frecce spostano il punto e Invio lo fissa, come in PolarPAP: serve anche per scegliere da tastiera.
- Con una nota aperta, un clic ne scrive l'inizio e trascinare ne sceglie gli orari. Con la prova di massimo aperta, trascinare aggiunge un tratto.
- Nella revisione, dopo "Conferma" o "Scarta" si passa alla contrazione successiva ancora da rivedere.

## Esporta

- Il segnale originale c'è sempre. Il normalizzato e il gruppo contrazioni, difetti e note si possono togliere.
- Le contrazioni ancora da rivedere restano fuori, e la finestra lo dice. Si può esportare lo stesso.
- Lo scarto impostato in "Shift" si applica a tutto il pacchetto, senza una casella da spuntare.
- Durante l'esportazione si può annullare. Dopo un errore non resta nessun file incompleto e le scelte restano.

## Da sapere

- Sono pagine ferme: i comandi non rispondono, tranne i collegamenti e le box che si aprono.
- `stile.css` serve solo a queste pagine: è una traccia, non sostituisce `app/ui/style.css`.
- Provate a 1120 e a 900 px, la finestra minima di PolarPAP. A 900 px la struttura non cambia.
- **I numeri dei grafici sono inventati e per i calcoli vale il piano di EP-08 (#8).** Qui "volte il riposo" vale 1 a riposo; nel piano di EP-08 vale 0 e l'unità è diversa.
- **Per la disposizione dei grafici vale il prototipo**, anche dove EP-08 ha scelto altro: due riquadri separati invece di uno, e difetti, contrazioni e note segnati su entrambi i grafici. Restano "x" e "%" sull'asse.

## Da decidere nei ticket

- EP-10: la colonna "Contrazioni" dell'elenco. Contare quelle da rivedere richiede di analizzare ogni notte; oggi l'elenco legge solo inizio e fine dei file.
- EP-14: "Non disponibile" nella colonna "Normalizzazione". EP-08 guarda solo se la prova è salvata, quindi scriverebbe "volte il riposo" anche per una notte tutta staccata.
- EP-10: che cosa vuol dire "soglia 3 volte il riposo" con l'unità di EP-08. Soglia e pausa qui sono valori di esempio.
- Scelta della prova di massimo: qui si trascina, in EP-08 si usano due clic o Invio da tastiera. La via da tastiera deve restare comunque.
