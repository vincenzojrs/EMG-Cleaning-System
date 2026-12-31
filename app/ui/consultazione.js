"use strict";

/* Le schermate di Consultazione: elenco, importazione e i grafici della sessione aperta.
   I conti li fa Rust: qui si disegna.
   paint, timeAt e il ridisegno per larghezza e tema vengono da PolarPAP. */

/* Ciò che gli strumenti della notte e i gesti chiedono al grafico. Gli strumenti vi
   mettono `apriNota`, `trascinato`, che si prende un clic o un trascinamento per la nota,
   `trascinata`, ciò che è finito nella nota, e `voci`. */
const vistaGrafico = {};

(() => {
  /* Margini del disegno attorno alla parte coi dati. */
  const SINISTRA = 56;
  const DESTRA = 28;
  const ALTEZZA = 240;
  const ASSE = 46;
  const NOTA_ALTA = 24; /* la fascia di una nota: solo in alto, sotto restano i difetti */
  const SEGNAPOSTO_ALTO = 20; /* la barretta di un segnaposto */
  const SEGNAPOSTO_DA = 2; /* la corsia dei segnaposti sta sopra il riquadro del segnale */
  const ALTO = SEGNAPOSTO_DA + SEGNAPOSTO_ALTO + 18; /* sotto la barretta il suo nome */
  const PORTATA = 8; /* da quanto lontano il mouse prende un segnaposto */
  const FASCIA_NOMI = 56; /* i nomi dei segnaposti si raggruppano entro fasce larghe così */
  const ELENCATI = 12; /* quanti segnaposti scrive il dettaglio di un numero */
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
  let nomi = []; /* i nomi disegnati sopra il grafico, soli o a gruppi */
  let gruppo = null; /* il numero sotto il mouse */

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
      letto = { sessioni: [], errore: `Qualcosa non ha funzionato: ${e}` };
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
    scelto = sopra = selezione = letto = vicino = gruppo = null;
    notte = finestra = mostrata = miniatura = null;
    daRifare = false;
    mostraErroreZoom(null);
    naviga();
    $("cons-punto").textContent = "";
    disegnaSopra();
    $("cons-buchi").hidden = true;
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

  /* Cursore e legenda tengono il loro posto anche a media spenta: nulla si sposta. */
  function disegnaMedia() {
    const testo = `${$("media-ampiezza").value} s`;
    $("media-ampiezza").setAttribute("aria-valuetext", testo);
    $("media-ampiezza-testo").textContent = testo;
    for (const id of ["media-ampiezza-box", "media-legenda"]) {
      $(id).style.visibility = $("media-attiva").checked ? "visible" : "hidden";
    }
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
      if (chiesta.finestra === null) miniatura = inPiccolo(nuovo);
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
  });
  $("annota").addEventListener("click", () => vistaGrafico.apriNota(scelto));
  nav.watch([riquadro]);

  function naviga() {
    /* Anche dopo `chiama()`, che riaccende tutti i pulsanti. */
    $("annota").disabled = scelto === null || !vistaGrafico.annotabile?.();
    if (!miniatura || !finestra) return nav.update(null);
    nav.update({
      night: { origin: notte[0], end: notte[1] },
      ...miniatura,
      view: { start: finestra[0], stop: finestra[1] },
      point: scelto,
      marks: vistaGrafico.istanti?.() ?? [],
      clock: (ms) => ora(ms, false),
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
  const mezzo = () => grafico.da_ms + Math.floor((grafico.a_ms - grafico.da_ms) / 2);
  const visibile = (ms) => ms !== null && ms >= grafico.da_ms && ms < grafico.a_ms;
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
  /* Un'ora della tabella: si fissa lì il punto. La durata resta; la vista scorre solo se non si vede. */
  vistaGrafico.vai = (ms) => {
    if (!finestra) return;
    fissa(ms, false);
    const [da, a] = finestra;
    if (ms < da || ms >= a) vai(ms - (a - da) / 2, a - da);
    tela.scrollIntoView({ block: "nearest" });
  };
  vistaGrafico.ricarica = () => {
    ricalcoli++;
    carica();
  };
  /* Con i decimi: un tratto di mezzo secondo non ha due ore uguali. */
  vistaGrafico.ora = (ms) => (grafico ? ora(ms, true) : "");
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
    const { soglia_mv: soglia, fasce } = grafico.segnaposti;
    const linee = grafico.riposo.length
      ? ` La linea tratteggiata è il riposo stimato, quella continua sopra è la soglia: riposo più ${soglia} mV.`
      : "";
    $("legenda").textContent = `S1, S2... sono i segnaposti; le zone grigie sono i tratti esclusi; N1, N2... le note; i triangoli sull'asse i marcatori.${linee} I campioni difettosi possono uscire dal bordo.`;
    let segni = "";
    if (grafico.difetti.length) segni += ` Zone escluse in vista: ${grafico.difetti.length}.`;
    if (fasce.length > 20) segni += ` Segnaposti in vista: ${fasce.length}.`;
    else if (fasce.length) segni += ` Segnaposti in vista: ${fasce.map((f) => f.n).join(", ")}.`;
    if (grafico.note.length) segni += ` Note in vista: ${grafico.note.map((n) => n.n).join(", ")}.`;
    tela.setAttribute(
      "aria-label",
      `Segnale in mV. ${grafico.vedi} Marcatori in vista: ${grafico.marcatori.length}.${segni}${linee}`,
    );
    /* La fascia sotto il mouse può non esserci più. */
    vicino = gruppo = null;
    dipingi();
    vistaGrafico.disegnata?.();
    vistaGrafico.colloca?.();
    /* Un pulsante appena spento perde il fuoco: passa al grafico. */
    if (attivo?.disabled && document.activeElement === document.body) riquadro.focus();
  }

  function dipingi() {
    if (!grafico) return;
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
    g.font = `12px ${css.fontFamily}`;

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

    g.fillStyle = colore("--superficie-quieta");
    g.fillRect(SINISTRA, ALTO, largo, ALTEZZA);
    /* Le zone escluse e le fasce delle note stanno sotto griglia e curva. */
    const note = grafico.note;
    const dentro = (ms) => Math.max(SINISTRA, Math.min(SINISTRA + largo, x(ms)));
    /* Le zone escluse a tutta altezza; le note sopra, ma solo in alto. */
    g.fillStyle = colore("--dato-passato");
    for (const d of grafico.difetti) {
      g.fillRect(dentro(d.da_ms), ALTO, Math.max(2, dentro(d.a_ms) - dentro(d.da_ms)), ALTEZZA);
    }
    g.fillStyle = colore("--accento-tenue");
    for (const n of note) {
      if (n.a_ms !== null) g.fillRect(dentro(n.da_ms), ALTO, Math.max(2, dentro(n.a_ms) - dentro(n.da_ms)), NOTA_ALTA);
    }
    g.strokeStyle = colore("--bordo-comando");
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
      const qui = x(tacca.ms);
      linea(qui, ALTO, qui, ALTO + ALTEZZA);
      const meta = g.measureText(tacca.testo).width / 2;
      if (qui - meta < libero) continue;
      g.fillText(tacca.testo, qui, ALTO + ALTEZZA + 30);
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

    /* Il riposo, tratteggiato, e sopra la soglia dei segnaposti. Si interrompono dove il riposo manca. */
    for (const [piu, nome, tratteggio] of [[0, "--testo", [6, 4]], [soglia, "--accento", []]]) {
      g.strokeStyle = colore(nome);
      g.lineWidth = 1.5;
      g.setLineDash(tratteggio);
      for (const tratto of grafico.riposo) {
        g.beginPath();
        tratto.forEach(([ms, mv], i) => (i === 0 ? g.moveTo(x(ms), y(mv + piu)) : g.lineTo(x(ms), y(mv + piu))));
        g.stroke();
      }
    }
    g.setLineDash([]);
    g.restore();

    /* Il nome degli elettrodi staccati e del Wi-Fi acceso, in basso. */
    g.fillStyle = colore("--testo");
    g.textAlign = "left";
    g.textBaseline = "bottom";
    let preso = 0;
    for (const d of grafico.difetti) {
      if (!d.nome) continue;
      const largoTesto = g.measureText(d.nome).width;
      const qui = Math.min(dentro(d.da_ms) + 3, SINISTRA + largo - largoTesto);
      /* Nomi troppo vicini: resta il primo. */
      if (qui < preso) continue;
      g.fillText(d.nome, qui, ALTO + ALTEZZA - 2);
      preso = qui + largoTesto + 4;
    }

    /* I marcatori: triangoli sull'asse del tempo. */
    g.fillStyle = colore("--accento");
    for (const ms of grafico.marcatori) {
      const base = ALTO + ALTEZZA;
      g.beginPath();
      g.moveTo(x(ms), base + 1);
      g.lineTo(x(ms) - 6, base + 12);
      g.lineTo(x(ms) + 6, base + 12);
      g.closePath();
      g.fill();
    }

    /* Bordi tratteggiati e numero: l'istante ha una linea, l'intervallo due. */
    g.strokeStyle = g.fillStyle = colore("--testo-secondario");
    g.lineWidth = 1.5;
    g.setLineDash([5, 4]);
    g.textAlign = "left";
    g.textBaseline = "top";
    let occupato = 0;
    for (const n of note) {
      for (const ms of [n.da_ms, n.a_ms]) {
        if (ms !== null && x(ms) >= SINISTRA && x(ms) <= SINISTRA + largo) linea(x(ms), ALTO, x(ms), ALTO + ALTEZZA);
      }
      const qui = dentro(n.da_ms) + 3;
      /* Numeri troppo vicini: resta il primo; tutti sono in tabella. */
      if (qui < occupato) continue;
      g.fillText(n.n, qui, ALTO + 3);
      occupato = qui + g.measureText(n.n).width + 4;
    }
    g.setLineDash([]);

    /* I segnaposti: barrette nella corsia sopra il riquadro, con il nome sotto. */
    g.textAlign = "left";
    g.textBaseline = "middle";
    const alta = SEGNAPOSTO_DA;
    const fasceNomi = new Map();
    g.fillStyle = colore("--accento-pieno");
    for (const f of grafico.segnaposti.fasce) {
      const inizio = dentro(f.da_ms);
      g.fillRect(inizio, alta, Math.max(2, dentro(f.a_ms) - inizio), SEGNAPOSTO_ALTO);
      const fascia = Math.floor((inizio - SINISTRA) / FASCIA_NOMI);
      if (!fasceNomi.has(fascia)) fasceNomi.set(fascia, []);
      fasceNomi.get(fascia).push({ x: inizio, w: g.measureText(f.n).width, label: f });
    }
    /* I segnaposti sono fitti e la funzione comune raggruppa a catena: a fasce, i numeri
       restano distribuiti, ciascuno dentro la sua. */
    nomi = [...fasceNomi].flatMap(([fascia, items]) => window.etichette(
      items,
      Math.min(SINISTRA + largo, SINISTRA + (fascia + 1) * FASCIA_NOMI - 8),
      (n) => g.measureText(String(n)).width + 14,
    ));
    const riga = alta + SEGNAPOSTO_ALTO + 9;
    g.strokeStyle = g.fillStyle = colore("--testo");
    g.lineWidth = 1;
    for (const { left, w, labels } of nomi) {
      if (labels.length === 1) {
        g.fillText(labels[0].n, left, riga);
        continue;
      }
      g.beginPath();
      g.roundRect(left + 0.5, riga - 8, w - 1, 16, 8);
      g.stroke();
      g.textAlign = "center";
      g.fillText(String(labels.length), left + w / 2, riga + 1);
      g.textAlign = "left";
    }
  }

  /* Il numero sotto il mouse, nella riga dei nomi. */
  function numero(evento) {
    const box = tela.getBoundingClientRect();
    const [qui, alto] = [evento.clientX - box.left, evento.clientY - box.top];
    if (alto <= SEGNAPOSTO_DA + SEGNAPOSTO_ALTO || alto > ALTO) return null;
    return nomi.find((n) => n.labels.length > 1 && qui >= n.left && qui <= n.left + n.w) ?? null;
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
    return [da, Math.max(da + 2, x(f.a_ms))];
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
    strati.tipo.hidden = !vicino && !gruppo;
    strati.tipo.classList.toggle("chip-elenco", Boolean(gruppo));
    if (strati.tipo.hidden) return;
    const descrivi = (f) => `${f.tipo[0].toUpperCase()}${f.tipo.slice(1)}, ${f.durata}`;
    let testo, centro;
    if (gruppo) {
      const righe = gruppo.labels.slice(0, ELENCATI).map((f) => `${f.n} - ${descrivi(f)}`);
      const altri = gruppo.labels.length - righe.length;
      testo = [...righe, ...(altri > 0 ? [`e altri ${altri}: ingrandisci per vederli`] : [])].join("\n");
      centro = gruppo.left + gruppo.w / 2;
    } else {
      testo = descrivi(vicino);
      const [da, a] = estremi(vicino);
      centro = (da + a) / 2;
    }
    scrivi(strati.tipo, testo);
    const meta = strati.tipo.offsetWidth / 2;
    strati.tipo.style.top = `${gruppo ? ALTO : SEGNAPOSTO_DA + SEGNAPOSTO_ALTO}px`;
    strati.tipo.style.left = `${Math.max(0, Math.min(tela.clientWidth - 2 * meta, centro - meta))}px`;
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
    scelto = ridisegna ? Math.max(grafico.da_ms, Math.min(grafico.a_ms - 1, Math.round(ms))) : ms;
    disegnaSopra();
  }

  Object.assign(vistaGrafico, {
    disegnato: () => grafico,
    finestra: () => finestra,
    punto: () => scelto,
    istante: timeAt,
    largo,
    dentro: (tela, evento) => {
      const x = evento.clientX - tela.getBoundingClientRect().left - SINISTRA;
      return x >= 0 && x <= largo(tela);
    },
    zoom: vai,
    sposta,
    fissa,
    libera: () => {
      scelto = null;
      disegnaSopra();
    },
    passa: (ms, evento) => {
      sopra = ms;
      gruppo = ms === null ? null : numero(evento);
      vicino = ms === null || gruppo ? null : segnetto(evento);
      disegnaSopra();
    },
    seleziona: (tratto) => {
      selezione = tratto;
      disegnaSopra();
    },
    /* Il clic: con la nota aperta ne scrive l'ora, senza fissare il punto; altrimenti lo fissa. */
    scegli: (ms, evento) => {
      if (!grafico || vistaGrafico.trascinato?.(ms, null, grafico.a_ms)) return;
      /* Un clic accanto a una fascia sottile la prende: il punto va al suo istante più vicino. */
      const f = evento ? segnetto(evento) : null;
      fissa(f ? Math.max(f.da_ms, Math.min(f.a_ms - 1, ms)) : ms);
    },
    /* Invio: come il clic sul punto fissato, o al centro se non c'è. */
    invio: () => vistaGrafico.scegli(punto()),
    /* Maiusc e frecce: 1/100 della vista, almeno 1 s, senza uscirne. */
    passo: (verso) => fissa(punto() + verso * Math.max(1000, Math.round(durata() / 100))),
    notteIntera: () => notte && vai(notte[0], Infinity),
  });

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
