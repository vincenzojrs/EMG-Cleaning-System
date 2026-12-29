# Wireframe EMGPAP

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
5. Campioni con stesso indice e valori diversi: si tiene quello del file successivo e il tratto viene segnalato. Da verificare in EP-04.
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

## Punti aperti

- Ora di fine di marcatori e note che non l'hanno, nel file eventi (EP-11).
- Cosa distingue una contrazione "mista" (EP-10, con le fonti).
- Ora inserita a mano nel cambio d'ora legale (EP-04/EP-05).
- Soglia sullo scostamento dell'ora del Mac.

Dettagli di disegno non ancora discussi:

- Come ridurre i campioni nelle viste lunghe (nel disegno: minimo e massimo per colonna).
- Dove si apre lo zoom in Consultazione (inizio, centro, punto cliccato).
