"use strict";

/* La notte aperta: dati, tabella, segnaposti cancellati e ripristinati, moduli e conferma.
   Ore e tratti li controlla Rust. */

(() => {
  const conferma = $("nota-conferma");
  let elenco = null; /* le ultime voci lette */
  let filtro = "tutto";
  let inModifica = null; /* l'identificativo della nota nel modulo; `null` se è nuova */
  let daRimuovere = null;
  let dopoRimozione = null;
  let quale = {}; /* "prima" o "seconda", per `inizio` e `fine` */
  let chiesto = null; /* il campo di cui si chiede quale volta */
  let sessione = 0; /* le risposte per una sessione di prima si scartano */
  let occupato = false;
  let trascinata = null; /* il tratto `[da, a]` scelto sul grafico per la nota aperta */
  let ancora = null; /* il tratto `{da, a}` accanto a cui sta la finestrella */
  const RIGHE = 500; /* le righe della tabella; Rust manda i primi 500 segnaposti di ogni tipo */
  const TIPI = ["punta", "breve", "lunga"]; /* nell'ordine di `elenco.tipi` */
  let tipoColonna = "lunga";
  let voceScelta = null; /* la chiave della riga scelta nella colonna */
  let inColonna = []; /* le voci della colonna, in ordine di ora */
  let disegnata = {}; /* di che cosa è fatta la colonna a video */
  let puntoVisto = null;
  let scegliendo = false; /* il punto lo sta fissando la colonna */

  /* La finestrella accanto al cursore è comune a PolarPAP: qui ciò che si salva. */
  const finestra = window.annota($("finestrella"), {
    choices: ["Artefatto", "Picco", "Nota", "Sveglia"].map((label) => ({ label })),
    placeholder: "Movimento del massetere, artefatto...",
    submit: () => salva(),
    /* "Annulla" lascia la bozza; Esc, che si preme di riflesso, prima chiede. */
    cancel: (conEsc) => {
      if (!conEsc || !finestra.dirty()) return lascia();
      $("bozza-conferma").returnValue = "";
      $("bozza-conferma").showModal();
    },
    /* Un'ora riscritta si richiede da capo. */
    edited: (nome) => {
      if (nome === "nota") return;
      delete quale[nome];
      segna(null);
    },
  });
  /* In EMGPAP la nota ha sempre un testo, di 200 caratteri al massimo. */
  const testo = finestra.element.querySelector("textarea");
  testo.maxLength = 200;
  testo.parentElement.firstChild.textContent = "Nota";
  const volte = finestra.element.querySelectorAll('input[type="radio"]');

  function colloca() {
    if (finestra.isOpen() && ancora) finestra.place(vistaGrafico.dove(ancora.da, ancora.a));
  }
  vistaGrafico.colloca = colloca;
  window.addEventListener("resize", colloca);

  /* Nella finestrella se è aperta, altrimenti sopra il navigatore. */
  function errore(messaggio) {
    const dentro = finestra.isOpen();
    finestra.error(dentro ? messaggio ?? "" : "");
    $("nota-errore").textContent = dentro ? "" : messaggio ?? "";
    $("nota-errore").hidden = dentro || !messaggio;
    if (dentro) colloca();
    else if (messaggio) $("nota-errore").scrollIntoView({ block: "nearest" });
  }

  /* Con la finestrella aperta non si inizia un'altra nota: si perderebbe la bozza. */
  function comandi() {
    for (const nodo of document.querySelectorAll('[data-fuoco^="modifica "]')) nodo.hidden = finestra.isOpen();
    annotaAlle();
  }

  /* "Annota", nel navigatore, si accende con un punto fissato, se si può scrivere. */
  vistaGrafico.annotabile = () => Boolean(elenco) && !elenco.guasto && !finestra.isOpen();

  function annotaAlle() {
    const nascosto = (vistaGrafico.punto?.() ?? null) === null || !vistaGrafico.annotabile();
    if (nascosto && document.activeElement === $("annota")) $("cons-riquadro").focus({ preventScroll: true });
    vistaGrafico.naviga?.();
  }

  /* Gli istanti di "<" e ">" in tutta la notte: i segnaposti del filtro, non cancellati, le
     note e i marcatori. */
  vistaGrafico.istanti = () => [
    ...(elenco?.istanti ?? []).filter(([, tipo]) => tipoColonna === "tutte" || tipo === tipoColonna).map(([ms]) => ms),
    ...(elenco?.voci ?? []).filter((v) => v.genere !== "segnaposto").map((v) => v.inizio_ms),
  ];

  /* La fascia sul grafico dice quale tratto è finito negli orari. */
  function segna(tratto) {
    if (trascinata === tratto) return;
    trascinata = tratto;
    vistaGrafico.aggiorna();
  }

  /* Gli orari scelti sul grafico, a secondi interi, senza superare `limite`, la fine della vista.
     `a` è `null` per un clic: un istante. */
  function secondi(da, a, limite) {
    const ultimo = Math.floor((limite - 1) / 1000);
    const inizio = Math.min(ultimo, Math.floor(da / 1000));
    const fine = a === null ? inizio : Math.min(Math.floor(limite / 1000), Math.ceil(a / 1000));
    return {
      inizio: vistaGrafico.orario(inizio * 1000),
      fine: fine > inizio ? vistaGrafico.orario(fine * 1000) : "",
      tratto: [inizio * 1000, fine * 1000],
    };
  }

  function orari(da, a, limite) {
    const scelti = secondi(da, a, limite);
    finestra.set(scelti);
    quale = {};
    errore(null);
    ancora = { da: scelti.tratto[0], a: scelti.tratto[1] };
    segna(scelti.tratto);
    colloca();
  }

  function chiudiModulo() {
    finestra.close();
    ancora = null;
    segna(null);
    inModifica = null;
    quale = {};
    errore(null);
    comandi();
  }

  function lascia() {
    chiudiModulo();
    $("cons-riquadro").focus({ preventScroll: true });
  }

  /* `nota` assente: una nuova, all'ora `ms` o sul tratto `scelti`. */
  function apriModulo(nota, ms, scelti) {
    chiudiModulo();
    inModifica = nota?.id ?? null;
    const disegnata = nota && vistaGrafico.disegnato()?.note.find((n) => n.n === nota.n);
    ancora = scelti
      ? { da: scelti.tratto[0], a: scelti.tratto[1] }
      : { da: disegnata?.da_ms ?? nota?.inizio_ms ?? ms, a: disegnata?.a_ms ?? null };
    finestra.open({
      title: nota ? "Modifica nota" : "Nuova nota",
      inizio: nota?.inizio ?? scelti?.inizio ?? vistaGrafico.orario(ms),
      fine: (nota ? nota.fine : scelti?.fine) ?? "",
      nota: nota?.dettaglio ?? "",
    });
    if (scelti) segna(scelti.tratto);
    comandi();
    colloca();
    finestra.focus();
  }

  function erroreSegnaposto(testo, dove) {
    for (const id of ["voci-errore", "colonna-errore"]) {
      $(id).textContent = id === dove ? (testo ?? "") : "";
      $(id).hidden = id !== dove || !testo;
    }
    if (testo) $(dove).scrollIntoView({ block: "nearest" });
  }

  /* `comando`: "cancella" o "ripristina". L'errore si vede in `dove`, accanto a dove si è premuto. */
  async function segnaposto(comando, tratto, dove) {
    if (occupato) return false;
    occupato = true;
    const mia = sessione;
    erroreSegnaposto(null, dove);
    let letto = null;
    try {
      letto = await invoke(comando, { tratto });
    } catch (e) {
      if (mia === sessione) erroreSegnaposto(String(e), dove);
    }
    occupato = false;
    if (mia !== sessione || !letto) return false;
    mostraVoci(letto);
    vistaGrafico.ricarica();
    return true;
  }

  function riga(v) {
    const vai = pulsante(v.inizio, `vai ${v.n}`, () => vistaGrafico.vai(v.inizio_ms));
    vai.setAttribute("aria-label", `Vai alle ${v.inizio} nel grafico: ${v.n}`);
    const azioni = el("div", undefined, "ap-comandi");
    if (v.id !== null && !elenco.guasto) {
      const modifica = pulsante("Modifica", `modifica ${v.id}`, () => apriModulo(v));
      modifica.setAttribute("aria-label", `Modifica ${v.n}`);
      const rimuovi = pulsante("Rimuovi", `rimuovi ${v.id}`, () => chiedi(v));
      rimuovi.setAttribute("aria-label", `Rimuovi ${v.n}`);
      azioni.append(modifica, rimuovi);
    }
    if (v.tratto && !elenco.attivita_guasto) {
      const [testo, comando] = v.stato === "Cancellato" ? ["Ripristina", "ripristina"] : ["Cancella", "cancella"];
      const nome = v.stato === "Cancellato" ? `il segnaposto delle ${v.inizio}` : v.n;
      /* La riga sparisce e i numeri cambiano: il fuoco va al titolo della tabella. */
      const nodo = pulsante(testo, `${comando} ${v.tratto[0]}`, async () => {
        if (await segnaposto(comando, v.tratto, "voci-errore")) $("titolo-voci").focus();
      });
      nodo.setAttribute("aria-label", `${testo} ${nome}`);
      azioni.append(nodo);
    }
    return [vai, v.n, v.durata, el("span", v.dettaglio, "testo-nota"), v.stato, azioni];
  }

  /* "Tutto" lascia fuori i cancellati, che hanno il loro filtro. */
  function nelFiltro(v, quale) {
    const cancellato = v.stato === "Cancellato";
    if (quale === "cancellato") return cancellato;
    return !cancellato && (quale === "tutto" || v.genere === quale || v.tipo === quale);
  }

  /* Quante sono le voci di un filtro: dei segnaposti Rust manda solo i primi, e i totali. */
  function totale(quale) {
    if (quale === "segnaposto") return elenco.segnaposti;
    if (quale === "cancellato") return elenco.cancellati;
    if (TIPI.includes(quale)) return elenco.tipi[TIPI.indexOf(quale)];
    const lette = elenco.voci.filter((v) => nelFiltro(v, quale) && v.genere !== "segnaposto").length;
    return quale === "tutto" ? lette + elenco.segnaposti : lette;
  }

  function mostraVoci(letto = elenco) {
    elenco = letto;
    for (const nodo of document.querySelectorAll("[data-filtro]")) {
      const quale = nodo.dataset.filtro;
      nodo.setAttribute("aria-pressed", String(quale === filtro));
      /* Note illeggibili: non si sa quante sono. */
      const ignote = quale === "nota" && elenco?.guasto;
      nodo.textContent = `${nodo.dataset.nome} ${ignote ? "-" : elenco ? totale(quale) : 0}`;
    }
    const viste = (elenco?.voci ?? []).filter((v) => nelFiltro(v, filtro)).slice(0, RIGHE);
    $("tabella-voci").replaceChildren(
      ...(viste.length
        ? [tabella(["Inizio", "Voce", "Durata", "Dettaglio", "Stato", "Azioni"], viste.map(riga))]
        : []),
    );
    const altre = elenco ? totale(filtro) - viste.length : 0;
    $("voci-altre").hidden = altre <= 0;
    $("voci-altre").textContent = altre > 0 ? `La tabella si ferma alle prime ${viste.length} voci: ce ne sono altre ${altre}.` : "";
    $("voci-nessuna").hidden = !elenco || viste.length > 0;
    const senzaNote = elenco?.guasto && (filtro === "tutto" || filtro === "nota");
    $("voci-nessuna").textContent = senzaNote ? "Le note non si possono leggere." : "Non ci sono voci.";
    const quante = elenco ? totale("tutto") : 0;
    $("voci-riassunto").textContent = elenco ? `${quante} ${quante === 1 ? "voce" : "voci"}` : "";
    /* "12 (3 punte, 5 brevi, 4 lunghe)": il totale in grande, i tipi accanto. */
    const [quanti, tipi] = (elenco?.riepilogo ?? "").split(" (");
    $("notte-segnaposti").textContent = quanti;
    $("notte-tipi").textContent = tipi?.slice(0, -1) ?? "";
    $("attivita-guasto").textContent = elenco?.attivita_guasto ?? "";
    $("attivita-guasto").hidden = !elenco?.attivita_guasto;
    $("note-guasto").textContent = elenco?.guasto ?? "";
    $("note-guasto").hidden = !elenco?.guasto;
    comandi();
    colonna();
  }
  vistaGrafico.voci = mostraVoci;

  /* Le voci del tratto visibile: le fasce del grafico, che ci sono tutte (la tabella si ferma
     alle prime 500 per tipo), più note e marcatori, che il filtro non toglie. */
  function vociInColonna(grafico) {
    const fascia = (cancellata) => (f) => ({
      chiave: `s${f.da_ms}`, ms: f.da_ms, ora: f.inizio, tipo: f.tipo, fascia: f, cancellata,
    });
    const { fasce, cancellate } = grafico.segnaposti;
    const segnaposti = [...fasce.map(fascia(false)), ...cancellate.map(fascia(true))]
      .filter((v) => tipoColonna === "tutte" || v.tipo === tipoColonna || v.chiave === voceScelta);
    const altre = (elenco?.voci ?? []).filter((v) => (v.genere === "nota"
      ? grafico.note.some((n) => n.n === v.n)
      : v.genere === "marcatore" && grafico.marcatori.includes(v.inizio_ms)))
      .map((v) => ({ chiave: v.genere === "nota" ? `n${v.id}` : `m${v.inizio_ms}`, ms: v.inizio_ms, ora: v.inizio, tipo: v.genere, voce: v }));
    return [...segnaposti, ...altre].sort((a, b) => a.ms - b.ms);
  }

  const maiuscola = (testo) => testo[0].toUpperCase() + testo.slice(1);
  const rigaDi = (chiave) => $("colonna-righe").querySelector(`[data-chiave="${chiave}"]`);

  /* Si rifà solo se cambiano il tratto, le voci o il filtro. */
  function colonna() {
    const grafico = vistaGrafico.disegnato?.() ?? null;
    /* Una riga fuori dal filtro c'è solo finché è la scelta. */
    const manca = (voceScelta !== null && !rigaDi(voceScelta)) || inColonna.some((v) => v.fascia
      && tipoColonna !== "tutte" && v.tipo !== tipoColonna && v.chiave !== voceScelta);
    if (grafico === disegnata.grafico && elenco === disegnata.elenco && tipoColonna === disegnata.tipo && !manca) {
      marca();
      return;
    }
    disegnata = { grafico, elenco, tipo: tipoColonna };
    for (const nodo of document.querySelectorAll("[data-colonna]")) {
      nodo.setAttribute("aria-pressed", String(nodo.dataset.colonna === tipoColonna));
    }
    const righe = $("colonna-righe");
    /* Le righe si ricreano: il fuoco resta sulla stessa voce e sullo stesso pulsante. */
    const attivo = righe.contains(document.activeElement) ? document.activeElement : null;
    const chiave = attivo?.closest("li").dataset.chiave;
    inColonna = grafico && elenco ? vociInColonna(grafico) : [];
    righe.replaceChildren(...inColonna.map((v) => {
      const nodo = el("li", undefined, v.cancellata ? "voce-cancellata" : undefined);
      nodo.dataset.chiave = v.chiave;
      const scegli = el("button", undefined, "voce-riga");
      scegli.type = "button";
      scegli.append(el("span", v.ora), el("span", maiuscola(v.tipo)));
      if (v.cancellata) scegli.append(el("span", "cancellato", "solo-lettori"));
      scegli.addEventListener("click", () => scegliVoce(v));
      nodo.append(scegli, ...tasti(v));
      return nodo;
    }));
    /* I segnaposti che il filtro nasconde vanno in export lo stesso. */
    const nascosti = grafico && elenco
      ? grafico.segnaposti.fasce.length - inColonna.filter((v) => v.fascia && !v.cancellata).length
      : 0;
    $("colonna-altre").hidden = nascosti === 0;
    $("colonna-altre").textContent = nascosti === 1
      ? "Un altro segnaposto del tratto, fuori dal filtro, andrà comunque in export."
      : `Altri ${nascosti} segnaposti del tratto, fuori dal filtro, andranno comunque in export.`;
    $("colonna-conta").textContent = grafico && elenco ? `${inColonna.length} ${inColonna.length === 1 ? "voce" : "voci"}` : "";
    const vuota = !grafico || !elenco
      ? "In caricamento"
      : [inColonna.length ? "" : "Nessuna voce in questo tratto.", elenco.guasto ? "Le note non si possono leggere." : ""].join(" ").trim();
    $("colonna-vuota").textContent = vuota;
    $("colonna-vuota").hidden = !vuota;
    marca();
    if (!attivo) return;
    const riga = rigaDi(chiave);
    const stesso = (attivo.dataset.azione && riga?.querySelector(`[data-azione="${attivo.dataset.azione}"]`))
      || riga?.querySelector(".voce-riga");
    (stesso ?? $("colonna-titolo")).focus({ preventScroll: true });
  }

  /* La voce scelta, con i suoi pulsanti, tiene il posto nel giro del Tab. */
  function marca() {
    const righe = $("colonna-righe");
    const riga = voceScelta === null ? null : rigaDi(voceScelta);
    const nelGiro = riga ?? righe.firstElementChild;
    for (const li of righe.children) {
      for (const nodo of li.querySelectorAll("button")) nodo.tabIndex = li === nelGiro ? 0 : -1;
      const scegli = li.querySelector(".voce-riga");
      if (li === riga) scegli.setAttribute("aria-current", "true");
      else scegli.removeAttribute("aria-current");
    }
  }

  /* Il nome per esteso, anche al passaggio del mouse: un segno da solo non dice che cosa fa. */
  function azione(testo, nome, etichetta, fai) {
    const nodo = el("button", testo, "ap-btn voce-tasto");
    nodo.type = "button";
    nodo.dataset.azione = nome;
    nodo.setAttribute("aria-label", etichetta);
    nodo.title = etichetta;
    nodo.addEventListener("click", fai);
    return nodo;
  }

  /* La voce che prende il posto di quella tolta: la successiva, se c'è. */
  const accanto = (v) => inColonna[inColonna.indexOf(v) + 1] ?? inColonna[inColonna.indexOf(v) - 1];

  /* Il fuoco va alla voce vicina, senza muovere la vista. */
  function passaA(vicina) {
    if (vicina && rigaDi(vicina.chiave)) {
      scegliVoce(vicina);
      rigaDi(vicina.chiave).querySelector(".voce-riga").focus();
    } else {
      $("colonna-titolo").focus();
    }
  }

  const MATITA = "\u270E\uFE0E";
  const CROCE = "\u2715\uFE0E";
  const RECUPERA = "\u21BA";

  /* La nota si apre accanto al punto, fissato sulla voce. */
  function scriviNota(v, apri) {
    if (finestra.isOpen()) return finestra.focus();
    scegliVoce(v);
    apri();
  }

  /* La matita annota un segnaposto, che resta, o modifica una nota. La croce cancella un
     segnaposto, che si recupera dalla riga barrata, o rimuove una nota, con la conferma.
     I marcatori non hanno pulsanti. */
  function tasti(v) {
    if (v.fascia) {
      const { cancellabili } = vistaGrafico.disegnato().segnaposti;
      const nome = v.cancellata ? `il segnaposto delle ${v.ora}` : v.fascia.n;
      /* Il secondo clic di un doppio clic non disfa il primo. */
      const cambia = (comando) => (evento) => evento.detail > 1
        || segnaposto(comando, [v.fascia.da_ms, v.fascia.a_ms], "colonna-errore");
      if (v.cancellata) {
        if (!cancellabili) return [];
        return [el("span", undefined, "voce-vuota"), azione(RECUPERA, "stato", `Recupera ${nome}`, cambia("ripristina"))];
      }
      const annota = elenco.guasto ? el("span", undefined, "voce-vuota")
        : azione(MATITA, "annota", `Annota ${nome}`, () => scriviNota(v, () => {
          const { da_ms: da, a_ms: a } = v.fascia;
          apriModulo(undefined, da, secondi(da, a, Math.max(a, vistaGrafico.disegnato().a_ms)));
        }));
      return cancellabili ? [annota, azione(CROCE, "stato", `Cancella ${nome}`, cambia("cancella"))] : [annota];
    }
    if (v.tipo !== "nota" || v.voce.id === null || elenco.guasto) return [];
    const { n } = v.voce;
    return [
      azione(MATITA, "modifica", `Modifica ${n}`, () => scriviNota(v, () => apriModulo(v.voce))),
      azione(CROCE, "rimuovi", `Rimuovi ${n}`, (evento) => {
        /* Il secondo clic di un doppio clic non rimuove la voce che prende il posto. */
        if (evento.detail > 1) return;
        const vicina = accanto(v);
        chiedi(v.voce, () => passaA(vicina));
      }),
    ];
  }

  /* Fissa il punto sulla voce, senza cambiare la vista: l'elenco non cambia mentre lo si scorre.
     Di una voce iniziata prima del tratto visibile il punto va al bordo. */
  function scegliVoce(v) {
    voceScelta = v.chiave;
    scegliendo = true;
    vistaGrafico.fissa(v.ms);
    scegliendo = false;
    marca();
    rigaDi(v.chiave)?.scrollIntoView({ block: "nearest" });
  }

  /* Il punto fissato sul grafico sceglie la riga del suo segnaposto. */
  vistaGrafico.segui = () => {
    const punto = vistaGrafico.punto();
    if (punto === puntoVisto) return;
    annotaAlle();
    /* La vista sta ancora scorrendo fin lì: il punto conta come visto quando è disegnato. */
    const disegnato = vistaGrafico.disegnato();
    if (punto !== null && disegnato && (punto < disegnato.da_ms || punto >= disegnato.a_ms)) {
      puntoVisto = undefined;
      return;
    }
    puntoVisto = punto;
    if (scegliendo) return;
    const voce = elenco?.voci.find((v) => v.genere !== "segnaposto" && v.inizio_ms === punto);
    const fascia = punto === null
      ? null
      : vistaGrafico.disegnato()?.segnaposti.fasce.find((f) => punto >= f.da_ms && punto < f.a_ms);
    if (voce) voceScelta = voce.genere === "nota" ? `n${voce.id}` : `m${voce.inizio_ms}`;
    else voceScelta = fascia ? `s${fascia.da_ms}` : null;
    colonna();
    if (voceScelta !== null) rigaDi(voceScelta)?.scrollIntoView({ block: "nearest" });
  };
  vistaGrafico.disegnata = colonna;

  $("colonna-righe").addEventListener("keydown", (evento) => {
    const verso = { ArrowUp: -1, ArrowDown: 1 }[evento.key];
    if (!verso || evento.altKey || evento.ctrlKey || evento.metaKey) return;
    evento.preventDefault();
    const qui = inColonna.findIndex((v) => v.chiave === evento.target.closest("li")?.dataset.chiave);
    const prossima = inColonna[voceScelta === null ? qui : qui + verso];
    if (!prossima) return;
    scegliVoce(prossima);
    rigaDi(prossima.chiave).querySelector(".voce-riga").focus();
  });

  for (const nodo of document.querySelectorAll("[data-colonna]")) {
    nodo.addEventListener("click", () => {
      tipoColonna = nodo.dataset.colonna;
      /* Il filtro vale anche per la voce scelta: con il nuovo può non comparire. */
      voceScelta = null;
      colonna();
      /* "<" e ">" seguono lo stesso filtro. */
      vistaGrafico.naviga();
    });
  }

  for (const nodo of document.querySelectorAll("[data-filtro]")) {
    nodo.dataset.nome = nodo.textContent;
    nodo.addEventListener("click", () => {
      filtro = nodo.dataset.filtro;
      mostraVoci();
    });
  }

  function mostraDati(dati) {
    for (const [id, testo] of [
      ["notte-difetti", dati?.difetti],
      ["notte-non-usabile", dati?.non_usabile],
      ["notte-inizio", dati?.inizio],
      ["notte-origine", dati?.origine],
      ["notte-fuso", dati?.fuso],
      ["notte-originali", dati?.originali.join(", ")],
      ["notte-cartella", dati?.cartella],
    ]) {
      $(id).textContent = testo ?? "";
    }
  }

  /* Una lettura per una sessione di prima si scarta. */
  async function leggi(comando, mostraLetto) {
    const mia = sessione;
    try {
      const letto = await invoke(comando);
      if (mia === sessione) mostraLetto(letto);
    } catch (e) {
      if (mia === sessione) mostraErrore(String(e));
    }
  }

  /* L'elenco aggiornato dopo una scrittura; `null` se è fallita o la sessione è cambiata. */
  async function scrivi(comando, argomenti) {
    if (occupato) return null;
    occupato = true;
    const mia = sessione;
    errore(null);
    chiesto = null;
    let letto = null;
    let rifiuto = null;
    try {
      letto = await invoke(comando, argomenti);
    } catch (e) {
      rifiuto = e;
    }
    occupato = false;
    if (mia !== sessione) return null;
    if (rifiuto) {
      errore(rifiuto.testo ?? String(rifiuto));
      chiesto = rifiuto.chiedi ?? null;
    }
    return letto;
  }

  async function salva() {
    const valori = finestra.values();
    /* La risposta a "la prima o la seconda volta" vale per il campo chiesto. */
    if (chiesto && valori.volta) quale[chiesto] = valori.volta === 1 ? "prima" : "seconda";
    finestra.twice(false);
    finestra.lock(true);
    const letto = await scrivi("salva_nota", {
      id: inModifica,
      inizio: valori.inizio.trim(),
      fine: valori.fine.trim(),
      testo: valori.nota,
      qualeInizio: quale.inizio ?? null,
      qualeFine: quale.fine ?? null,
    });
    finestra.lock(false);
    if (!letto) {
      if (chiesto && finestra.isOpen()) {
        for (const scelta of volte) scelta.checked = false;
        finestra.twice(true);
        colloca();
        volte[0].focus();
      }
      return;
    }
    chiudiModulo();
    mostraVoci(letto);
    vistaGrafico.ricarica();
    $("cons-riquadro").focus();
  }

  /* `poi`: dove va il fuoco dopo la rimozione. */
  function chiedi(n, poi = () => $("titolo-voci").focus()) {
    daRimuovere = n.id;
    dopoRimozione = poi;
    $("nota-domanda").textContent = `Rimuovere la nota ${n.n} delle ${n.inizio}?`;
    /* Con Esc il valore resta quello di prima: si azzera. */
    conferma.returnValue = "";
    conferma.showModal();
  }

  conferma.addEventListener("close", async () => {
    if (conferma.returnValue !== "rimuovi") return;
    const id = daRimuovere;
    const letto = await scrivi("rimuovi_nota", { id });
    if (!letto) return;
    if (inModifica === id) chiudiModulo();
    mostraVoci(letto);
    vistaGrafico.ricarica();
    dopoRimozione();
  });

  $("bozza-conferma").addEventListener("close", () => {
    if ($("bozza-conferma").returnValue === "scarta") lascia();
    else if (finestra.isOpen()) finestra.focus();
  });
  /* Il doppio clic: ciò che si sta scrivendo resta. */
  vistaGrafico.apriNota = (ms) => {
    if (!elenco || elenco.guasto) return;
    if (finestra.isOpen()) return finestra.focus();
    apriModulo(undefined, ms);
  };
  vistaGrafico.trascinata = () => trascinata;
  /* Vero se il clic (`a` nullo) o il trascinamento è della nota. */
  vistaGrafico.trascinato = (da, a, limite) => {
    if (!finestra.isOpen()) return false;
    if (!occupato) orari(da, a, limite);
    return true;
  };

  document.addEventListener("notte", () => {
    leggi("dati", mostraDati);
    leggi("voci", mostraVoci);
  });
  document.addEventListener("sessione", () => {
    sessione++;
    if (conferma.open) conferma.close();
    if ($("bozza-conferma").open) $("bozza-conferma").close();
    filtro = "tutto";
    tipoColonna = "lunga";
    voceScelta = puntoVisto = null;
    erroreSegnaposto(null, "voci-errore");
    for (const nodo of document.querySelectorAll("details")) nodo.open = false;
    mostraDati(null);
    mostraVoci(null);
    chiudiModulo();
  });
})();

/* Per ultima: quando risponde, chi ascolta "comando" deve già esserci, altrimenti la pagina
   resta vuota. */
chiama("stato");
