"use strict";

/* Le schermate di Consultazione: elenco, importazione e i grafici della sessione aperta.
   I conti li fa Rust: qui si disegna.
   paint, timeAt e il ridisegno per larghezza e tema vengono da PolarPAP. */

/* Ciò che gli strumenti della notte chiedono al grafico. Gli strumenti vi
   mettono `apriNota`, `trascinato`, che si prende un clic o un trascinamento per la nota,
   `trascinata`, ciò che è finito nella nota, e `voci`. */
const vistaGrafico = {};

(() => {
  /* Margini del disegno attorno alla parte coi dati. */
  const SINISTRA = 48;
  const DESTRA = 8;
  const ALTEZZA = 240;
  const ASSE = 24; /* le ore sotto il riquadro */
  /* Sopra il riquadro lo schema di etichette.js, uguale in PolarPAP: trattini, poi scritte. */
  const { BAR_TOP: SEGNAPOSTO_DA, BAR_HIGH: SEGNAPOSTO_ALTO, PLOT_TOP: ALTO, FONT_SIZE } = window.etichette;
  const PORTATA = 8; /* da quanto lontano il mouse prende un segnaposto */
  const MINIMA = 10_000; /* la vista più stretta */

  const tela = $("cons-grafico");
  const riquadro = $("cons-riquadro");
  let inImporta = false;
  let inGrafico = false;
  let apertura = null; /* il numero della sessione aperta che la pagina mostra */
  let sessioni = null; /* l'ultimo elenco letto */
  let caricata = null; /* l'apertura che i grafici e gli strumenti mostrano */
  let grafico = null;
  /* Gli estremi `[da, a]`: la notte intera e la vista chiesta. */
  let notte = null;
  let finestra = null;
  let mostrata = null; /* la vista di ciò che è disegnato: un errore la rimette */
  let miniatura = null; /* la notte in piccolo del navigatore: dalla prima risposta */
  let inCorso = false;
  let daRifare = false;
  let erroreZoom = false;
  let scelto = null; /* il punto fissato con clic o tastiera */
  let sopra = null; /* l'istante sotto il mouse */
  let selezione = null; /* il tratto che si sta trascinando */
  let letto = null; /* l'ultimo valore arrivato, con la sua domanda */
  let chiedendo = false;
  let ricalcoli = 0; /* cambia quando i valori vanno richiesti di nuovo */
  let richiesta = 0; /* cambia con la sessione: le risposte di quella di prima si scartano */
  let richiestaElenco = 0;
  let larghezzaDisegnata = 0;
  let vicino = null; /* il segnaposto a portata del mouse */
  let nomi = []; /* le scritte della riga sopra il grafico, sole o a gruppi */
  let gruppo = null; /* il numero sotto il mouse */
  let motivo = null; /* il motivo di sospetto o assente sotto il mouse: `{testo, x}` */
  let disegnati = []; /* gli avvenimenti del grafico a video */

  function mostra() {
    const inNotte = !inImporta && inGrafico;
    $("area-importazione").hidden = !inImporta;
    $("area-consultazione").hidden = inImporta;
    const vuoto = sessioni && !sessioni.errore && sessioni.sessioni.length === 0;
    $("cons-grafico-vista").hidden = !inNotte;
    $("cons-elenco").hidden = inGrafico || !sessioni || vuoto;
    $("cons-vuoto").hidden = inGrafico || !vuoto;
    $("rev-note").hidden = !inNotte;
    if (stato?.aperta) {
      $("titolo-cons-grafico").textContent = stato.aperta.titolo;
      $("notte-durata").textContent = stato.aperta.durata;
    }
    /* La cartella si vede nell'elenco e nell'importazione, non nel modulo dell'ora. */
    $("destinazione").hidden = inImporta ? vista === "ora" : inGrafico;
  }

  function riga(s) {
    const nome = el("div", s.titolo);
    if (s.aperta) nome.append(" ", el("strong", "(aperta)"));
    if (!s.motivo) nome.append(el("p", `Inizio ${s.inizio}`, "ap-nota"));
    if (s.ora_a_mano) nome.append(el("p", "ora inserita a mano", "ap-nota"));
    if (s.motivo) nome.append(el("p", s.motivo, "ap-nota"));
    let comando = "";
    if (!s.motivo) {
      comando = pulsante("Apri", `apri ${s.nome}`, () => {
        /* La notte già a schermo si rivede com'era: ricaricarla butterebbe le bozze. */
        if (s.aperta && caricata !== null && caricata === stato?.aperta?.apertura) rivedi();
        else apri("apri", { nome: s.nome });
      });
      comando.setAttribute("aria-label", `Apri ${s.titolo}, inizio ${s.inizio}`);
    }
    return [nome, s.durata, comando];
  }

  /* Rilegge la cartella. `fuoco`: porta il fuoco al titolo della schermata che compare. */
  async function aggiornaElenco(fuoco) {
    const mia = ++richiestaElenco;
    /* Le righe di prima non valgono più: finché non arrivano le nuove non si possono premere. */
    sessioni = null;
    mostra();
    let letto;
    try {
      letto = await invoke("elenco");
    } catch (e) {
      /* L'elenco si mostra senza righe: "Importa" resta a portata. */
      letto = { sessioni: [], errore: String(e) };
    }
    if (mia !== richiestaElenco) return;
    sessioni = letto;
    $("tabella-sessioni").replaceChildren(
      tabella(["Sessione", "Durata", "Azioni"], sessioni.sessioni.map(riga)),
    );
    if (sessioni.errore) mostraErrore(sessioni.errore);
    mostra();
    if (fuoco && !inImporta && !inGrafico) {
      $(sessioni.sessioni.length || sessioni.errore ? "titolo-cons-elenco" : "titolo-cons-vuoto").focus();
    }
  }

  function tornaAllElenco() {
    inImporta = false;
    inGrafico = false;
    mostraErrore(null);
    aggiornaElenco(true);
  }

  /* La proposta già fatta si rivede; altrimenti si scelgono i file. */
  async function importa() {
    if (stato?.fase === "proposta") mostraErrore(null);
    else await chiama("scegli");
    /* Scelta annullata o rifiutata: si resta nell'elenco. */
    if (stato?.fase !== "proposta") return;
    inImporta = true;
    mostra();
    window.scrollTo(0, 0);
    $(`titolo-${vista}`).focus();
  }

  /* La sessione aperta è un'altra: si riparte dalla notte intera. */
  function azzera() {
    richiesta++;
    caricata = null;
    grafico = null;
    scelto = sopra = selezione = letto = vicino = gruppo = motivo = null;
    disegnati = [];
    notte = finestra = mostrata = miniatura = null;
    daRifare = false;
    mostraErroreZoom(null);
    naviga();
    $("cons-punto").textContent = "";
    disegnaSopra();
    $("cons-buchi").hidden = true;
    $("notte-senza").textContent = "";
    $("senza-riposo").hidden = true;
    document.dispatchEvent(new CustomEvent("sessione"));
  }

  function rivedi() {
    inImporta = false;
    inGrafico = true;
    mostraErrore(null);
    mostra();
    window.scrollTo(0, 0);
    $("titolo-cons-grafico").focus();
    /* Il tema può essere cambiato a grafici nascosti, e `dipingi` li salta. */
    dipingi();
  }

  function mostraGrafico() {
    azzera();
    rivedi();
    caricata = stato.aperta.apertura;
    carica();
    document.dispatchEvent(new CustomEvent("notte"));
  }

  async function apri(comando, argomenti) {
    if (await chiama(comando, argomenti)) mostraGrafico();
  }

  /* I secondi della media accesa, o `null`. */
  const media = () => ($("media-attiva").checked ? Number($("media-ampiezza").value) : null);
  vistaGrafico.media = media;

  /* L'ampiezza accanto al cursore; a media spenta cursore e legenda li nasconde componenti.css. */
  function disegnaMedia() {
    const testo = `${$("media-ampiezza").value} s`;
    $("media-ampiezza").setAttribute("aria-valuetext", testo);
    $("media-ampiezza-testo").textContent = testo;
  }

  function colonne() {
    const larghezza = Math.round(tela.clientWidth - SINISTRA - DESTRA);
    return larghezza > 0 ? larghezza : 800;
  }

  function mostraErroreZoom(testo) {
    erroreZoom = testo !== null;
    $("cons-errore-zoom").textContent = testo ?? "";
    $("cons-errore-zoom").hidden = !erroreZoom;
  }

  /* Una richiesta per volta; se intanto cambia la vista, poi l'ultima. */
  async function carica() {
    daRifare = true;
    if (inCorso) return;
    inCorso = true;
    while (daRifare) {
      daRifare = false;
      const mia = richiesta;
      const chiesta = { finestra };
      larghezzaDisegnata = tela.clientWidth;
      let nuovo;
      try {
        nuovo = await invoke("grafico", { finestra: chiesta.finestra, colonne: colonne(), media: media() });
      } catch (e) {
        if (mia !== richiesta || daRifare) continue;
        /* Resta la vista di prima. */
        if (mostrata) finestra = mostrata;
        naviga();
        mostraErroreZoom(String(e));
        if (grafico) disegnaGrafico();
        continue;
      }
      if (mia !== richiesta) continue;
      grafico = nuovo;
      const disegnata = [grafico.da_ms, grafico.a_ms];
      notte ??= disegnata;
      if (finestra === chiesta.finestra) finestra = disegnata;
      mostrata = disegnata;
      /* Il segnale in piccolo è quello della notte intera, senza richieste in più. */
      if (chiesta.finestra === null) {
        miniatura = inPiccolo(nuovo);
        /* L'avviso sotto il grafico conta solo i tratti in vista, e in apertura può stare sotto
           il navigatore: il riquadro in testata dice quelli di tutta la notte. */
        const senza = nuovo.interruzioni.length;
        $("notte-senza").textContent = senza ? `${senza} ${senza === 1 ? "tratto" : "tratti"} senza campioni` : "";
      }
      if (erroreZoom) mostraErroreZoom(null);
      disegnaGrafico();
    }
    inCorso = false;
  }

  /* La vista lunga `larga` da `da`, dentro la notte. */
  function vai(da, larga) {
    if (!finestra) return false;
    const lunga = Math.min(notte[1] - notte[0], Math.max(MINIMA, Math.round(larga)));
    const inizio = Math.max(notte[0], Math.min(notte[1] - lunga, Math.round(da)));
    if (inizio === finestra[0] && inizio + lunga === finestra[1]) return false;
    finestra = [inizio, inizio + lunga];
    /* Il riquadro segue subito; il grafico quando arriva la risposta. */
    naviga();
    carica();
    return true;
  }

  /* L'80 per cento dalla vista chiesta, non da quella disegnata: premendo in fretta nessun passo si perde. */
  function sposta(verso) {
    if (!finestra) return;
    const lunga = finestra[1] - finestra[0];
    vai(finestra[0] + (verso === "indietro" ? -0.8 : 0.8) * lunga, lunga);
  }

  /* Il segnale di una risposta, per la striscia del navigatore: i campioni difettosi, fuori
     scala, restano ai bordi. */
  function inPiccolo({ tratti, scala, tacche }) {
    const [basso, alto] = [scala[0] ?? 0, scala.at(-1) ?? 1];
    const dentro = (v) => Math.max(basso, Math.min(alto, v));
    return {
      ticks: tacche,
      curve: { basso, alto, tratti: tratti.map((t) => t.map(([ms, min, max]) => [ms, dentro(min), dentro(max)])) },
    };
  }

  /* Il navigatore in basso, comune con PolarPAP: la notte in piccolo, lo zoom e le voci. */
  const nav = window.navigatore($("cons-navigatore"), {
    view: ({ start, stop }) => vai(start, stop - start),
    /* Senza stringerlo nella vista disegnata: quella nuova può non essere ancora arrivata. */
    point: (ms) => fissa(ms, false),
    annotate: () => vistaGrafico.apriNota(scelto),
  });
  nav.annotate.id = "annota";
  nav.annotate.setAttribute("aria-keyshortcuts", "A");
  nav.watch([riquadro]);

  function naviga() {
    if (!miniatura || !finestra) return nav.update(null);
    nav.update({
      night: { origin: notte[0], end: notte[1] },
      ...miniatura,
      view: { start: finestra[0], stop: finestra[1] },
      point: scelto,
      marks: vistaGrafico.istanti?.() ?? [],
      zones: vistaGrafico.zone?.() ?? [],
      clock: (ms) => ora(ms, false),
      /* Anche dopo `chiama()`, che riaccende tutti i pulsanti. */
      annotate: scelto !== null && Boolean(vistaGrafico.annotabile?.()),
    });
  }
  vistaGrafico.naviga = naviga;

  /* Dove sta a schermo il tratto `[da, a]` (`a` assente: un istante), per la finestrella. */
  vistaGrafico.dove = (da, a) => {
    if (!grafico) return null;
    const sinistra = tela.getBoundingClientRect().left + SINISTRA;
    const x = (ms) => sinistra
      + Math.max(0, Math.min(1, (ms - grafico.da_ms) / (grafico.a_ms - grafico.da_ms))) * largo(tela);
    return { left: x(da), right: x(a ?? da), top: tela.getBoundingClientRect().top + ALTO };
  };

  const durata = () => grafico.a_ms - grafico.da_ms;
  /* Per i tasti vale la vista chiesta: il grafico a video può essere ancora quello di prima. */
  const mezzo = () => finestra[0] + Math.floor((finestra[1] - finestra[0]) / 2);
  const visibile = (ms) => ms !== null && ms >= finestra[0] && ms < finestra[1];
  /* Il punto fissato, se si vede; altrimenti il centro di ciò che si vede. */
  const punto = () => (visibile(scelto) ? scelto : mezzo());

  function ora(ms, decimi = durata() <= 30_000) {
    const formato = { hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23" };
    if (decimi) formato.fractionalSecondDigits = 1;
    try {
      return new Intl.DateTimeFormat("it-IT", { ...formato, timeZone: grafico.fuso ?? undefined }).format(ms);
    } catch {
      /* Un fuso che il browser non conosce: vale quello del computer. */
      return new Intl.DateTimeFormat("it-IT", formato).format(ms);
    }
  }

  /* `hh:mm:ss`, come si scrive in una nota. */
  vistaGrafico.orario = (ms) => (grafico ? ora(ms ?? scelto ?? mezzo(), false) : "");
  /* Una riga della tabella: si fissa lì il punto. La durata resta; la vista scorre solo se non si vede. */
  vistaGrafico.vai = (ms) => {
    if (!finestra) return;
    fissa(ms, false);
    const [da, a] = finestra;
    if (ms < da || ms >= a) vai(ms - (a - da) / 2, a - da);
  };
  vistaGrafico.ricarica = () => {
    ricalcoli++;
    carica();
  };
  /* Con i decimi: un tratto di mezzo secondo non ha due ore uguali. */
  vistaGrafico.ora = (ms) => (grafico ? ora(ms, true) : "");
  vistaGrafico.ridipingi = () => grafico && disegnaGrafico();
  vistaGrafico.aggiorna = () => {
    mostra();
    if (grafico) disegnaGrafico();
  };

  function disegnaGrafico() {
    const attivo = document.activeElement;
    naviga();
    $("cons-buchi").hidden = !grafico.buchi;
    $("cons-buchi").textContent = grafico.buchi
      ? `${grafico.buchi} Restano vuoti: niente linea a zero e niente valori inventati.`
      : "";
    $("cons-nessuno").hidden = grafico.tratti.length > 0;
    $("senza-riposo").hidden = !grafico.senza_riposo;
    $("senza-riposo").textContent = grafico.senza_riposo ?? "";
    const { soglia_mv: soglia } = grafico.segnaposti;
    /* Per chi non vede le due linee. */
    const linee = grafico.riposo.length
      ? ` La linea tratteggiata è il riposo stimato, quella continua sopra è la soglia: riposo più ${soglia} mV.`
      : "";
    /* La fascia sotto il mouse può non esserci più. */
    vicino = gruppo = motivo = null;
    /* Calcola anche `disegnati`, da cui vengono i conteggi. */
    dipingi();
    const conteggi = window.avvenimenti.conta(disegnati, grafico.da_ms, grafico.a_ms);
    /* Con le note illeggibili non si sa quanti sono i tuoi. */
    if (vistaGrafico.noteGuaste?.()) conteggi.tuoi = null;
    for (const id of ["avv-legenda", "avv-legenda-riga"]) window.avvenimenti.legenda($(id), conteggi);
    const inVista = window.avvenimenti.FAMIGLIE.map(([famiglia, nome]) => `${nome} ${conteggi[famiglia] ?? "non disponibile"}`).join(", ");
    tela.setAttribute("aria-label", `Segnale in mV. ${grafico.vedi} Avvenimenti in vista: ${inVista}.${linee}`);
    vistaGrafico.disegnata?.();
    vistaGrafico.colloca?.();
    /* Un pulsante appena spento perde il fuoco: passa al grafico. */
    if (attivo?.disabled && document.activeElement === document.body) riquadro.focus();
  }

  /* Gli avvenimenti del grafico per avvenimenti.js. Le interruzioni sono i campioni persi,
     che tra i difetti non si ripetono. */
  function avvenimenti() {
    const voce = (famiglia, da_ms, a_ms, testo) => ({ famiglia, da_ms, a_ms, testo });
    return [
      ...grafico.segnaposti.fasce.map((f) => voce("rilevati", f.da_ms, f.a_ms, f.tipo)),
      ...grafico.note.map((n) => voce(n.famiglia, n.da_ms, n.a_ms, vistaGrafico.testoNota?.(n.n) ?? n.n)),
      ...grafico.marcatori.map((ms) => voce("tuoi", ms, null, "Marcatore")),
      ...grafico.difetti.filter((d) => d.nome !== "Campioni persi").map((d) => voce(d.famiglia, d.da_ms, d.a_ms, d.nome)),
      ...grafico.interruzioni.map(([da, a]) => voce("assente", da, a, "Interruzione")),
    ];
  }

  const geometria = () => ({
    da: grafico.da_ms, a: grafico.a_ms, sinistra: SINISTRA, larghezza: largo(tela), alto: ALTO, altezza: ALTEZZA,
  });

  function dipingi() {
    if (!grafico) return;
    disegnati = avvenimenti();
    pittura();
    disegnaSopra();
  }

  function pittura() {
    const { scala, tratti } = grafico;
    const larghezza = tela.clientWidth;
    /* Nascosto: si ridisegna quando torna visibile. */
    if (!larghezza) return;
    /* I colori vengono dal foglio di stile a ogni disegno, così seguono il tema. */
    const css = getComputedStyle(tela);
    const colore = (nome) => css.getPropertyValue(nome).trim();
    const g = tela.getContext("2d");
    const altezza = ALTO + ALTEZZA + ASSE;
    const rapporto = window.devicePixelRatio || 1;
    tela.width = larghezza * rapporto;
    tela.height = altezza * rapporto;
    g.scale(rapporto, rapporto);
    g.clearRect(0, 0, larghezza, altezza);
    g.font = `${FONT_SIZE}px ${css.fontFamily}`;

    const largo = larghezza - SINISTRA - DESTRA;
    const x = (ms) => SINISTRA + ((ms - grafico.da_ms) / (grafico.a_ms - grafico.da_ms)) * largo;
    const basso = scala[0] ?? 0;
    /* In cima ci sta anche la linea della soglia. */
    const soglia = grafico.segnaposti.soglia_mv;
    const alto = grafico.riposo.flat().reduce((a, [, mv]) => Math.max(a, mv + soglia), scala.at(-1) ?? 1);
    const y = (v) => ALTO + ALTEZZA - 6 - ((v - basso) / (alto - basso)) * (ALTEZZA - 12);
    const linea = (x1, y1, x2, y2) => {
      g.beginPath();
      g.moveTo(x1, y1);
      g.lineTo(x2, y2);
      g.stroke();
    };

    window.avvenimenti.sfondo(g, disegnati, geometria(), colore);
    g.strokeStyle = colore("--filetto");
    g.fillStyle = colore("--testo-secondario");
    g.lineWidth = 1;
    g.textAlign = "right";
    g.textBaseline = "middle";
    for (const v of scala) {
      linea(SINISTRA, y(v), SINISTRA + largo, y(v));
      g.fillText(String(v), SINISTRA - 6, y(v));
    }
    g.textAlign = "center";
    let libero = 0;
    for (const tacca of grafico.tacche) {
      const meta = g.measureText(tacca.testo).width / 2;
      /* La prima e l'ultima restano dentro il disegno. */
      const qui = Math.max(meta, Math.min(larghezza - meta, x(tacca.ms)));
      if (qui - meta < libero) continue;
      g.fillText(tacca.testo, qui, ALTO + ALTEZZA + 13);
      libero = qui + meta + 6;
    }

    /* La curva: di ogni colonna il minimo e il massimo; i tratti restano separati. Ciò che
       sta fuori scala esce dal bordo del riquadro. */
    g.save();
    g.beginPath();
    g.rect(SINISTRA, ALTO, largo, ALTEZZA);
    g.clip();
    g.lineJoin = "round";
    const curve = (tratti, tinta, spessore) => {
      g.strokeStyle = g.fillStyle = tinta;
      g.lineWidth = spessore;
      for (const tratto of tratti) {
        g.beginPath();
        tratto.forEach(([ms, minimo, massimo], i) => {
          if (i === 0) g.moveTo(x(ms), y(minimo));
          else g.lineTo(x(ms), y(minimo));
          if (massimo !== minimo) g.lineTo(x(ms), y(massimo));
        });
        g.stroke();
        /* Un punto isolato non ha una linea: si disegna un quadratino. */
        if (tratto.length === 1) {
          for (const v of [tratto[0][1], tratto[0][2]]) g.fillRect(x(tratto[0][0]) - 1.5, y(v) - 1.5, 3, 3);
        }
      }
    };
    /* Con la media l'originale passa in grigio chiaro, sotto la curva blu. */
    curve(tratti, grafico.media ? colore("--accento-medio") : css.color, grafico.media ? 1 : 1.2);
    if (grafico.media) curve(grafico.media, colore("--accento"), 2.5);

    /* La soglia, continua, con un alone che la stacca dalla curva; il riposo, tratteggiato.
       Si interrompono dove il riposo manca. */
    for (const [piu, nome, spessore, tratteggio] of [
      [soglia, "--superficie", 4, []], [soglia, "--testo", 1.5, []], [0, "--testo", 1, [5, 4]],
    ]) {
      g.strokeStyle = colore(nome);
      g.lineWidth = spessore;
      g.setLineDash(tratteggio);
      for (const tratto of grafico.riposo) {
        g.beginPath();
        tratto.forEach(([ms, mv], i) => (i === 0 ? g.moveTo(x(ms), y(mv + piu)) : g.lineTo(x(ms), y(mv + piu))));
        g.stroke();
      }
    }
    g.setLineDash([]);
    g.restore();

    /* Sopra la curva, uguali in PolarPAP: ciò che manca, le note e le barrette. */
    nomi = window.avvenimenti.sopra(g, disegnati, geometria(), colore).scritte;
  }

  const largo = (tela) => tela.clientWidth - SINISTRA - DESTRA;

  function timeAt(tela, evento, disegnato) {
    const quota = (evento.clientX - tela.getBoundingClientRect().left - SINISTRA) / largo(tela);
    return disegnato.da_ms + Math.max(0, Math.min(1, quota)) * (disegnato.a_ms - disegnato.da_ms);
  }

  /* Cursore, valore, ora e selezione sono elementi sopra i canvas: muovere il mouse non li ridisegna. */
  const strati = (() => {
    const aggiungi = (nome) => {
      const nodo = el("div", undefined, nome);
      nodo.hidden = true;
      nodo.setAttribute("aria-hidden", "true");
      tela.parentElement.append(nodo);
      return nodo;
    };
    return {
      scelto: aggiungi("segnetto-scelto"),
      tipo: aggiungi("chip segnetto-tipo"),
      nota: aggiungi("bozza"),
      elenco: aggiungi("chip-elenco"),
      zoom: aggiungi("ingrandisci"),
      linea: aggiungi("cursore"),
      valore: aggiungi("chip"),
      orario: aggiungi("chip chip-ora"),
    };
  })();

  /* Il segnaposto la cui fascia sta entro `PORTATA` dal mouse; con più d'uno il più vicino. */
  function segnetto(evento) {
    if (!grafico) return null;
    const riquadroTela = tela.getBoundingClientRect();
    const qui = evento.clientX - riquadroTela.left;
    const alto = evento.clientY - riquadroTela.top;
    const dy = Math.max(0, SEGNAPOSTO_DA - alto, alto - SEGNAPOSTO_DA - SEGNAPOSTO_ALTO);
    let trovato = null;
    let meglio = [Infinity, Infinity];
    for (const f of grafico.segnaposti.fasce) {
      const [da, a] = estremi(f);
      const lontano = Math.hypot(Math.max(0, da - qui, qui - a), dy);
      const centro = Math.abs((da + a) / 2 - qui);
      if (lontano <= PORTATA && (lontano < meglio[0] || (lontano === meglio[0] && centro < meglio[1]))) {
        trovato = f;
        meglio = [lontano, centro];
      }
    }
    return trovato;
  }

  /* Da che pixel a che pixel è disegnata una fascia. */
  function estremi(f) {
    const x = (ms) => SINISTRA
      + ((Math.max(grafico.da_ms, Math.min(grafico.a_ms, ms)) - grafico.da_ms) / (grafico.a_ms - grafico.da_ms)) * largo(tela);
    const da = x(f.da_ms);
    return [da, Math.max(da + 4, x(f.a_ms))];
  }

  /* La fascia del punto fissato è contornata; di quella sotto il mouse si leggono tipo e durata. */
  function disegnaSegnetti() {
    const fissata = scelto === null ? null : grafico?.segnaposti.fasce.find((f) => scelto >= f.da_ms && scelto < f.a_ms);
    strati.scelto.hidden = !fissata;
    if (fissata) {
      const [da, a] = estremi(fissata);
      Object.assign(strati.scelto.style, {
        left: `${da - 2}px`, width: `${a - da + 4}px`, top: `${SEGNAPOSTO_DA - 2}px`, height: `${SEGNAPOSTO_ALTO + 4}px`,
      });
    }
    /* Lo stesso riquadro per l'elenco di un numero e per il motivo di una zona grigia. */
    strati.elenco.hidden = !gruppo && !motivo;
    if (gruppo || motivo) {
      scrivi(strati.elenco, gruppo ? window.etichette.list(gruppo) : motivo.testo);
      strati.elenco.style.top = `${gruppo ? ALTO : ALTO + 24}px`;
      const centro = gruppo ? gruppo.left + gruppo.w / 2 : motivo.x;
      strati.elenco.style.left = `${Math.max(0, Math.min(tela.clientWidth - strati.elenco.offsetWidth, centro - strati.elenco.offsetWidth / 2))}px`;
    }
    strati.tipo.hidden = !vicino;
    if (vicino) {
      scrivi(strati.tipo, `${vicino.tipo[0].toUpperCase()}${vicino.tipo.slice(1)}, ${vicino.durata}`);
      const [da, a] = estremi(vicino);
      const meta = strati.tipo.offsetWidth / 2;
      strati.tipo.style.top = `${SEGNAPOSTO_DA + SEGNAPOSTO_ALTO}px`;
      strati.tipo.style.left = `${Math.max(0, Math.min(tela.clientWidth - 2 * meta, (da + a) / 2 - meta))}px`;
    }
  }

  /* Il punto fissato vale più del mouse. */
  const istante = () => scelto ?? sopra;

  /* L'istante di cui si vede il valore, o `null`. */
  function mostrato() {
    const ms = istante();
    return grafico && ms !== null && ms >= grafico.da_ms && ms <= grafico.a_ms ? Math.round(ms) : null;
  }

  const risposta = (ms) => letto?.ms === ms && letto.ricalcoli === ricalcoli && letto.sessione === richiesta;

  /* Una sola richiesta in corso; poi si chiede l'ultimo istante. */
  async function chiedi() {
    const ms = mostrato();
    if (chiedendo || ms === null || risposta(ms)) return;
    chiedendo = true;
    const domanda = { ms, ricalcoli, sessione: richiesta };
    try {
      letto = { ...domanda, valore: await invoke("valore", { ms }) };
    } catch {
      /* Senza risposta non si scrive nessun valore. */
      letto = { ...domanda, valore: undefined };
    }
    chiedendo = false;
    disegnaSopra();
  }

  /* Il valore da scrivere; `null` finché non è arrivato. */
  function valori(ms) {
    if (!risposta(ms) || letto.valore === undefined) return null;
    const { mv, sopra: piu } = letto.valore ?? {};
    if (mv === undefined) return "non disponibile";
    if (piu === undefined || piu === null) return `${mv} mV`;
    return `${mv} mV, ${piu < 0 ? `${-piu} mV sotto` : `+${piu} mV sopra`} il riposo`;
  }

  function scrivi(nodo, testo) {
    if (nodo.textContent !== testo) nodo.textContent = testo;
  }

  /* Ciò che si legge senza vedere il cursore: solo per il punto fissato. */
  function annuncia() {
    const testo = $("cons-punto");
    if (!grafico || scelto === null) return scrivi(testo, "");
    if (mostrato() === null) return scrivi(testo, `Punto fissato alle ${ora(scelto)}, fuori dalla vista`);
    const letti = valori(mostrato());
    if (letti) scrivi(testo, `Punto alle ${ora(scelto)}: ${letti}`);
  }

  function disegnaSopra() {
    const ms = mostrato();
    const letti = ms === null ? null : valori(ms);
    const scritta = vistaGrafico.trascinata?.() ?? null;
    const { nota, zoom, linea, valore, orario } = strati;
    const x = (t) => SINISTRA
      + ((Math.max(grafico.da_ms, Math.min(grafico.a_ms, t)) - grafico.da_ms) / (grafico.a_ms - grafico.da_ms)) * largo(tela);
    for (const [fascia, tratto] of [[nota, scritta], [zoom, selezione]]) {
      fascia.hidden = !grafico || !tratto || tratto[1] < grafico.da_ms || tratto[0] > grafico.a_ms;
      if (fascia.hidden) continue;
      const [da, a] = tratto.map(x);
      Object.assign(fascia.style, { left: `${da}px`, width: `${a - da}px`, top: `${ALTO}px`, height: `${ALTEZZA}px` });
    }
    linea.hidden = orario.hidden = ms === null;
    valore.hidden = !letti;
    if (ms !== null) {
      const qui = x(ms);
      Object.assign(linea.style, { left: `${qui}px`, top: `${ALTO}px`, height: `${ALTEZZA}px` });
      scrivi(orario, ora(ms));
      scrivi(valore, letti ?? "");
      /* Centrate sulla linea, ma dentro il grafico: il valore in alto, l'ora in basso. */
      for (const [chip, alto] of [[valore, ALTO + 2], [orario, ALTO + ALTEZZA + 1]]) {
        chip.style.top = `${alto}px`;
        const meta = chip.offsetWidth / 2;
        chip.style.left = `${Math.max(0, Math.min(tela.clientWidth - 2 * meta, qui - meta))}px`;
      }
    }
    disegnaSegnetti();
    annuncia();
    chiedi();
    vistaGrafico.segui?.();
  }

  /* Il punto resta dentro la vista, così si vede. */
  function fissa(ms, ridisegna = true) {
    if (!grafico) return;
    scelto = ridisegna ? Math.max(finestra[0], Math.min(finestra[1] - 1, Math.round(ms))) : ms;
    disegnaSopra();
  }

  /* Una riga della colonna è una voce del grafico a video: il punto va lì anche se la vista
     chiesta è già un'altra. Di una voce iniziata prima, al bordo di ciò che si vede. */
  const suRiga = (ms) => fissa(Math.max(grafico.da_ms, Math.min(grafico.a_ms - 1, ms)), false);

  /* La nota a metà, da dovunque si sia: la notte torna a video. */
  function tornaAllaNota() {
    if (inGrafico && !inImporta) return;
    inImporta = false;
    inGrafico = true;
    mostra();
    window.scrollTo(0, 0);
    dipingi();
  }

  Object.assign(vistaGrafico, { disegnato: () => grafico, punto: () => scelto, fissa, suRiga, tornaAllaNota });

  function libera() {
    scelto = null;
    disegnaSopra();
  }

  /* Ciò che sta sotto il mouse: l'istante, il numero di un gruppo, la fascia o il motivo. */
  function passa(evento) {
    const box = tela.getBoundingClientRect();
    const qui = evento ? evento.clientX - box.left : null;
    const dentro = grafico && qui !== null && qui >= SINISTRA && qui <= SINISTRA + largo(tela);
    sopra = dentro ? timeAt(tela, evento, grafico) : null;
    gruppo = dentro ? window.etichette.at(nomi, qui, evento.clientY - box.top) : null;
    vicino = !dentro || gruppo ? null : segnetto(evento);
    const testo = dentro && !gruppo
      ? window.avvenimenti.motivo(disegnati, geometria(), qui, evento.clientY - box.top)
      : null;
    motivo = testo && { testo, x: qui };
    disegnaSopra();
  }

  /* Mouse e tastiera: le regole sono di gesti.js, uguali in tutte le app; qui le operazioni. */
  const gesti = window.gesti({
    grafici: [tela],
    disegnato: () => grafico,
    /* La vista chiesta, non quella disegnata: premendo in fretta nessun passo si perde. */
    vista: () => finestra && { da: finestra[0], a: finestra[1] },
    mostra: (da, a) => vai(da, a - da),
    istante: timeAt,
    largo,
    /* Con la nota aperta il clic, Invio e il tratto sono suoi. */
    /* Il mouse non va oltre il grafico a video. Invio prende l'istante dalla vista chiesta, che
       può essere già più avanti: lì il limite è il suo. Solo il mouse porta `evento`. */
    perLaNota: (da, a, disegnato, _, evento) => Boolean(vistaGrafico.trascinato?.(da, a, evento ? disegnato.a_ms : finestra[1])),
    /* Un clic accanto a una fascia sottile la prende: il punto va al suo istante più vicino. */
    clic: (ms, evento) => {
      if (!evento) return fissa(ms);
      /* Il clic resta dove si è visto cliccare, nel grafico a video. */
      const f = segnetto(evento);
      const qui = f ? Math.max(f.da_ms, Math.min(f.a_ms - 1, ms)) : ms;
      fissa(Math.max(grafico.da_ms, Math.min(grafico.a_ms - 1, Math.round(qui))), false);
    },
    apriNota: (ms) => vistaGrafico.apriNota(ms),
    punto: () => scelto,
    libera,
    intera: () => notte && vai(notte[0], Infinity),
    /* Spento senza un punto fissato: allora A resta al browser. */
    annota: () => !$("annota").disabled && ($("annota").click(), true),
    sposta: (verso) => sposta(verso < 0 ? "indietro" : "avanti"),
    /* Maiusc e frecce: 1/100 della vista, almeno 1 s, senza uscirne. */
    passo: (verso) => fissa(punto() + verso * Math.max(1000, Math.round(durata() / 100))),
    fissa,
    selezione: (tratto) => {
      selezione = tratto;
      disegnaSopra();
    },
    passa,
    attivo: () => !$("cons-grafico-vista").closest("[hidden]"),
  });
  document.addEventListener("sessione", () => gesti.annulla());

  /* Da 1000 px i dati della sessione si vedono sempre; sotto si chiudono in "Dettagli". */
  const ampia = matchMedia("(min-width: 1000px)");
  const dettagli = () => { $("dettagli").open = ampia.matches; };
  ampia.addEventListener("change", dettagli);
  dettagli();

  for (const id of ["cons-torna", "imp-torna", "menu-consultazione"]) {
    $(id).addEventListener("click", tornaAllElenco);
  }
  for (const nodo of document.querySelectorAll("[data-importa]")) nodo.addEventListener("click", importa);
  /* La prima creata, anche se nel frattempo se n'è aperta un'altra. */
  $("apri-consultazione").addEventListener("click", () => apri("riapri_creata"));

  /* I comandi dell'importazione possono cambiare la sessione aperta o la cartella. */
  document.addEventListener("comando", ({ detail }) => {
    /* "Crea sessioni" annullato o fallito lascia la sessione di prima. */
    const adesso = stato?.aperta?.apertura ?? null;
    if (adesso !== apertura) azzera();
    apertura = adesso;
    if (detail === "chiudi_sessione") inGrafico = false;
    /* Senza più niente da importare (sessione chiusa dopo "Crea sessioni") si torna all'elenco. */
    if (inImporta && stato?.fase === "vuoto") inImporta = false;
    mostra();
    if (inImporta) return;
    if (inGrafico) grafico && disegnaGrafico();
    else if (detail === "chiudi_sessione") aggiornaElenco(true);
    else if (detail === "cambia_cartella" || detail === "stato") aggiornaElenco(false);
  });

  for (const [id, evento] of [["media-attiva", "change"], ["media-ampiezza", "input"]]) {
    $(id).addEventListener(evento, () => {
      disegnaMedia();
      if (grafico) carica();
    });
  }
  disegnaMedia();

  /* Nuovo disegno quando cambia la larghezza (anche al ritorno sulla vista) o il tema. */
  new ResizeObserver(() => {
    const larghezza = tela.clientWidth;
    if (grafico && larghezza && larghezza !== larghezzaDisegnata) carica();
  }).observe(tela);
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    dipingi();
    naviga();
  });
})();
