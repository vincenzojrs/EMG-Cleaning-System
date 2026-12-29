# Wireframe EMGPAP

**Superato in parte il 29/12/2026:** per aree, disposizione ed esportazione vale il [prototipo](../prototipo/README.md), con la sola area Consultazione. Questo disegno resta come storia; le scelte scritte qui valgono dove il prototipo non dice altro. Da EP-14 l'app ha la sola area Consultazione: importazione, difetti, note e prova di massimo stanno lì (vedi il [README dell'app](../../../app/README.md)).

Bozza in grigio, da aprire con doppio clic su `index.html` (serve un browser recente). La striscia in alto passa tra gli stati e non fa parte dell'app.

## Schermate

Menu a sinistra con riquadro "Sessione aperta". Le quattro viste sono approvate.

| Vista | Cosa si fa |
|---|---|
| Importazione | Si scelgono i file, si controlla il raggruppamento proposto, l'ora e gli avvisi, si creano le sessioni |
| Consultazione | Si apre una sessione dall'elenco e si guardano i grafici originale e normalizzato |
| Revisione | Si confermano o scartano le contrazioni, si vedono i difetti, si scrivono note, si indica la prova di massimo |
| Esportazione | Si controllano metodo, scarto e contenuto, si sceglie la destinazione e si crea la cartella |

Limiti del disegno: ogni riga di contrazione ingrandisce C3 e i pulsanti portano a un esempio fisso.

## Stati di Importazione

| Stato | Ancora |
|---|---|
| 1. Vuoto | `#importa-vuoto` |
| 2. Proposta senza avvisi | `#importa-proposta` |
| 3. Proposta con avvisi | `#importa-avvisi` |
| 4. Ora sconosciuta | `#importa-ora` |
| 5. Sessioni create | `#importa-fatto` |

Dopo "Conferma l'ora" la proposta, le sessioni create e l'elenco mostrano "ora inserita a mano" (`#importa-mano`, `#importa-fatto-mano`, `#consultazione-mano`).

## Stati di Consultazione

| Stato | Ancora |
|---|---|
| Elenco sessioni | `#consultazione` |
| Elenco vuoto | `#cons-vuoto` |
| Notte intera | `#cons-notte` |
| 10 minuti | `#cons-10min` |
| 10 secondi | `#cons-10sec` |
| Notte con buchi | `#cons-buchi` |

Due grafici (originale in mV a 100 Hz e normalizzato) con asse del tempo comune, metodo scritto sopra il grafico, marcatori sull'asse, buchi lasciati vuoti. Difetti e contrazioni stanno in Revisione (in Consultazione si vede solo il vuoto nel normalizzato). I grafici sono inventati: la forma del segnale vero non è confermata (EP-02). Nel wireframe "Indietro" e "Avanti" non fanno nulla.

## Stati di Revisione

| Stato | Ancora |
|---|---|
| Da rivedere | `#revisione` |
| Dopo conferme e scarti | `#rev-confermate` |
| Nessuna contrazione proposta | `#rev-nessuna` |
| Parametri cambiati | `#rev-parametri` |
| Contrazione ingrandita | `#rev-zoom` |
| Scelta della prova di massimo | `#rev-massimo` |
| Aggiunta di una nota | `#rev-nota` |
| Nessuna sessione aperta | `#rev-chiusa` |

Grafici in alto; sotto, contrazioni (conferma o scarto, singole o a gruppi), difetti automatici e note; a lato i parametri della regola. Soglia (3 volte il riposo) e pausa (2 s) sono valori di esempio. Si esportano solo le confermate, le scartate non ricompaiono, cambiando i parametri le confermate restano.

## Stati di Esportazione

| Stato | Ancora |
|---|---|
| Pronta (con contrazioni da rivedere) | `#esportazione` |
| Con scarto | `#exp-scarto` |
| Senza prova di massimo | `#exp-riposo` |
| Riuscita | `#exp-ok` |
| Fallita | `#exp-errore` |
| Nessuna sessione aperta | `#exp-chiusa` |

