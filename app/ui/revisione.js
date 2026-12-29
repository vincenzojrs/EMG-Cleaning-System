"use strict";

/* La notte aperta: dati, prova di massimo, regola e revisione delle contrazioni, tabella,
   moduli e conferma.
   Ore, tratti e regola li controlla Rust. */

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
  const scelte = new Set(); /* le contrazioni da rivedere spuntate, per `chiave` */
  let inRevisione = null; /* la contrazione nel riquadro di revisione; `null` se è chiuso */
  let mostrata = null; /* la sua chiave, e da quando è a schermo */
  let daQuando = 0;
  const ASSESTA = 500; /* ms: un clic subito dopo il cambio era per la contrazione di prima */
  let regola = null; /* l'ultima regola letta */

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

  const chiave = (v) => v.contrazione.join(":");
  const daRivedere = () => (elenco?.voci ?? []).filter((v) => v.stato === "Da rivedere");
  const TIPI = [
    ["scatti", "Serie di scatti"],
    ["stretta", "Strette prolungate"],
    ["mista", "Miste"],
  ];

  function erroreContrazioni(testo) {
    for (const id of ["contr-errore", "rivedi-errore"]) {
      $(id).textContent = testo ?? "";
      $(id).hidden = !testo;
    }
  }

  /* Conferma (`"confermata"`), scarta (`"scartata"`) o annulla (`null`); un errore si porta a
     schermo in `dove`, accanto a dove si è premuto. */
  async function decidi(voci, esito, dove = "contr-errore") {
    if (occupato || !voci.length) return false;
    occupato = true;
    const mia = sessione;
    erroreContrazioni(null);
    let letto = null;
    try {
      letto = await invoke("decidi", { intervalli: voci.map((v) => v.contrazione), esito });
    } catch (e) {
      if (mia === sessione) {
        erroreContrazioni(String(e));
        $(dove).scrollIntoView({ block: "nearest" });
      }
    }
    occupato = false;
    if (mia !== sessione || !letto) return false;
    for (const v of voci) scelte.delete(chiave(v));
    mostraVoci(letto);
    vistaGrafico.ricarica();
    return true;
  }

  /* Il pulsante premuto sparisce con la riga: il fuoco va sull'ora della stessa voce. */
  async function decidiInTabella(voci, esito) {
    const n = voci[0]?.n;
    if (!(await decidi(voci, esito))) return;
    (document.querySelector(`[data-fuoco="vai ${n}"]`) ?? $("titolo-voci")).focus();
  }

  function azioniContrazione(v) {
    if (elenco.decisioni_guasto) return [];
    const comandi = v.stato === "Da rivedere"
      ? [["Conferma", "confermata"], ["Scarta", "scartata"]]
      : [["Annulla", null]];
    return comandi.map(([testo, esito]) => {
      const nodo = pulsante(testo, `${testo} ${v.n}`, () => decidiInTabella([v], esito));
      nodo.setAttribute("aria-label", `${testo} ${v.n}`);
      return nodo;
    });
  }

  /* Le caselle "Tutte" e per tipo, e i due pulsanti del gruppo. */
  function mostraGruppi() {
    const tutte = daRivedere();
    const inVista = filtro === "tutto" || filtro === "contrazione";
    $("gruppi").hidden = !inVista || !tutte.length || Boolean(elenco.decisioni_guasto);
    const gruppi = [["tutte", "Tutte", tutte], ...TIPI.map(([tipo, nome]) => [tipo, nome, tutte.filter((v) => v.tipo === tipo)])];
    const fuoco = document.activeElement?.dataset.fuoco;
    $("gruppi-scelte").replaceChildren(
      ...gruppi.filter(([, , voci]) => voci.length).map(([tipo, nome, voci]) => {
        const casella = el("input");
        casella.type = "checkbox";
        casella.dataset.fuoco = `gruppo ${tipo}`;
        const spuntate = voci.filter((v) => scelte.has(chiave(v))).length;
        casella.checked = spuntate === voci.length;
        casella.indeterminate = spuntate > 0 && spuntate < voci.length;
        casella.addEventListener("change", () => {
          for (const v of voci) casella.checked ? scelte.add(chiave(v)) : scelte.delete(chiave(v));
          mostraVoci();
        });
        const etichetta = el("label", undefined, "ap-casella");
        etichetta.append(casella, `${nome} ${voci.length}`);
        return etichetta;
      }),
    );
    if (fuoco?.startsWith("gruppo ")) document.querySelector(`[data-fuoco="${fuoco}"]`)?.focus();
    $("gruppi-quante").textContent = `${scelte.size} selezionate`;
    $("gruppi-conferma").disabled = $("gruppi-scarta").disabled = !scelte.size;
  }

  /* Il riquadro di revisione segue la tabella: se la sua contrazione è decisa passa oltre. */
  function mostraRevisione(inquadra = false) {
    const attesa = daRivedere();
    if (attesa.length) $("rivedi-finito").textContent = "";
    if (inRevisione && !attesa.some((v) => chiave(v) === chiave(inRevisione))) {
      inRevisione = attesa.find((v) => v.inizio_ms > inRevisione.inizio_ms) ?? attesa[0] ?? null;
      inquadra = true;
      if (!inRevisione) $("rivedi-finito").textContent = "Non ci sono altre contrazioni da rivedere.";
    }
    $("rev-contrazioni").hidden = !inRevisione;
    if (!inRevisione) {
      mostrata = null;
      return;
    }
    inRevisione = attesa.find((v) => chiave(v) === chiave(inRevisione));
    const v = inRevisione;
    if (chiave(v) !== mostrata) {
      mostrata = chiave(v);
      daQuando = performance.now();
    }
    $("rivedi-titolo").textContent = `${v.n} - ${v.dettaglio.split(",")[0]}`;
    const picco = v.dettaglio.includes(", ") ? `, ${v.dettaglio.slice(v.dettaglio.indexOf(", ") + 2)}` : "";
    $("rivedi-testo").textContent = `${v.n}: dalle ${v.inizio}, durata ${v.durata}${picco}.`;
    $("rivedi-quante").textContent = `${attesa.length} ancora da rivedere`;
    $("rivedi-precedente").disabled = $("rivedi-successiva").disabled = attesa.length < 2;
    if (inquadra) vistaGrafico.inquadra(...v.contrazione);
  }

  function passa(verso) {
    const attesa = daRivedere();
    const qui = attesa.findIndex((v) => chiave(v) === chiave(inRevisione));
    inRevisione = attesa[(qui + verso + attesa.length) % attesa.length];
    erroreContrazioni(null);
    mostraRevisione(true);
  }

  function chiudiRevisione() {
    inRevisione = null;
    erroreContrazioni(null);
    mostraRevisione();
  }

  function mostraContrazioni() {
    const quante = daRivedere().length;
    $("notte-confermate").textContent = elenco?.confermate ?? "";
    $("notte-da-rivedere").textContent = elenco?.da_rivedere ?? "";
    $("nascoste").textContent = elenco?.nascoste ?? "";
    $("nascoste").hidden = !elenco?.nascoste;
    $("decisioni-guasto").textContent = elenco?.decisioni_guasto ?? "";
    $("decisioni-guasto").hidden = !elenco?.decisioni_guasto;
    $("rivedi-apri").hidden = !quante || Boolean(elenco.decisioni_guasto);
    $("rivedi-apri").textContent = quante === 1 ? "Rivedi la contrazione" : `Rivedi le ${quante} contrazioni`;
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
    const ora = el("div", undefined, "cella-ora");
    if (v.contrazione) {
      azioni.append(...azioniContrazione(v));
      if (v.stato === "Da rivedere" && !elenco.decisioni_guasto) {
        const casella = el("input");
        casella.type = "checkbox";
        casella.checked = scelte.has(chiave(v));
        casella.dataset.fuoco = `scegli ${v.n}`;
        casella.setAttribute("aria-label", `Seleziona ${v.n}`);
        casella.addEventListener("change", () => {
          casella.checked ? scelte.add(chiave(v)) : scelte.delete(chiave(v));
          mostraGruppi();
        });
        ora.append(casella);
      }
    }
    ora.append(vai);
    return [ora, v.n, v.durata, el("span", v.dettaglio, "testo-nota"), v.stato, azioni];
  }

  /* "Tutto" lascia fuori le scartate, che hanno il loro filtro. */
  function nelFiltro(v, quale) {
    const scartata = v.stato === "Scartata";
    if (quale === "scartata") return scartata;
    return !scartata && (quale === "tutto" || v.genere === quale);
  }

  function mostraVoci(letto = elenco) {
    elenco = letto;
    const tutte = elenco?.voci ?? [];
    for (const nodo of document.querySelectorAll("[data-filtro]")) {
      const quale = nodo.dataset.filtro;
      const quante = tutte.filter((v) => nelFiltro(v, quale)).length;
      nodo.setAttribute("aria-pressed", String(quale === filtro));
      /* Note illeggibili: non si sa quante sono. */
      const ignote = quale === "nota" && elenco?.guasto;
      nodo.textContent = `${nodo.dataset.nome} ${ignote ? "-" : quante}`;
    }
    const viste = tutte.filter((v) => nelFiltro(v, filtro));
    /* Una scelta che non è più da rivedere cade. */
    const attesa = new Set(daRivedere().map(chiave));
    for (const k of scelte) if (!attesa.has(k)) scelte.delete(k);
    $("tabella-voci").replaceChildren(
      ...(viste.length
        ? [tabella(["Inizio", "Voce", "Durata", "Dettaglio", "Stato", "Azioni"], viste.map(riga))]
        : []),
    );
    $("voci-nessuna").hidden = !elenco || viste.length > 0;
    const senzaNote = elenco?.guasto && (filtro === "tutto" || filtro === "nota");
    $("voci-nessuna").textContent = senzaNote ? "Le note non si possono leggere." : "Non ci sono voci.";
    const quante = tutte.filter((v) => nelFiltro(v, "tutto")).length;
    const inAttesa = attesa.size ? `, ${attesa.size} da rivedere` : "";
    /* La box è chiusa all'apertura: l'avviso si annuncia anche nel titolo. */
    const coperte = elenco?.nascoste ? ", con proposte nascoste" : "";
    $("voci-riassunto").textContent = elenco ? `${quante} ${quante === 1 ? "voce" : "voci"}${inAttesa}${coperte}` : "";
    $("note-guasto").textContent = elenco?.guasto ?? "";
    $("note-guasto").hidden = !elenco?.guasto;
    mostraGruppi();
    mostraContrazioni();
    mostraRevisione();
    comandi();
  }

  for (const nodo of document.querySelectorAll("[data-filtro]")) {
    nodo.dataset.nome = nodo.textContent;
    nodo.addEventListener("click", () => {
      filtro = nodo.dataset.filtro;
      mostraVoci();
    });
  }

  $("gruppi-conferma").addEventListener("click", () => decidiInTabella(daRivedere().filter((v) => scelte.has(chiave(v))), "confermata"));
  $("gruppi-scarta").addEventListener("click", () => decidiInTabella(daRivedere().filter((v) => scelte.has(chiave(v))), "scartata"));
  $("rivedi-apri").addEventListener("click", () => {
    inRevisione = daRivedere()[0];
    erroreContrazioni(null);
    mostraRevisione(true);
    $("rivedi-conferma").focus();
  });
  /* Il fuoco resta sul pulsante premuto; a revisione finita torna in cima. */
  for (const [id, esito] of [["rivedi-conferma", "confermata"], ["rivedi-scarta", "scartata"]]) {
    /* Doppio clic e Invio tenuto premuto deciderebbero anche la successiva, mai vista. */
    $(id).addEventListener("keydown", (evento) => {
      if (evento.repeat) evento.preventDefault();
    });
    $(id).addEventListener("click", async (evento) => {
      if (evento.detail > 1 || performance.now() - daQuando < ASSESTA) return;
      if (!(await decidi([inRevisione], esito, "rivedi-errore"))) return;
      if (!inRevisione) $("titolo-cons-grafico").focus();
    });
  }
  $("rivedi-precedente").addEventListener("click", () => passa(-1));
  $("rivedi-successiva").addEventListener("click", () => passa(1));
  $("rivedi-chiudi").addEventListener("click", () => {
    chiudiRevisione();
    $("rivedi-apri").focus();
  });

  const SOGLIE = {
    false: ["soglia_riposo", "Soglia (volte il riposo)", "volte il riposo"],
    true: ["soglia_massimo", "Soglia (% del massimo volontario)", "% del massimo"],
  };
  const CAMPI = ["scatto_minimo_s", "scatto_massimo_s", "scatti_minimi", "stretta_oltre_s", "pausa_massima_s"];
  const conVirgola = (v) => String(v).replace(".", ",");

  function erroreRegola(testo) {
    $("regola-errore").textContent = testo ?? "";
    $("regola-errore").hidden = !testo;
  }

  function mostraRegola(letto) {
    regola = letto;
    const [soglia, nome, unita] = SOGLIE[Boolean(letto?.massimo)];
    for (const campo of CAMPI) $(`regola-${campo}`).value = letto ? conVirgola(letto.regola[campo]) : "";
    $("regola-soglia").value = letto ? conVirgola(letto.regola[soglia]) : "";
    $("regola-soglia-nome").textContent = nome;
    $("regola-riassunto").textContent = letto
      ? `Da ${letto.regola.scatti_minimi} scatti, stretta oltre ${conVirgola(letto.regola.stretta_oltre_s)} s, soglia ${conVirgola(letto.regola[soglia])} ${unita}`
      : "";
    $("regola-guasto").textContent = letto?.guasto ?? "";
    $("regola-guasto").hidden = !letto?.guasto;
    $("regola-salva").disabled = !letto || Boolean(letto.guasto);
  }

  $("regola-modulo").addEventListener("submit", async (evento) => {
    evento.preventDefault();
    if (occupato || !regola || regola.guasto) return;
    const [soglia] = SOGLIE[regola.massimo];
    const numero = (id) => {
      const testo = $(id).value.trim().replace(",", ".");
      return testo === "" ? NaN : Number(testo);
    };
    const nuova = { ...regola.regola, [soglia]: numero("regola-soglia") };
    for (const campo of CAMPI) nuova[campo] = numero(`regola-${campo}`);
    $("regola-esito").textContent = "";
    if (!Object.values(nuova).every(Number.isFinite)) {
      erroreRegola("Scrivi in ogni campo un numero, per esempio 0,25.");
      return;
    }
    /* Il limite è quello del numero in Rust: oltre, l'errore arriverebbe in inglese. */
    if (!Number.isInteger(nuova.scatti_minimi) || nuova.scatti_minimi < 1 || nuova.scatti_minimi > 4294967295) {
      erroreRegola("Gli scatti in una serie sono un numero intero da 1 a 4294967295.");
      return;
    }
    occupato = true;
    const mia = sessione;
    erroreRegola(null);
    let letto = null;
    try {
      letto = await invoke("salva_regola", { regola: nuova });
    } catch (e) {
      if (mia === sessione) erroreRegola(String(e));
    }
    occupato = false;
    if (mia !== sessione || !letto) return;
    mostraRegola({ ...regola, regola: nuova });
    mostraVoci(letto);
    vistaGrafico.ricarica();
    $("regola-esito").textContent = `Proposte ricalcolate. Le confermate restano, le scartate non ricompaiono.${letto.nascoste ? ` ${letto.nascoste}` : ""}`;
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
    /* Con la prova cambiano soglia e proposte. */
    leggi("regola", mostraRegola);
    leggi("voci", mostraVoci);
    tornaAllaProva();
  });

  document.addEventListener("notte", () => {
    leggi("prova", mostraProva);
    leggi("dati", mostraDati);
    leggi("regola", mostraRegola);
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
    scelte.clear();
    inRevisione = null;
    erroreContrazioni(null);
    erroreRegola(null);
    $("rivedi-finito").textContent = "";
    $("regola-esito").textContent = "";
    mostraRegola(null);
    for (const nodo of document.querySelectorAll("details")) nodo.open = false;
    mostraDati(null);
    mostraVoci(null);
    chiudiModulo();
  });
})();

/* Per ultima: quando risponde, chi ascolta "comando" deve già esserci, altrimenti la pagina
   resta vuota. */
chiama("stato");
