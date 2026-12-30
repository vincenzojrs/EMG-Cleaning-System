"use strict";

/* La notte aperta: dati, tabella, segnaposti cancellati e ripristinati, moduli e conferma.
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
  let trascinata = null; /* il tratto `[da, a]` scelto sul grafico per la nota nel modulo */
  const RIGHE = 500; /* le righe della tabella; Rust manda i primi 500 segnaposti di ogni tipo */
  const TIPI = ["punta", "breve", "lunga"]; /* nell'ordine di `elenco.tipi` */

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

  /* La fascia sul grafico dice quale tratto è finito negli orari. */
  function segna(tratto) {
    if (trascinata === tratto) return;
    trascinata = tratto;
    vistaGrafico.aggiorna();
  }

  /* Gli orari scelti sul grafico, a secondi interi, senza superare `limite`, la fine della vista.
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

  function erroreSegnaposto(testo, dove) {
    for (const id of ["voci-errore", "segnaposto-errore"]) {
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
    $("notte-segnaposti").textContent = elenco?.riepilogo ?? "";
    $("attivita-guasto").textContent = elenco?.attivita_guasto ?? "";
    $("attivita-guasto").hidden = !elenco?.attivita_guasto;
    $("note-guasto").textContent = elenco?.guasto ?? "";
    $("note-guasto").hidden = !elenco?.guasto;
    comandi();
  }
  vistaGrafico.voci = mostraVoci;

  for (const nodo of document.querySelectorAll("[data-filtro]")) {
    nodo.dataset.nome = nodo.textContent;
    nodo.addEventListener("click", () => {
      filtro = nodo.dataset.filtro;
      mostraVoci();
    });
  }

  $("segnaposto-cancella").addEventListener("click", async () => {
    const sotto = vistaGrafico.sotto();
    if (sotto) await segnaposto("cancella", [sotto.da_ms, sotto.a_ms], "segnaposto-errore");
  });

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
  /* Il doppio clic: ciò che si sta scrivendo resta. */
  vistaGrafico.apriNota = (ms) => {
    if (!elenco || elenco.guasto || !modulo.hidden) return;
    apriModulo(undefined, ms);
  };
  $("nota-annulla").addEventListener("click", () => {
    chiudiModulo();
    $("nota-aggiungi").focus();
  });

  vistaGrafico.trascinata = () => trascinata;
  /* Vero se il clic (`a` nullo) o il trascinamento è della nota. */
  vistaGrafico.trascinato = (da, a, limite) => {
    if (modulo.hidden) return false;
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
    filtro = "tutto";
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
