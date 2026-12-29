"use strict";

/* La notte aperta: dati, prova di massimo, tabella di difetti, note e marcatori, moduli e
   conferma.
   Ore e tratti li controlla Rust. */

(() => {
  const modulo = $("nota-modulo");
  const conferma = $("nota-conferma");
  let elenco = null; /* le ultime voci lette */
  let filtro = "tutto";
  let inModifica = null; /* l'identificativo della nota nel modulo; `null` se è nuova */
  let daRimuovere = null;
  let quale = {}; /* "prima" o "seconda", per `inizio` e `fine` */
  let chiesto = null; /* il campo di cui si chiede quale volta */
  let sessione = 0; /* le risposte per una sessione di prima si scartano */
  let occupato = false;
  let salvati = []; /* i tratti della prova in sessione.json */
  let bozza = null; /* i tratti in scelta; `null` se non si sta scegliendo */
  let primo = null; /* l'inizio scelto, in attesa della fine */
  let attesa = false; /* un controllo o un salvataggio della prova: i tratti non cambiano */
  let trascinata = null; /* il tratto `[da, a]` scelto sui grafici per la nota nel modulo */

  function errore(testo) {
    $("nota-errore").textContent = testo ?? "";
    $("nota-errore").hidden = !testo;
    if (testo) $("nota-errore").scrollIntoView({ block: "nearest" });
  }

  /* Con il modulo aperto non si inizia un'altra nota: si perderebbe la bozza. */
  function comandi() {
    for (const nodo of document.querySelectorAll('[data-fuoco^="modifica "]')) nodo.hidden = !modulo.hidden;
    $("nota-aggiungi").hidden = !elenco || Boolean(elenco.guasto) || !modulo.hidden;
  }

  /* La fascia sui grafici dice quale tratto è finito negli orari. */
  function segna(tratto) {
    if (trascinata === tratto) return;
    trascinata = tratto;
    vistaGrafico.aggiorna();
  }

  /* Gli orari scelti sui grafici, a secondi interi, senza superare `limite`, la fine della vista.
     `a` è `null` per un clic: un istante. */
  function orari(da, a, limite) {
    const ultimo = Math.floor((limite - 1) / 1000);
    const inizio = Math.min(ultimo, Math.floor(da / 1000));
    const fine = a === null ? inizio : Math.min(Math.floor(limite / 1000), Math.ceil(a / 1000));
    $("nota-inizio").value = vistaGrafico.orario(inizio * 1000);
    $("nota-fine").value = fine > inizio ? vistaGrafico.orario(fine * 1000) : "";
    quale = {};
    $("nota-doppia").hidden = true;
    errore(null);
    segna([inizio * 1000, fine * 1000]);
  }

  function chiudiModulo() {
    modulo.hidden = true;
    segna(null);
    inModifica = null;
    quale = {};
    $("nota-doppia").hidden = true;
    errore(null);
    comandi();
  }

  /* `nota` assente: una nuova, all'ora `ms` o del punto fissato sul grafico. */
  function apriModulo(nota, ms) {
    chiudiModulo();
    inModifica = nota?.id ?? null;
    $("nota-inizio").value = nota ? nota.inizio : vistaGrafico.orario(ms);
    $("nota-fine").value = nota?.fine ?? "";
    $("nota-testo").value = nota?.dettaglio ?? "";
    modulo.hidden = false;
    comandi();
    $("nota-testo").focus();
  }

  function riga(v) {
    const vai = pulsante(v.inizio, `vai ${v.n}`, () => vistaGrafico.vai(v.inizio_ms));
    vai.setAttribute("aria-label", `Vai alle ${v.inizio} nei grafici: ${v.n}`);
    const azioni = el("div", undefined, "ap-comandi");
    if (v.id !== null && !elenco.guasto) {
      const modifica = pulsante("Modifica", `modifica ${v.id}`, () => apriModulo(v));
      modifica.setAttribute("aria-label", `Modifica ${v.n}`);
      const rimuovi = pulsante("Rimuovi", `rimuovi ${v.id}`, () => chiedi(v));
      rimuovi.setAttribute("aria-label", `Rimuovi ${v.n}`);
      azioni.append(modifica, rimuovi);
    }
    return [vai, v.n, v.durata, el("span", v.dettaglio, "testo-nota"), v.stato, azioni];
  }

  function mostraVoci(letto = elenco) {
    elenco = letto;
    const tutte = elenco?.voci ?? [];
    for (const nodo of document.querySelectorAll("[data-filtro]")) {
      const quale = nodo.dataset.filtro;
      const quante = tutte.filter((v) => quale === "tutto" || v.genere === quale).length;
      nodo.setAttribute("aria-pressed", String(quale === filtro));
      /* Note illeggibili: non si sa quante sono. */
      const ignote = quale === "nota" && elenco?.guasto;
      nodo.textContent = `${nodo.dataset.nome} ${ignote ? "-" : quante}`;
    }
    const viste = tutte.filter((v) => filtro === "tutto" || v.genere === filtro);
    $("tabella-voci").replaceChildren(
      ...(viste.length
        ? [tabella(["Inizio", "Voce", "Durata", "Dettaglio", "Stato", "Azioni"], viste.map(riga))]
        : []),
    );
    $("voci-nessuna").hidden = !elenco || viste.length > 0;
    const senzaNote = elenco?.guasto && (filtro === "tutto" || filtro === "nota");
    $("voci-nessuna").textContent = senzaNote ? "Le note non si possono leggere." : "Non ci sono voci.";
    $("voci-riassunto").textContent = elenco ? `${tutte.length} ${tutte.length === 1 ? "voce" : "voci"}` : "";
    $("note-guasto").textContent = elenco?.guasto ?? "";
    $("note-guasto").hidden = !elenco?.guasto;
    comandi();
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
      $("nota-doppia").hidden = !chiesto;
      if (chiesto) $("nota-doppia").querySelector("button").focus();
    }
    return letto;
  }

  async function salva() {
    const daScelta = $("nota-doppia").contains(document.activeElement);
    $("nota-doppia").hidden = true;
    /* Un'ora scritta a metà arriverebbe vuota, e una fine vuota vuol dire "istante". */
    if (["nota-inizio", "nota-fine"].some((id) => $(id).validity.badInput)) {
      errore("Completa l'ora, oppure cancellala del tutto.");
      return;
    }
    const letto = await scrivi("salva_nota", {
      id: inModifica,
      inizio: $("nota-inizio").value,
      fine: $("nota-fine").value,
      testo: $("nota-testo").value,
      qualeInizio: quale.inizio ?? null,
      qualeFine: quale.fine ?? null,
    });
    if (!letto) {
      /* Il pulsante premuto è sparito: senza una nuova domanda il fuoco va a "Salva nota". */
      if (daScelta && $("nota-doppia").hidden && !modulo.hidden) modulo.querySelector('[type="submit"]').focus();
      return;
    }
    chiudiModulo();
    mostraVoci(letto);
    vistaGrafico.ricarica();
    $("nota-aggiungi").focus();
  }

  function chiedi(n) {
    daRimuovere = n.id;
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
    $("titolo-voci").focus();
  });

  modulo.addEventListener("submit", (evento) => {
    evento.preventDefault();
    salva();
  });
  /* Un'ora riscritta si richiede da capo. */
  for (const campo of ["inizio", "fine"]) {
    $(`nota-${campo}`).addEventListener("input", () => {
      delete quale[campo];
      segna(null);
    });
  }
  for (const nodo of document.querySelectorAll("[data-volta]")) {
    nodo.addEventListener("click", () => {
      quale[chiesto] = nodo.dataset.volta;
      salva();
    });
  }
  $("nota-aggiungi").addEventListener("click", () => apriModulo());
  /* Il doppio clic: non durante la prova, e ciò che si sta scrivendo resta. */
  vistaGrafico.apriNota = (ms) => {
    if (!elenco || elenco.guasto || !modulo.hidden || bozza !== null) return;
    apriModulo(undefined, ms);
  };
  $("nota-annulla").addEventListener("click", () => {
    chiudiModulo();
    $("nota-aggiungi").focus();
  });

  function erroreProva(testo) {
    $("prova-errore").textContent = testo ?? "";
    $("prova-errore").hidden = !testo;
    if (testo) $("prova-errore").scrollIntoView({ block: "nearest" });
  }

  /* `annuncio`: ciò che è appena cambiato, letto dallo stato. L'errore si annuncia da sé. */
  function mostraBozza(annuncio = "") {
    const righe = (bozza ?? []).map(([da, a], i) => {
      const togli = pulsante("Togli", `togli ${i}`, () => {
        if (attesa) return;
        bozza.splice(i, 1);
        erroreProva(null);
        mostraBozza(`P${i + 1} tolto.`);
        $("prova-salva").focus();
      });
      togli.setAttribute("aria-label", `Togli P${i + 1}`);
      return [`P${i + 1}`, vistaGrafico.ora(da), vistaGrafico.ora(a), togli];
    });
    $("tabella-tratti").replaceChildren(...(righe.length ? [tabella(["N.", "Inizio", "Fine", ""], righe)] : []));
    $("prova-nessuno").hidden = righe.length > 0;
    $("prova-primo").textContent = primo === null ? annuncio : `Inizio scelto alle ${vistaGrafico.ora(primo)}: ora scegli la fine.`;
    vistaGrafico.aggiorna();
  }

  function chiudiProva() {
    bozza = null;
    primo = null;
    erroreProva(null);
    mostraBozza();
  }

  function mostraProva(letto) {
    salvati = letto.tratti;
    $("prova-testo").textContent =
      letto.guasto ?? `Prova di massima stretta ${salvati.length ? "indicata" : "non indicata"}.`;
    $("prova-apri").textContent = salvati.length ? "Cambia i tratti" : "Indica la prova";
    $("prova-apri").hidden = Boolean(letto.guasto);
  }

  vistaGrafico.bozza = () => bozza;
  vistaGrafico.primo = () => primo;
  async function aggiungi(uno, altro) {
    const mia = bozza;
    attesa = true;
    let aggiunto = "";
    try {
      const tratto = await invoke("controlla_tratto", { uno: Math.round(uno), altro: Math.round(altro) });
      /* Annullata o di un'altra sessione: la risposta si scarta. */
      if (mia !== bozza) return;
      bozza.push(tratto);
      bozza.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
      aggiunto = `P${bozza.indexOf(tratto) + 1} aggiunto.`;
    } catch (e) {
      if (mia !== bozza) return;
      erroreProva(String(e));
    } finally {
      attesa = false;
    }
    mostraBozza(aggiunto);
  }

  vistaGrafico.scelta = (ms) => {
    if (attesa) return;
    erroreProva(null);
    if (primo === null) {
      primo = ms;
      mostraBozza();
      return;
    }
    const uno = primo;
    primo = null;
    aggiungi(uno, ms);
  };

  vistaGrafico.trascinata = () => trascinata;
  /* Vero se il clic (`a` nullo) o il trascinamento è della nota o della prova. I clic della prova
     passano da `scelta`; trascinando, l'inizio in attesa della fine resta. */
  vistaGrafico.trascinato = (da, a, limite) => {
    if (bozza !== null) {
      if (!attesa) {
        erroreProva(null);
        aggiungi(da, a);
      }
    } else if (modulo.hidden) {
      return false;
    } else if (!occupato) {
      orari(da, a, limite);
    }
    return true;
  };

  $("prova-apri").addEventListener("click", () => {
    bozza = [...salvati];
    mostraBozza();
    $("cons-riquadro").focus();
  });
  /* La box si può essere chiusa durante la scelta: chiusa non prende il fuoco. */
  function tornaAllaProva() {
    $("prova-apri").closest("details").open = true;
    $("prova-apri").focus();
  }

  $("prova-annulla").addEventListener("click", () => {
    if (attesa) return;
    chiudiProva();
    tornaAllaProva();
  });
  $("prova-salva").addEventListener("click", async () => {
    if (attesa) return;
    /* L'inizio si perderebbe, e senza tratti si toglierebbe la prova salvata. */
    if (primo !== null) {
      erroreProva("Scegli la fine del tratto, oppure annulla.");
      return;
    }
    attesa = true;
    const mia = sessione;
    const tratti = [...bozza];
    erroreProva(null);
    let rifiuto = null;
    try {
      await invoke("salva_prova", { tratti });
    } catch (e) {
      rifiuto = String(e);
    }
    attesa = false;
    if (mia !== sessione) return;
    /* I tratti scelti restano a schermo. */
    if (rifiuto) {
      erroreProva(rifiuto);
      return;
    }
    mostraProva({ tratti, guasto: null });
    chiudiProva();
    vistaGrafico.ricarica();
    tornaAllaProva();
  });

  document.addEventListener("notte", () => {
    leggi("prova", mostraProva);
    leggi("dati", mostraDati);
    leggi("voci", mostraVoci);
  });
  document.addEventListener("sessione", () => {
    sessione++;
    salvati = [];
    bozza = null;
    primo = null;
    erroreProva(null);
    $("tabella-tratti").replaceChildren();
    $("prova-primo").textContent = "";
    $("prova-testo").textContent = "";
    $("prova-apri").hidden = true;
    if (conferma.open) conferma.close();
    filtro = "tutto";
    for (const nodo of document.querySelectorAll("details")) nodo.open = false;
    mostraDati(null);
    mostraVoci(null);
    chiudiModulo();
  });
})();

/* Per ultima: quando risponde, chi ascolta "comando" deve già esserci, altrimenti la pagina
   resta vuota. */
chiama("stato");
