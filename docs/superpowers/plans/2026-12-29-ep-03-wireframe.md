# EP-03 - Wireframe breve delle quattro viste

## Context

In parole semplici: si guardano le schermate in grigio prima di costruirle, perché cambiare un disegno costa meno che cambiare il codice.

Issue #3, ramo `feat/ep-03-wireframe`, una PR. Blocca EP-05.

## Consegna

In `docs/design/wireframe/`: un solo `index.html` in scala di grigi, senza librerie, apribile con un doppio clic, e un `README.md` breve con schermate e scelte fatte. Solo esempi inventati.

| Vista | Cosa si vede | Casi particolari |
|---|---|---|
| Importazione | scelta dei file, raggruppamento proposto, ora della notte | ora da inserire a mano, campioni doppi diversi, righe scartate |
| Consultazione | elenco sessioni; grafici originale e normalizzato, dalla notte intera a 10 s | elenco vuoto, buchi |
| Revisione | grafico, difetti e contrazioni da confermare o scartare, note, parametri della regola, tratti della prova di massima stretta | nessuna contrazione, parametri cambiati |
| Esportazione | metodo di normalizzazione, scarto PAP, anteprima, crea cartella | senza prova, riuscita, fallita |

Tutte le viste hanno menu a sinistra e riquadro "Sessione aperta". Nel wireframe c'è l'avviso su Windows.

## Passi

1. Il proprietario supervisiona: una vista alla volta, in locale, si passa alla successiva solo con il suo ok. Si parte da Importazione.
2. Un subagente leggero scrive; l'agente principale controlla nel browser viste e collegamenti.
3. Dopo l'ok sull'insieme: revisore indipendente con `ponytail-review`, push e PR con `Closes #3`. Modifiche visibili nate dalla revisione si mostrano prima al proprietario.
4. Il merge del proprietario vale come approvazione.

## Fuori perimetro

Stile definitivo, codice dell'app, soglie di difetti e contrazioni (nel disegno sono esempi, indicati come tali).
