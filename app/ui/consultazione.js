"use strict";

/* Le schermate di Consultazione: elenco, importazione e i grafici della sessione aperta.
   I conti li fa Rust: qui si disegna.
   paint, timeAt e il ridisegno per larghezza e tema vengono da PolarPAP. */

/* Ciò che gli strumenti della notte e i gesti chiedono al grafico. Gli strumenti vi mettono
   `bozza`, i tratti della prova in scelta (`null` se non si sta scegliendo), `primo`, l'inizio in
   attesa della fine, `scelta`, chiamata con ogni punto scelto per la prova, `apriNota`, `trascinato`, che si prende un
   clic o un trascinamento per la nota o la prova, e `trascinata`, ciò che è finito nella nota. */
const vistaGrafico = {};

(() => {
  /* Margini del disegno attorno alla parte coi dati. */
  const SINISTRA = 56;
  const DESTRA = 24;
  const ALTO = 10;
  const ALTEZZA = 240;
  const ASSE = 46;
  const NOTA_ALTA = 24; /* la fascia di una nota: solo in alto, sotto restano i difetti */
  const CONTRAZIONE_ALTA = 20; /* la fascia di una contrazione, subito sotto quella delle note */
  const MINIMA = 10_000; /* la vista più stretta */
  const RIGA = 600_000; /* la vista a cui porta un'ora della tabella */

  const tela = $("cons-grafico");
  const normalizzata = $("norm-grafico");
  const riquadro = $("cons-riquadro");
  let inImporta = false;
  let inGrafico = false;
  let apertura = null; /* il numero della sessione aperta che la pagina mostra */
  let sessioni = null; /* l'ultimo elenco letto */
  let caricata = null; /* l'apertura che i grafici e gli strumenti mostrano */
  let grafico = null;
  /* Gli estremi `[da, a]`: la notte intera, la vista chiesta e quelle di prima degli ingrandimenti. */
  let notte = null;
  let finestra = null;
  let storia = [];
  let mostrati = null; /* la vista e la storia di ciò che è disegnato: un errore le rimette */
  let inCorso = false;
  let daRifare = false;
  let erroreZoom = false;
  let scelto = null; /* il punto fissato con clic o tastiera */
  let sopra = null; /* l'istante sotto il mouse */
  let selezione = null; /* il tratto che si sta trascinando */
  let letto = null; /* l'ultimo valore arrivato, con la sua domanda */
  let chiedendo = false;
  let ricalcoli = 0; /* cambia quando note o prova cambiano i valori */
  let richiesta = 0; /* cambia con la sessione: le risposte di quella di prima si scartano */
  let richiestaElenco = 0;
  let larghezzaDisegnata = 0;

  const bozza = () => vistaGrafico.bozza?.() ?? null;

  function mostra() {
    const inProva = bozza() !== null;
    const inNotte = !inImporta && inGrafico;
    $("area-importazione").hidden = !inImporta;
    $("area-consultazione").hidden = inImporta;
    const vuoto = sessioni && !sessioni.errore && sessioni.sessioni.length === 0;
    $("cons-grafico-vista").hidden = !inNotte;
    $("cons-elenco").hidden = inGrafico || !sessioni || vuoto;
    $("cons-vuoto").hidden = inGrafico || !vuoto;
    /* Scegliendo la prova le note non si toccano. */
    $("voci").hidden = inProva;
    $("regola").hidden = inProva;
    $("nota-comando").hidden = inProva;
    $("rev-note").hidden = !inNotte || inProva;
    /* La revisione si nasconde da sé quando non c'è niente da rivedere. */
    $("rivedi-apri").classList.toggle("fuori", inProva);
    $("rev-contrazioni").classList.toggle("fuori", !inNotte || inProva);
    $("rev-prova").hidden = !inNotte || !inProva;
    $("prova-aiuto").hidden = !inProva;
    /* Un testo nascosto si leggerebbe lo stesso: fuori dalla scelta il legame si toglie. */
    if (inProva) riquadro.setAttribute("aria-describedby", "prova-aiuto");
    else riquadro.removeAttribute("aria-describedby");
    $("prova-legenda").hidden = !inProva;
    $("prova-stato").hidden = inProva;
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
    return [nome, s.durata, s.contrazioni, s.normalizzazione, comando];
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
      tabella(["Sessione", "Durata", "Contrazioni", "Normalizzazione", "Azioni"], sessioni.sessioni.map(riga)),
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
    scelto = sopra = selezione = letto = null;
    notte = finestra = mostrati = null;
    storia = [];
    daRifare = false;
    mostraErroreZoom(null);
    disegnaZoom();
    $("cons-intervallo").textContent = "";
    $("cons-punto").textContent = "";
    disegnaSopra();
    $("cons-buchi").hidden = true;
    for (const id of ["norm-avviso", "senza-riposo"]) $(id).hidden = true;
    $("norm-metodo").textContent = "";
    $("norm-riassunto").textContent = "";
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
      const chiesta = { finestra, storia };
      larghezzaDisegnata = tela.clientWidth;
      let nuovo;
      try {
        nuovo = await invoke("grafico", { finestra: chiesta.finestra, colonne: colonne() });
      } catch (e) {
        if (mia !== richiesta || daRifare) continue;
        /* Resta la vista di prima. */
        if (mostrati) ({ finestra, storia } = mostrati);
        mostraErroreZoom(String(e));
        if (grafico) disegnaGrafico();
        continue;
      }
      if (mia !== richiesta) continue;
      grafico = nuovo;
      const disegnata = [grafico.da_ms, grafico.a_ms];
      notte ??= disegnata;
      if (finestra === chiesta.finestra) finestra = disegnata;
      mostrati = { finestra: disegnata, storia: chiesta.storia };
      if (erroreZoom) mostraErroreZoom(null);
      disegnaGrafico();
    }
    inCorso = false;
  }

  const intera = () => !finestra || finestra[1] - finestra[0] >= notte[1] - notte[0];

  /* La vista lunga `larga` da `da`, dentro la notte. `ricorda`: è un ingrandimento, non uno spostamento. */
  function vai(da, larga, ricorda = true) {
    if (!finestra) return false;
    const lunga = Math.min(notte[1] - notte[0], Math.max(MINIMA, Math.round(larga)));
    const inizio = Math.max(notte[0], Math.min(notte[1] - lunga, Math.round(da)));
    if (inizio === finestra[0] && inizio + lunga === finestra[1]) return false;
    if (ricorda) storia = [...storia, finestra].slice(-50);
    finestra = [inizio, inizio + lunga];
    carica();
    return true;
  }

  function annulla() {
    if (!storia.length) return;
    finestra = storia.at(-1);
    storia = storia.slice(0, -1);
    carica();
  }

  /* L'80 per cento dalla vista chiesta, non da quella disegnata: premendo in fretta nessun passo si perde. */
  function sposta(verso) {
    if (!finestra) return;
    const lunga = finestra[1] - finestra[0];
    vai(finestra[0] + (verso === "indietro" ? -0.8 : 0.8) * lunga, lunga, false);
  }

  const sceltaDurata = () => document.querySelector('[data-durata][aria-pressed="true"]')
    ?? document.querySelector('[data-durata="notte"]');

  /* Le durate e, sulla vista ingrandita, la riga dello zoom. */
  function disegnaZoom() {
    const attivo = document.activeElement;
    const tutta = intera();
    for (const nodo of document.querySelectorAll("[data-durata]")) {
      const larga = Number(nodo.dataset.durata) || null; /* `null`: la notte intera */
      nodo.setAttribute("aria-pressed", String(Boolean(finestra) && (tutta ? !larga : finestra[1] - finestra[0] === larga)));
      nodo.disabled = !grafico || larga > grafico.notte_ms;
    }
    $("cons-zoom").hidden = tutta;
    $("cons-indietro").disabled = !grafico?.indietro;
    $("cons-avanti").disabled = !grafico?.avanti;
    $("cons-annulla-zoom").disabled = !storia.length;
    /* Un pulsante che sparisce o si spegne lascia il fuoco a quello accanto. */
    if ($("cons-zoom").contains(attivo) && (tutta || attivo.disabled)) {
      const altro = [$("cons-indietro"), $("cons-avanti")].find((nodo) => !nodo.disabled);
      (!tutta && altro ? altro : sceltaDurata()).focus();
    }
  }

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
  vistaGrafico.vai = (ms) => {
    fissa(ms, false);
    if (!vai(ms - RIGA / 2, RIGA) && grafico) disegnaGrafico();
    tela.scrollIntoView({ block: "nearest" });
  };
  vistaGrafico.ricarica = () => {
    ricalcoli++;
    carica();
  };
  /* 30 secondi di segnale attorno al tratto; uno più lungo si vede tutto, con 5 s per parte. */
  vistaGrafico.inquadra = (da, a) => {
    const larga = Math.max(30_000, a - da + 10_000);
    if (!vai((da + a - larga) / 2, larga) && grafico) disegnaGrafico();
    tela.closest(".ap-scheda").scrollIntoView({ block: "start" });
  };
  /* Con i decimi: un tratto di mezzo secondo non ha due ore uguali. */
  vistaGrafico.ora = (ms) => (grafico ? ora(ms, true) : "");
  vistaGrafico.aggiorna = () => {
    mostra();
    if (grafico) disegnaGrafico();
  };

  function disegnaGrafico() {
    const attivo = document.activeElement;
    disegnaZoom();
    $("cons-intervallo").textContent = grafico.vedi.replace("Stai vedendo: d", "D").replace(/\.$/, "");
    $("cons-buchi").hidden = !grafico.buchi;
    $("cons-buchi").textContent = grafico.buchi
      ? `${grafico.buchi} Restano vuoti: niente linea a zero e niente valori inventati.`
      : "";
    $("cons-nessuno").hidden = grafico.tratti.length > 0;
    const riposo = grafico.riposo.length
      ? " La linea tratteggiata orizzontale sull'originale è il riposo stimato: il 10° percentile su 60 s dei soli campioni buoni."
      : "";
    $("legenda").textContent = `Su entrambi i grafici: C1, C2... per le contrazioni (riquadro tratteggiato con "?" se da rivedere, pieno se confermata), fasce grigie D1, D2... per i difetti, N1, N2... per le note, triangoli sull'asse per i marcatori.${riposo} I campioni difettosi possono uscire dal bordo.`;
    const marcatori = grafico.marcatori.length;
    let segni = "";
    if (grafico.difetti.length) {
      segni += ` Difetti in vista: ${grafico.difetti.map(etichettaDifetto).join(", ")}.`;
    }
    if (grafico.contrazioni.length && !bozza()) {
      const dette = grafico.contrazioni.map((c) => `${c.n} ${c.confermata ? "confermata" : "da rivedere"}`);
      segni += ` Contrazioni in vista: ${dette.join(", ")}.`;
    }
    if (grafico.note.length && !bozza()) segni += ` Note in vista: ${grafico.note.map((n) => n.n).join(", ")}.`;
    tela.setAttribute(
      "aria-label",
      `Segnale originale in mV. ${grafico.vedi} Marcatori in vista: ${marcatori}.${segni}${
        grafico.riposo.length ? " La linea tratteggiata orizzontale è il riposo stimato." : ""
      }`,
    );
    const normalizzato = grafico.normalizzato;
    $("norm-titolo").textContent = normalizzato.titolo;
    $("norm-avviso").hidden = !normalizzato.avviso;
    $("norm-avviso").textContent = normalizzato.avviso ?? "";
    $("senza-riposo").hidden = !normalizzato.vuoto;
    $("senza-riposo").textContent = normalizzato.vuoto ?? "";
    const metodo = normalizzato.metodo.replace("volte", "Volte");
    $("norm-metodo").textContent = $("norm-riassunto").textContent = metodo;
    const vuoto =
      normalizzato.vuoto ??
      (grafico.tratti.length && !normalizzato.tratti.length
        ? "Nessun valore normalizzato in questo tratto: il segnale è difettoso."
        : null);
    $("norm-vuoto").hidden = !vuoto;
    $("norm-vuoto").textContent = vuoto ?? "";
    normalizzata.setAttribute(
      "aria-label",
      `${normalizzato.titolo}${normalizzato.vuoto ? "" : `, in ${normalizzato.unita}`}. ${grafico.vedi} Marcatori in vista: ${marcatori}.${segni}`,
    );
    dipingi();
    /* Un pulsante appena spento perde il fuoco: passa al grafico. */
    if (attivo?.disabled && document.activeElement === document.body) riquadro.focus();
  }

  const etichettaDifetto = (d) => (d.nome ? `${d.n} ${d.nome}` : d.n);

  /* I due grafici hanno lo stesso asse del tempo, difetti, note, marcatori e punto fissato. */
  function dipingi() {
    if (!grafico) return;
    const { scala, tratti, unita } = grafico.normalizzato;
    pittura(tela, { scala: grafico.scala, tratti: grafico.tratti, etichetta: String, originale: true });
    pittura(normalizzata, { scala, tratti, etichetta: (v) => `${v} ${unita}`, originale: false });
    disegnaSopra();
  }

  function pittura(tela, { scala, tratti, etichetta, originale }) {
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
    g.font = `13px ${css.fontFamily}`;

    const largo = larghezza - SINISTRA - DESTRA;
    const x = (ms) => SINISTRA + ((ms - grafico.da_ms) / (grafico.a_ms - grafico.da_ms)) * largo;
    const basso = scala[0] ?? 0;
    const alto = scala.at(-1) ?? 1;
    const y = (v) => ALTO + ALTEZZA - 6 - ((v - basso) / (alto - basso)) * (ALTEZZA - 12);
    const linea = (x1, y1, x2, y2) => {
      g.beginPath();
      g.moveTo(x1, y1);
      g.lineTo(x2, y2);
      g.stroke();
    };

    g.fillStyle = colore("--superficie-quieta");
    g.fillRect(SINISTRA, ALTO, largo, ALTEZZA);
    /* Le fasce di difetti e note stanno sotto griglia e curva. Scegliendo la prova le note
       lasciano il posto ai tratti. */
    const prova = bozza();
    const note = prova ? [] : grafico.note;
    const dentro = (ms) => Math.max(SINISTRA, Math.min(SINISTRA + largo, x(ms)));
    /* I difetti a tutta altezza; le note sopra, ma solo in alto. */
    const difetti = grafico.difetti;
    g.fillStyle = colore("--dato-passato");
    for (const d of difetti) {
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
      g.fillText(etichetta(v), SINISTRA - 6, y(v));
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
    g.strokeStyle = g.fillStyle = css.color;
    g.lineWidth = 1.2;
    g.lineJoin = "round";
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

    /* Il riposo, solo sull'originale. La linea si interrompe dove ricomincia un tratto della curva. */
    if (originale) {
      const inizi = new Set(tratti.map((tratto) => tratto[0][0]));
      g.strokeStyle = colore("--testo");
      g.lineWidth = 1.5;
      g.setLineDash([6, 4]);
      g.beginPath();
      for (const [ms, mv] of grafico.riposo) {
        if (inizi.has(ms)) g.moveTo(x(ms), y(mv));
        else g.lineTo(x(ms), y(mv));
      }
      g.stroke();
      g.setLineDash([]);
    }
    g.restore();

    /* I numeri dei difetti, in basso per non coprire quelli delle note. */
    g.fillStyle = colore("--testo");
    g.textAlign = "left";
    g.textBaseline = "bottom";
    /* Gli elettrodi staccati hanno il nome, su una riga loro: un numero vicino non lo copre. */
    const preso = [0, 0];
    for (const d of difetti) {
      const testo = etichettaDifetto(d);
      const riga = d.nome ? 1 : 0;
      const largoTesto = g.measureText(testo).width;
      const qui = Math.min(dentro(d.da_ms) + 3, SINISTRA + largo - largoTesto);
      /* Numeri troppo vicini: resta il primo; tutti sono in tabella. */
      if (qui < preso[riga]) continue;
      g.fillText(testo, qui, ALTO + ALTEZZA - 2 - riga * 16);
      preso[riga] = qui + largoTesto + 4;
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

    /* Le contrazioni: piene le confermate, a tratteggio e con "?" quelle da rivedere. */
    let finita = 0;
    g.lineWidth = 1.5;
    g.textAlign = "left";
    g.textBaseline = "middle";
    for (const c of prova ? [] : grafico.contrazioni) {
      const testo = c.confermata ? c.n : `${c.n}?`;
      const inizio = dentro(c.da_ms);
      const fascia = Math.max(2, dentro(c.a_ms) - inizio);
      const alto = ALTO + NOTA_ALTA + 2;
      g.strokeStyle = g.fillStyle = colore("--accento-pieno");
      if (c.confermata) g.fillRect(inizio, alto, fascia, CONTRAZIONE_ALTA);
      g.setLineDash(c.confermata ? [] : [3, 3]);
      g.strokeRect(inizio, alto, fascia, CONTRAZIONE_ALTA);
      g.setLineDash([]);
      const largoTesto = g.measureText(testo).width;
      const qui = Math.min(inizio + 3, SINISTRA + largo - largoTesto);
      /* Numeri troppo vicini: resta il primo; tutti sono in tabella. */
      if (qui < finita) continue;
      /* Sotto la fascia: si legge anche quando la fascia è stretta. */
      g.fillStyle = colore("--testo");
      g.fillText(testo, qui, alto + CONTRAZIONE_ALTA + 9);
      finita = qui + largoTesto + 4;
    }

    /* I tratti della prova: riquadri tratteggiati; dell'inizio in attesa solo il bordo. */
    if (prova) {
      g.strokeStyle = g.fillStyle = colore("--testo");
      g.lineWidth = 1.5;
      g.setLineDash([3, 2]);
      prova.forEach(([da, a], i) => {
        if (a <= grafico.da_ms || da >= grafico.a_ms) return;
        g.strokeRect(dentro(da), ALTO + 1, Math.max(2, dentro(a) - dentro(da)), ALTEZZA - 2);
        g.fillText(`P${i + 1}`, dentro(da) + 3, ALTO + 3);
      });
      const primo = vistaGrafico.primo();
      if (visibile(primo)) linea(x(primo), ALTO, x(primo), ALTO + ALTEZZA);
      g.setLineDash([]);
    }
  }

  const largo = (tela) => tela.clientWidth - SINISTRA - DESTRA;

  function timeAt(tela, evento, disegnato) {
    const quota = (evento.clientX - tela.getBoundingClientRect().left - SINISTRA) / largo(tela);
    return disegnato.da_ms + Math.max(0, Math.min(1, quota)) * (disegnato.a_ms - disegnato.da_ms);
  }

  /* Cursore, valore, ora e selezione sono elementi sopra i canvas: muovere il mouse non li ridisegna. */
  const strati = [tela, normalizzata].map((tela) => {
    const aggiungi = (nome) => {
      const nodo = el("div", undefined, nome);
      nodo.hidden = true;
      nodo.setAttribute("aria-hidden", "true");
      tela.parentElement.append(nodo);
      return nodo;
    };
    return {
      tela,
      nota: aggiungi("bozza"),
      zoom: aggiungi("ingrandisci"),
      linea: aggiungi("cursore"),
      valore: aggiungi("chip"),
      orario: aggiungi("chip chip-ora"),
    };
  });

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

  const numero = (v) => v.toLocaleString("it-IT", { maximumFractionDigits: 1, useGrouping: false });

  /* I due valori da scrivere; `null` finché non sono arrivati. */
  function valori(ms) {
    if (!risposta(ms) || letto.valore === undefined) return null;
    const { mv, normalizzato } = letto.valore ?? {};
    return [
      mv === undefined ? "non disponibile" : `${mv} mV`,
      normalizzato === undefined || normalizzato === null
        ? "non disponibile"
        : `${numero(normalizzato)} ${grafico.normalizzato.unita}`,
    ];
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
    if (letti) scrivi(testo, `Punto alle ${ora(scelto)}: originale ${letti[0]}, normalizzato ${letti[1]}`);
  }

  function disegnaSopra() {
    const ms = mostrato();
    const letti = ms === null ? null : valori(ms);
    const scritta = bozza() === null ? (vistaGrafico.trascinata?.() ?? null) : null;
    strati.forEach(({ tela, nota, zoom, linea, valore, orario }, i) => {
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
      if (ms === null) return;
      const qui = x(ms);
      Object.assign(linea.style, { left: `${qui}px`, top: `${ALTO}px`, height: `${ALTEZZA}px` });
      scrivi(orario, ora(ms));
      scrivi(valore, letti?.[i] ?? "");
      /* Centrate sulla linea, ma dentro il grafico: il valore in alto, l'ora in basso. */
      for (const [chip, alto] of [[valore, ALTO + 2], [orario, ALTO + ALTEZZA + 1]]) {
        chip.style.top = `${alto}px`;
        const meta = chip.offsetWidth / 2;
        chip.style.left = `${Math.max(0, Math.min(tela.clientWidth - 2 * meta, qui - meta))}px`;
      }
    });
    annuncia();
    chiedi();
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
    passa: (ms) => {
      sopra = ms;
      disegnaSopra();
    },
    seleziona: (tratto) => {
      selezione = tratto;
      disegnaSopra();
    },
    /* Il clic: scegliendo la prova ne fa un estremo; con la nota aperta ne scrive l'ora, senza
       fissare il punto; altrimenti fissa il punto. */
    scegli: (ms) => {
      if (!grafico) return;
      if (bozza()) {
        fissa(ms);
        vistaGrafico.scelta(scelto);
      } else if (!vistaGrafico.trascinato?.(ms, null, grafico.a_ms)) {
        fissa(ms);
      }
    },
    /* Invio: come il clic sul punto fissato, o al centro se non c'è. */
    invio: () => vistaGrafico.scegli(punto()),
    /* Maiusc e frecce: 1/100 della vista, almeno 1 s, senza uscirne. */
    passo: (verso) => fissa(punto() + verso * Math.max(1000, Math.round(durata() / 100))),
    notteIntera: () => notte && vai(notte[0], Infinity),
  });

  for (const nodo of document.querySelectorAll("[data-durata]")) {
    nodo.addEventListener("click", () => {
      if (!grafico) return;
      const larga = Number(nodo.dataset.durata);
      /* Si centra sul punto, se si vede, altrimenti sul centro. */
      if (larga) vai(punto() - larga / 2, larga);
      else vai(notte[0], Infinity);
    });
  }
  $("cons-indietro").addEventListener("click", () => sposta("indietro"));
  $("cons-avanti").addEventListener("click", () => sposta("avanti"));
  $("cons-annulla-zoom").addEventListener("click", annulla);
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

  /* Nuovo disegno quando cambia la larghezza (anche al ritorno sulla vista) o il tema. */
  new ResizeObserver(() => {
    const larghezza = tela.clientWidth;
    if (grafico && larghezza && larghezza !== larghezzaDisegnata) carica();
  }).observe(tela);
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", dipingi);
})();
