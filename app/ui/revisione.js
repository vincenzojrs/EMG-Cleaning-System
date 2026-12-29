"use strict";

/* I difetti e le note della sessione aperta: tabelle, modulo e conferma. Le ore le controlla Rust. */

(() => {
  const modulo = $("nota-modulo");
  const conferma = $("nota-conferma");
  let note = null; /* l'ultimo elenco letto */
  let inModifica = null; /* l'identificativo della nota nel modulo; `null` se è nuova */
  let daRimuovere = null;
  let quale = {}; /* "prima" o "seconda", per `inizio` e `fine` */
  let chiesto = null; /* il campo di cui si chiede quale volta */
  let sessione = 0; /* le risposte per una sessione di prima si scartano */
  let occupato = false;

  function errore(testo) {
    $("nota-errore").textContent = testo ?? "";
    $("nota-errore").hidden = !testo;
    if (testo) $("nota-errore").scrollIntoView({ block: "nearest" });
  }

  /* Con il modulo aperto non si inizia un'altra nota: si perderebbe la bozza. */
  function comandi() {
    for (const nodo of document.querySelectorAll('[data-fuoco^="modifica "]')) nodo.hidden = !modulo.hidden;
    $("nota-aggiungi").hidden = !note || Boolean(note.guasto) || !modulo.hidden;
  }

  function chiudiModulo() {
    modulo.hidden = true;
    inModifica = null;
    quale = {};
    $("nota-doppia").hidden = true;
    errore(null);
    comandi();
  }

  /* `nota` assente: una nuova, con l'ora del punto scelto sul grafico. */
  function apriModulo(nota) {
    chiudiModulo();
    inModifica = nota?.id ?? null;
    $("nota-inizio").value = nota ? nota.inizio : vistaGrafico.orario();
    $("nota-fine").value = nota?.fine ?? "";
    $("nota-testo").value = nota?.testo ?? "";
    modulo.hidden = false;
    comandi();
    $("nota-testo").focus();
  }

  function riga(n) {
    const vai = pulsante(n.n, `vai ${n.id}`, () => vistaGrafico.vai(n.inizio_ms));
    vai.setAttribute("aria-label", `Mostra ${n.n} sul grafico`);
    const azioni = el("div", undefined, "ap-comandi");
    if (!note.guasto) {
      const modifica = pulsante("Modifica", `modifica ${n.id}`, () => apriModulo(n));
      modifica.setAttribute("aria-label", `Modifica ${n.n}`);
      const rimuovi = pulsante("Rimuovi", `rimuovi ${n.id}`, () => chiedi(n));
      rimuovi.setAttribute("aria-label", `Rimuovi ${n.n}`);
      azioni.append(modifica, rimuovi);
    }
    return [vai, n.inizio, n.fine, el("span", n.testo, "testo-nota"), azioni];
  }

  function mostraNote(letto) {
    note = letto;
    const tabellaNote = tabella(["N.", "Inizio", "Fine", "Testo", "Azioni"], note.note.map(riga));
    /* Anche il clic sul resto della riga porta il grafico sulla nota. */
    for (const [i, tr] of [...tabellaNote.tBodies[0].rows].entries()) {
      tr.dataset.vai = "";
      tr.addEventListener("click", (evento) => {
        if (!evento.target.closest("button")) vistaGrafico.vai(note.note[i].inizio_ms);
      });
    }
    $("tabella-note").replaceChildren(...(note.note.length ? [tabellaNote] : []));
    $("note-aiuto").hidden = note.note.length === 0;
    $("note-nessuna").hidden = note.note.length > 0 || Boolean(note.guasto);
    $("note-guasto").textContent = note.guasto ?? "";
    $("note-guasto").hidden = !note.guasto;
    comandi();
  }

  function mostraDifetti(righe) {
    const celle = righe.map((d) => {
      const vai = pulsante(d.n, `vai ${d.n}`, () => vistaGrafico.vai(d.inizio_ms));
      vai.setAttribute("aria-label", `Mostra ${d.n} sul grafico`);
      return [vai, d.tipo, d.inizio, d.durata];
    });
    $("tabella-difetti").replaceChildren(
      ...(righe.length ? [tabella(["N.", "Difetto", "Inizio", "Durata"], celle)] : []),
    );
    $("difetti-nessuno").hidden = righe.length > 0;
  }

  async function caricaDifetti() {
    const mia = sessione;
    try {
      const righe = await invoke("difetti");
      if (mia === sessione) mostraDifetti(righe);
    } catch (e) {
      if (mia === sessione) mostraErrore(String(e));
    }
  }

  async function carica() {
    const mia = sessione;
    try {
      const letto = await invoke("note");
      if (mia === sessione) mostraNote(letto);
    } catch (e) {
      if (mia === sessione) errore(String(e));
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
    mostraNote(letto);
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
    mostraNote(letto);
    vistaGrafico.ricarica();
    $("titolo-note").focus();
  });

  modulo.addEventListener("submit", (evento) => {
    evento.preventDefault();
    salva();
  });
  /* Un'ora riscritta si richiede da capo. */
  for (const campo of ["inizio", "fine"]) {
    $(`nota-${campo}`).addEventListener("input", () => delete quale[campo]);
  }
  for (const nodo of document.querySelectorAll("[data-volta]")) {
    nodo.addEventListener("click", () => {
      quale[chiesto] = nodo.dataset.volta;
      salva();
    });
  }
  $("nota-aggiungi").addEventListener("click", () => apriModulo());
  $("nota-annulla").addEventListener("click", () => {
    chiudiModulo();
    $("nota-aggiungi").focus();
  });

  document.addEventListener("revisione", () => {
    caricaDifetti();
    carica();
  });
  document.addEventListener("sessione", () => {
    sessione++;
    note = null;
    if (conferma.open) conferma.close();
    $("tabella-note").replaceChildren();
    $("tabella-difetti").replaceChildren();
    $("difetti-nessuno").hidden = true;
    for (const id of ["note-aiuto", "note-nessuna", "note-guasto"]) $(id).hidden = true;
    chiudiModulo();
  });
})();
