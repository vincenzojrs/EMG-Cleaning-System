"use strict";

/* La notte aperta: dati, tabella, segnaposti cancellati e ripristinati, moduli e conferma.
   Ore e tratti li controlla Rust. */

(() => {
  const attese = window.avvenimenti.attese; /* le rimozioni nei loro 5 secondi */
  let elenco = null; /* le ultime voci lette */
  let filtro = "tutto";
  let inModifica = null; /* l'identificativo della nota nel modulo; `null` se è nuova */
  let quale = {}; /* "prima" o "seconda", per `inizio` e `fine` */
  let chiesto = null; /* il campo di cui si chiede quale volta */
  let sessione = 0; /* le risposte per una sessione di prima si scartano */
  let occupato = false;
  let trascinata = null; /* il tratto `[da, a]` scelto sul grafico per la nota aperta */
  let ancora = null; /* il tratto `{da, a}` accanto a cui sta la finestrella */
  const RIGHE = 500; /* le righe della tabella; Rust manda i primi 500 segnaposti di ogni tipo */
  /* Le voci scritte a mano o dal pulsante dell'apparecchio. */
  const annotata = (v) => v.genere === "nota" || v.genere === "marcatore";
  let tipoColonna = "lunga";
  let voceScelta = null; /* la chiave della riga scelta nella colonna */
  let inColonna = []; /* le voci della colonna, in ordine di ora */
  let disegnata = {}; /* di che cosa è fatta la colonna a video */
  let puntoVisto = null;
  let scegliendo = false; /* il punto lo sta fissando la colonna */

  let dopoScarto = null; /* ciò che aspetta la risposta a "Nota non salvata" */
  let dopoContinua = null;

  /* Le scritture vanno una alla volta: ognuna torna tutto l'elenco, e una risposta in ritardo
     rimetterebbe ciò che un'altra ha appena tolto. */
  let coda = Promise.resolve();
  function inFila(comando, argomenti) {
    const risposta = coda.then(() => invoke(comando, argomenti));
    coda = risposta.catch(() => {});
    return risposta;
  }

  /* La finestrella accanto al cursore è comune a PolarPAP: qui ciò che si salva. */
  const finestra = window.annota($("finestrella"), {
    choices: ["Artefatto", "Picco", "Nota", "Sveglia"].map((label) => ({ label })),
    placeholder: "Movimento del massetere, artefatto...",
    submit: () => salva(),
    /* "Annulla" lascia la bozza; Esc, che si preme di riflesso, prima chiede. */
    cancel: (conEsc) => {
      if (!conEsc || !finestra.dirty()) return lascia();
      chiediBozza();
    },
    /* Un'ora riscritta si richiede da capo. */
    edited: (nome) => {
      if (nome === "nota") return;
      delete quale[nome];
      segna(null);
    },
  });
  /* "Scarta il testo" chiude la finestrella e poi fa `dopo`; "Continua a scrivere" fa `invece`. */
  function chiediBozza(dopo = null, invece = null) {
    dopoScarto = dopo;
    dopoContinua = invece;
    $("bozza-conferma").returnValue = "";
    $("bozza-conferma").showModal();
  }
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

  /* Gli istanti di "<" e ">" in tutta la notte: i rilevati non eliminati, le note e i
     marcatori. Il filtro della colonna vale anche qui, mai sul grafico. */
  vistaGrafico.istanti = () => [
    ...(elenco?.istanti ?? []).filter(([, tipo]) => tipoColonna === "tutte" || tipo === tipoColonna).map(([ms]) => ms),
    ...(elenco?.voci ?? []).filter(annotata).map((v) => v.inizio_ms),
  ];
  /* Le zone grigie della miniatura, in tutta la notte. */
  vistaGrafico.zone = () => (elenco?.voci ?? []).filter((v) => v.genere === "difetto")
    .map((v) => ({ famiglia: v.famiglia, da_ms: v.inizio_ms, a_ms: v.fine_ms }));
  vistaGrafico.testoNota = (n) => elenco?.voci.find((v) => v.genere === "nota" && v.n === n)?.dettaglio;
  vistaGrafico.noteGuaste = () => Boolean(elenco?.guasto);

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
    if (inModifica !== null) attese.ripristina(chiaveDi(inModifica));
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

  /* Un box chiuso non si vede, anche dove il motore dà lo stesso un ingombro al contenuto. */
  const siVede = (nodo) => nodo.getClientRects().length > 0 && nodo.closest("details")?.open !== false;

  /* `comando`: "cancella" o "ripristina". L'errore si vede in `dove`, accanto a dove si è premuto. */
  async function segnaposto(comando, tratto, dove) {
    if (occupato) return false;
    occupato = true;
    const mia = sessione;
    erroreSegnaposto(null, dove);
    let letto = null;
    try {
      letto = await inFila(comando, { tratto });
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
    /* Il numero N1, N2... cambia rimuovendo: il fuoco si ritrova con la chiave della voce. */
    const vai = pulsante(v.inizio, `vai ${v.voce} ${v.id ?? v.inizio_ms}`, () => vistaGrafico.vai(v.inizio_ms));
    vai.setAttribute("aria-label", `Vai alle ${v.inizio} nel grafico: ${v.n}`);
    const azioni = el("div", undefined, "ap-comandi");
    if (inAttesa(v)) {
      const nodo = ripristina(v, () => document.querySelector(`#tabella-voci [data-fuoco="rimuovi ${v.id}"]`)?.focus());
      nodo.dataset.fuoco = `ripristina ${v.id}`;
      azioni.append(nodo);
    } else if (v.id !== null && !elenco.guasto) {
      const modifica = pulsante("Modifica", `modifica ${v.id}`, () => apriModulo(v));
      modifica.setAttribute("aria-label", `Modifica ${v.n}`);
      const via = pulsante("Rimuovi", `rimuovi ${v.id}`, () => rimuovi(v, "voci-errore",
        () => document.querySelector(`#tabella-voci [data-fuoco="ripristina ${v.id}"]`)?.focus()));
      via.setAttribute("aria-label", `Rimuovi ${v.n}`);
      azioni.append(modifica, via);
    }
    if (v.tratto && !elenco.attivita_guasto) {
      const [testo, comando] = v.stato === "Cancellato" ? ["Recupera", "ripristina"] : ["Elimina", "cancella"];
      const nome = v.stato === "Cancellato" ? `il segnaposto delle ${v.inizio}` : v.n;
      /* La riga sparisce e i numeri cambiano: il fuoco va al titolo della tabella. */
      const nodo = pulsante(testo, `${comando} ${v.tratto[0]}`, async () => {
        if (await segnaposto(comando, v.tratto, "voci-errore")) $("titolo-voci").focus();
      });
      nodo.setAttribute("aria-label", `${testo} ${nome}`);
      azioni.append(nodo);
    }
    return [vai, v.fine || "-", v.voce, el("span", v.dettaglio, "testo-nota"), azioni.childElementCount ? azioni : "-"];
  }

  /* "Tutto" lascia fuori gli eliminati, che hanno il loro filtro. */
  function nelFiltro(v, quale) {
    const eliminato = v.stato === "Cancellato";
    if (quale === "eliminato") return eliminato;
    return !eliminato && (quale === "tutto" || v.famiglia === quale);
  }

  /* Quante sono le voci di un filtro: dei segnaposti Rust manda solo i primi, e i totali. */
  function totale(quale) {
    if (quale === "rilevati") return elenco.segnaposti;
    if (quale === "eliminato") return elenco.cancellati;
    const lette = elenco.voci.filter((v) => nelFiltro(v, quale) && v.genere !== "segnaposto").length;
    return quale === "tutto" ? lette + elenco.segnaposti : lette;
  }

  /* La tabella si ricrea: se il fuoco era lì torna sullo stesso comando, o sulla riga che ha
     preso il suo posto (stesso tipo di comando, altrimenti l'ora), o sul titolo del box. */
  function fuocoInTabella() {
    const tabellaVoci = $("tabella-voci");
    const attivo = document.activeElement;
    if (!tabellaVoci.contains(attivo)) return null;
    const righe = () => [...tabellaVoci.querySelectorAll("tr")].filter((tr) => tr.querySelector("td"));
    const posto = righe().indexOf(attivo.closest("tr"));
    const nome = attivo.dataset.fuoco;
    /* "Ripristina" sta al posto di "Rimuovi". */
    const tipo = nome.split(" ")[0].replace("ripristina", "rimuovi");
    return () => {
      const dopo = righe();
      const vicina = dopo[Math.min(posto, dopo.length - 1)];
      (tabellaVoci.querySelector(`[data-fuoco="${CSS.escape(nome)}"]`)
        ?? vicina?.querySelector(`[data-fuoco^="${tipo} "]`)
        ?? vicina?.querySelector('[data-fuoco^="vai "]')
        ?? $("titolo-voci")).focus({ preventScroll: true });
    };
  }

  function mostraVoci(letto = elenco) {
    elenco = letto;
    for (const nodo of document.querySelectorAll("[data-filtro]")) {
      const quale = nodo.dataset.filtro;
      nodo.setAttribute("aria-pressed", String(quale === filtro));
      /* Note illeggibili: non si sa quante sono. */
      const ignote = quale === "tuoi" && elenco?.guasto;
      nodo.textContent = `${nodo.dataset.nome} ${ignote ? "-" : elenco ? totale(quale) : 0}`;
    }
    const viste = (elenco?.voci ?? []).filter((v) => nelFiltro(v, filtro)).slice(0, RIGHE);
    const ridai = fuocoInTabella();
    $("tabella-voci").replaceChildren(
      ...(viste.length
        ? [tabella(["Inizio", "Fine", "Voce", "Dettaglio", "Azioni"], viste.map(riga))]
        : []),
    );
    const altre = elenco ? totale(filtro) - viste.length : 0;
    $("voci-altre").hidden = altre <= 0;
    $("voci-altre").textContent = altre > 0 ? `La tabella si ferma alle prime ${viste.length} voci: ce ne sono altre ${altre}.` : "";
    $("voci-nessuna").hidden = !elenco || viste.length > 0;
    const senzaNote = elenco?.guasto && (filtro === "tutto" || filtro === "tuoi");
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
    if (elenco) ridai?.();
    /* Sul grafico il testo delle note viene da qui. */
    vistaGrafico.ridipingi?.();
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
  /* Il menu di destra, uguale in PolarPAP. */
  const menu = window.avvenimenti.menu(document.querySelector(".colonna-voci"), {
    filtri: [["tutte", "Tutte"], ["lunga", "Lunghe"], ["breve", "Brevi"], ["punta", "Punte"]],
    classeErrore: "ap-errore",
    scegli(valore) {
      tipoColonna = valore;
      /* Il filtro vale anche per la voce scelta: con il nuovo può non comparire. */
      voceScelta = null;
      colonna();
      /* "<" e ">" seguono lo stesso filtro. */
      vistaGrafico.naviga?.();
    },
  });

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
    menu.filtro(tipoColonna);
    const righe = $("colonna-righe");
    /* Le righe si ricreano: il fuoco resta sulla stessa voce e sullo stesso pulsante. */
    const attivo = righe.contains(document.activeElement) ? document.activeElement : null;
    const chiave = attivo?.closest("li").dataset.chiave;
    inColonna = grafico && elenco ? vociInColonna(grafico) : [];
    righe.replaceChildren(...inColonna.map((v) => window.avvenimenti.riga({
      chiave: v.chiave, ora: v.ora, tipo: maiuscola(v.tipo), sbarrata: v.cancellata || Boolean(v.voce && inAttesa(v.voce)),
      comandi: tasti(v), scegli: () => scegliVoce(v),
    })));
    /* I segnaposti che il filtro nasconde vanno in export lo stesso. */
    const nascosti = grafico && elenco
      ? grafico.segnaposti.fasce.length - inColonna.filter((v) => v.fascia && !v.cancellata).length
      : 0;
    menu.altre(nascosti);
    menu.conta(grafico && elenco ? inColonna.length : null);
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

  /* La nota si apre accanto al punto, fissato sulla voce. */
  function scriviNota(v, apri) {
    if (finestra.isOpen()) return finestra.focus();
    scegliVoce(v);
    apri();
  }

  /* I rilevati hanno solo la croce, che li elimina: si recuperano dalla riga barrata. Le note
     hanno la matita e la croce, che ha 5 secondi per ripensarci. I marcatori non hanno pulsanti. */
  function tasti(v) {
    if (v.fascia) {
      const { cancellabili } = vistaGrafico.disegnato().segnaposti;
      const nome = v.cancellata ? `il segnaposto delle ${v.ora}` : v.fascia.n;
      /* Il secondo clic di un doppio clic non disfa il primo. */
      const cambia = (comando) => (evento) => evento.detail > 1
        || segnaposto(comando, [v.fascia.da_ms, v.fascia.a_ms], "colonna-errore");
      if (v.cancellata) {
        if (!cancellabili) return [];
        return [window.avvenimenti.tasto("recupera", "stato", `Recupera ${nome}`, cambia("ripristina"))];
      }
      return cancellabili ? [window.avvenimenti.tasto("elimina", "stato", `Elimina ${nome}`, cambia("cancella"))] : [];
    }
    if (v.tipo !== "nota" || v.voce.id === null || elenco.guasto) return [];
    const { n } = v.voce;
    const riga = () => rigaDi(v.chiave);
    if (inAttesa(v.voce)) return [ripristina(v.voce, () => riga()?.querySelector(".voce-riga").focus())];
    return [
      window.avvenimenti.tasto("modifica", "modifica", `Modifica ${n}`, () => scriviNota(v, () => apriModulo(v.voce))),
      window.avvenimenti.tasto("elimina", "rimuovi", `Rimuovi ${n}`, (evento) => {
        if (evento.detail > 1) return;
        rimuovi(v.voce, "colonna-errore", () => riga()?.querySelector('[data-azione="ripristina"]')?.focus());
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
    const voce = elenco?.voci.find((v) => annotata(v) && v.inizio_ms === punto);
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
      letto = await inFila(comando, argomenti);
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
    /* Chi salva la nota la vuole: la sua rimozione in attesa si annulla. */
    if (inModifica !== null) attese.ripristina(chiaveDi(inModifica));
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

  const chiaveDi = (id) => `nota:${id}`;
  const inAttesa = (v) => v.genere === "nota" && v.id !== null && attese.trascorso(chiaveDi(v.id)) !== null;
  /* Ripensarci: il pulsante della riga in attesa, uguale in tabella e colonna. */
  function ripristina(v, fuoco) {
    return window.avvenimenti.ripristino(attese.trascorso(chiaveDi(v.id)), `Ripristina ${v.n}`, () => {
      if (attese.ripristina(chiaveDi(v.id))) fuoco();
    });
  }

  /* La riga resta barrata 5 secondi, poi la nota va via. L'errore si vede in `dove`, e `poi`
     sistema il fuoco. Si chiede solo se la X butterebbe un testo non salvato. */
  function rimuovi(v, dove, poi) {
    const { id } = v;
    if (inModifica === id && finestra.dirty()) {
      return chiediBozza(() => rimuovi(v, dove, poi));
    }
    const mia = sessione;
    erroreSegnaposto(null, dove);
    if (inModifica === id) chiudiModulo();
    attese.avvia(chiaveDi(id), async () => {
      const letto = await inFila("rimuovi_nota", { id });
      if (mia !== sessione) return;
      mostraVoci(letto);
      vistaGrafico.ricarica();
    }, (e) => {
      /* Testo comune con PolarPAP. */
      nonRimossa = `La nota non è stata eliminata: ${e.testo ?? e}`;
      if (mia === sessione) erroreSegnaposto(nonRimossa, dove);
      /* Lasciata la schermata o chiuso il box, accanto non lo leggerebbe nessuno: va in cima. */
      if (mia !== sessione || !siVede($(dove))) mostraErrore(nonRimossa);
    });
    poi();
  }

  /* Le righe si rifanno quando un'attesa nasce o finisce; il fuoco non si perde. */
  attese.ascolta(() => {
    disegnata = {};
    mostraVoci();
  });

  $("bozza-conferma").addEventListener("close", () => {
    const [dopo, invece] = [dopoScarto, dopoContinua];
    dopoScarto = dopoContinua = null;
    if ($("bozza-conferma").returnValue === "scarta") {
      lascia();
      dopo?.();
    } else {
      if (finestra.isOpen()) finestra.focus();
      invece?.();
    }
  });
  /* Il doppio clic: ciò che si sta scrivendo resta. */
  vistaGrafico.apriNota = (ms) => {
    if (!elenco || elenco.guasto) return;
    if (finestra.isOpen()) return finestra.focus();
    apriModulo(undefined, ms);
  };
  vistaGrafico.trascinata = () => trascinata;
  /* Prima di cambiare sessione, che chiude la finestrella: falso se la bozza resta. */
  vistaGrafico.puoLasciare = () => !finestra.dirty()
    || new Promise((risposta) => chiediBozza(() => risposta(true), () => risposta(false)));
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