Metodo sempre scritto; scarto in minuti e secondi con il segno (+ vuol dire orologio PAP avanti e tempi spostati in avanti, l'originale non cambia); anteprima di contenuto e orari; si esportano solo le contrazioni confermate.

## Scelte decise

1. Un solo pulsante "Crea sessioni": crea tutte le registrazioni proposte e apre la prima. Lo stato finale elenca sessioni e cartelle.
2. La nuova sessione prende il posto di quella aperta, senza chiedere.
3. Gli avvisi stanno nella proposta, accanto alla registrazione interessata.
4. La data di una notte è quella della sera ("notte tra 15 e 16 gennaio 2026"). Una registrazione iniziata al mattino si indica con data e ora.
5. Campioni con stesso indice e valori diversi: si tiene quello del file successivo e il tratto viene segnalato.
6. Si spostano solo file interi.
7. Elenco sessioni con la più recente in alto; per ora niente cancella o rinomina.
8. Scala verticale adattata al tratto visibile, con i valori sempre sull'asse.
9. Tutti i tratti difettosi sono vuoti nel normalizzato; nell'originale si vedono.
10. Prima della prova di massimo il normalizzato è "volte il riposo"; la prova si indica in Revisione.
11. "Avanti" e "Indietro" spostano di mezza schermata.
12. "Annulla" sulle contrazioni confermate; le scartate stanno in un elenco chiuso da cui ripescarle.
13. Le proposte si ricalcolano con il pulsante.
14. Clic sulla riga di una contrazione: il grafico si ingrandisce su quel punto.
15. La prova di massima stretta si indica scegliendo inizio e fine sul grafico, per uno o più tratti.
16. Nota: testo libero, ora di inizio, ora di fine facoltativa; si può modificare e rimuovere.
17. La cartella di destinazione la sceglie l'utente; non si sovrascrive mai: se esiste, se ne crea una con un nome nuovo.
18. Scarto in minuti e secondi con il segno, ricordato per la sessione.
19. Esportazione tutta o niente: dopo un errore nessuna cartella a metà, con il motivo scritto in chiaro.
20. Si può esportare anche senza contrazioni confermate.
21. L'ingrandimento di una contrazione mostra 30 secondi.

## Scelte di Importazione (EP-05)

1. Al primo "Crea sessioni" l'app chiede la cartella di lavoro e la ricorda; la vista la mostra, con "Cambia cartella". Nel disegno non c'è.
2. "Correggi l'ora" su ogni accensione, non solo su quelle senza ora. L'ora corretta diventa "ora inserita a mano".
3. Cambio d'ora legale: se l'ora scritta esiste due volte l'app chiede "prima" o "seconda"; se non esiste la rifiuta. Il fuso è quello del computer. Un'ora futura si rifiuta.
4. "Non importare" è una voce in più nel menu "Sta in".
5. "Crea sessioni" è fermo, con il motivo scritto, se manca un'ora, se due accensioni della stessa registrazione si sovrappongono o se una registrazione non ha campioni.
6. I file rifiutati dal lettore sono elencati con il motivo e gli altri proseguono. Due file con lo stesso nome: si scelgono di nuovo.
7. La stessa sessione non si duplica e non si sovrascrive: l'app dice che c'è già. Con un'ora diversa, di qualsiasi accensione, nasce una cartella nuova.
8. Errore a metà di più sessioni: le complete restano, quella fallita non lascia cartelle a metà, l'app dice quali sono riuscite.
9. Titolo: inizio dalle 18:00 o prima delle 05:00 = "Notte tra ..."; altrimenti data e ora.
10. Dopo la creazione la prima sessione compare in "Sessione aperta", con "Chiudi sessione". "Apri in Consultazione" arriva con EP-06.

## Scelte di Consultazione (EP-06)

1. Elenco con colonne Sessione, Inizio, Durata, Apri. "Inizio" non è nel disegno: distingue due sessioni della stessa notte. "Normalizzazione" arriva con EP-08.
2. La cartella dell'elenco è quella di lavoro; "Cambia cartella" vale anche qui. Senza cartella o senza sessioni c'è lo stato vuoto, con "Vai a Importazione".
3. Le sessioni non leggibili restano in elenco con il motivo, senza "Apri".
4. All'apertura si ricalcolano le impronte: se un originale manca o è diverso la sessione non si apre e l'app dice quale.
5. C'è un buco quando manca un indice `campione`, passano oltre 15 ms o cambia l'accensione. La linea si interrompe e un avviso dice quanti sono nel tratto visibile e quanto durano.
6. Nelle viste lunghe, minimo e massimo per colonna di pixel.
7. Orari nel fuso della sessione; se non è riconosciuto, in quello del computer.
8. Notte più corta dell'ampiezza: il pulsante è spento.
9. Una sola sessione aperta per tutta l'app. Dopo "Crea sessioni" la prima è aperta e compare "Apri in Consultazione".
10. Ora solo il segnale originale; il normalizzato arriva con EP-08.
11. Lo zoom si apre sul punto scelto con clic o frecce, se è visibile; altrimenti al centro.
12. Tre ampiezze: notte intera, 10 minuti, 10 secondi.

## Scelte di Revisione: note (EP-09)

1. "Revisione" per ora ha il grafico originale (lo stesso di Consultazione, con ampiezze e spostamenti) e il riquadro "Note". Contrazioni, difetti e parametri arrivano con EP-07 ed EP-10.
2. Senza sessione aperta lo stato vuoto porta a Consultazione.
3. La tabella ha in più la colonna "N.": le note sono numerate N1, N2... in ordine di inizio, come sul grafico.
4. Sul grafico un intervallo è una fascia con i bordi tratteggiati, un istante una linea tratteggiata. Le note si disegnano solo in Revisione.
5. Il modulo si apre con "Aggiungi nota" o "Modifica", sotto la tabella; l'ora di inizio di una nota nuova è quella del punto scelto sul grafico.
6. Testo su una riga, al massimo 200 caratteri. Le ore devono cadere nella notte.
7. Se un'ora c'è stata due volte l'app chiede "La prima volta" o "La seconda volta", per inizio e fine separatamente.
8. "Rimuovi" apre una conferma.

## Scelte di Revisione: difetti (EP-07)

1. Il riquadro "Difetti" sta sopra "Note", con le colonne N., Difetto, Inizio, Durata. Clic sul numero: il grafico va su quel punto a 10 minuti.
2. Sul grafico i difetti sono fasce grigie numerate D1, D2..., con il numero in basso per non coprire quelli delle note.
3. In più rispetto al disegno: la linea tratteggiata del riposo stimato, spiegata sotto il grafico. Fasce e linea si disegnano solo in Revisione.

## Scelte di normalizzazione (EP-08)

1. I due grafici stanno nello stesso riquadro, con lo stesso asse del tempo. I numeri dell'asse hanno "x" o "%".
2. Il secondo grafico non ha fasce dei difetti, note né linea del riposo: nei difetti è vuoto.
3. In Revisione sopra i grafici c'è se la prova è indicata, con "Indica la prova" o "Cambia i tratti".
4. Scegliendo la prova i riquadri "Difetti" e "Note" e le note sul grafico si nascondono; restano le fasce dei difetti, che aiutano a scegliere.
5. I tratti P1, P2... si disegnano solo mentre si scelgono, su entrambi i grafici. Un tratto che non vale si rifiuta appena scelta la fine.
6. Uscendo dalla Revisione la scelta in corso resta; si perde cambiando o chiudendo la sessione.

## Punti aperti

- Ora di fine di marcatori e note che non l'hanno, nel file eventi (EP-11).
- Cosa distingue una contrazione "mista" (EP-10, con le fonti).
- Soglia sullo scostamento dell'ora del Mac.

