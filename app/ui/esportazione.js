"use strict";

/* La finestra "Esporta", il box "Shift temporale" e il nome del sensore. Conteggi, nomi, ore e limiti li dà Rust. */

(() => {
  const finestra = $("esporta");
  const PARTI = {
    scelta: "Esporta per Sleep Guardian",
    corso: "Esportazione in corso...",
    fatta: "Esportazione riuscita",
    fallita: "Esportazione non riuscita",
  };
  let parte = "scelta";
  let letto = null; /* ciò che la finestra mostra */
  let sessione = 0; /* le risposte per una sessione di prima si scartano */
  /* Ogni esportazione ha il suo numero; partendo dall'ora non si ripete ricaricando la pagina. */
  let numero = Date.now();
  /* Le scritture di shift e sensore vanno una dopo l'altra, così vale l'ultima. */
  let scrittura = Promise.resolve();

  function passa(nome) {
    parte = nome;
    for (const altra of Object.keys(PARTI)) $(`esporta-${altra}`).hidden = altra !== nome;
    $("esporta-titolo").textContent = PARTI[nome];
    if (finestra.open) $("esporta-titolo").focus();
  }

  function fallita(testo) {
    $("esporta-errore").textContent = testo;
    passa("fallita");
  }

  /* Con gli eventi spuntati e illeggibili non si esporta: la spunta la toglie chi usa l'app. */
  function comandi() {
    const eventi = $("esporta-eventi").checked && Boolean(letto?.senza_eventi);
    $("esporta-senza-eventi").hidden = !eventi;
    $("esporta-senza-eventi").textContent = letto?.senza_eventi ?? "";
    $("esporta-avvia").disabled = !letto || Boolean(letto.blocco) || eventi;
  }

  function avviso(id, testo) {
    $(id).textContent = testo ?? "";
    $(id).hidden = !testo;
  }

  function mostra(nuovo) {
    letto = nuovo;
    avviso("esporta-fuso", letto.fuso);
    avviso("esporta-blocco", letto.blocco);
    $("esporta-voci").textContent = letto.voci;
    $("esporta-orari").textContent =
      letto.scarto === "Nessuno" ? "Nessuno shift temporale." : `Shift temporale di ${letto.scarto}: si applica a tutto il pacchetto.`;
    $("esporta-nome").textContent = letto.nome;
    $("esporta-cartella").textContent = letto.cartella;
    comandi();
  }

  /* Rilegge i dati della finestra; `comando` può prima chiedere un'altra cartella. */
  async function leggi(comando) {
    const mia = sessione;
    try {
      /* Nome e shift sono quelli dello shift appena scritto. */
      await scrittura;
      const nuovo = await invoke(comando);
      if (mia === sessione) mostra(nuovo);
    } catch (e) {
      if (mia === sessione) fallita(String(e));
    }
  }

  async function esporta() {
    const mia = sessione;
    const eventi = $("esporta-eventi").checked;
    const media = $("esporta-media").checked ? vistaGrafico.media() : null;
    const contenuto = [
      "Segnale originale, EMG in mV",
      media && `Media mobile di ${media} s, secondo canale`,
      eventi && letto.voci,
      `Shift temporale: ${letto.scarto}`,
    ].filter(Boolean);
    const avanza = (percento) => {
      $("esporta-barra").value = percento;
      $("esporta-percento").textContent = `${percento}%`;
    };
    avanza(0);
    passa("corso");
    const avanzamento = new window.__TAURI__.core.Channel();
    avanzamento.onmessage = avanza;
    let nome;
    numero += 1;
    try {
      nome = await invoke("esporta", { eventi, media, numero, avanzamento });
    } catch (e) {
      if (mia === sessione) fallita(String(e));
      return;
    }
    if (mia !== sessione) return;
    /* Annullata: si torna alle scelte. */
    if (nome === null) {
      passa("scelta");
      leggi("finestra_esporta");
      return;
    }
    $("esporta-fatto-nome").textContent = nome;
    $("esporta-contenuto").replaceChildren(...contenuto.map((testo) => el("li", testo)));
    avviso("esporta-mostra-errore", null);
    passa("fatta");
  }

  const ferma = () => invoke("annulla_esportazione", { numero });

  $("esporta-apri").addEventListener("click", async () => {
    /* Le rimozioni in attesa finiscono prima: riassunto ed export le devono già contare. */
    const errore = await rimozioniInAttesa();
    mostraErrore(errore);
    if (errore) return;
    letto = null;
    comandi();
    /* La media si esporta con l'ampiezza che si vede sul grafico: spenta, non si può. */
    const media = vistaGrafico.media();
    $("esporta-media").checked = media !== null;
    $("esporta-media").disabled = media === null;
    $("esporta-media-testo").textContent = media === null
      ? "Per includerla accendi \"Media mobile\" sopra il grafico."
      : `EMG, ${media} s: un secondo canale, senza i tratti difettosi.`;
    passa("scelta");
    finestra.showModal();
    leggi("finestra_esporta");
  });
  $("esporta-eventi").addEventListener("change", comandi);
  $("esporta-cambia").addEventListener("click", () => leggi("scegli_cartella_esportazione"));
  $("esporta-avvia").addEventListener("click", esporta);
  $("esporta-ferma").addEventListener("click", ferma);
  $("esporta-riprova").addEventListener("click", () => {
    passa("scelta");
    leggi("finestra_esporta");
  });
  $("sessione-mostra").addEventListener("click", async () => {
    mostraErrore(null);
    try {
      await invoke("mostra_sessione");
    } catch (e) {
      mostraErrore(String(e));
    }
  });
  $("esporta-mostra").addEventListener("click", async () => {
    try {
      await invoke("mostra_esportato");
    } catch (e) {
      avviso("esporta-mostra-errore", String(e));
    }
  });
  for (const nodo of document.querySelectorAll("[data-chiudi-esporta]")) {
    nodo.addEventListener("click", () => finestra.close());
  }
  /* Esc durante la scrittura annulla l'esportazione, non chiude la finestra. */
  finestra.addEventListener("cancel", (evento) => {
    if (parte !== "corso") return;
    evento.preventDefault();
    ferma();
  });
  finestra.addEventListener("close", () => {
    if (parte === "corso") ferma();
  });

  const CAMPI = ["shift-ore", "shift-minuti", "shift-secondi"];

  function mostraShift(shift) {
    const s = Math.abs(shift?.secondi ?? 0);
    /* Con zero resta il verso scelto: si sceglie anche prima di scrivere i numeri. */
    if (!shift) $("shift-verso").value = "1";
    else if (shift.secondi) $("shift-verso").value = shift.secondi < 0 ? "-1" : "1";
    const parti = [Math.floor(s / 3600), Math.floor(s / 60) % 60, s % 60];
    CAMPI.forEach((id, i) => {
      $(id).value = shift ? parti[i] : "";
    });
    $("shift-riassunto").textContent = shift?.testo ?? "";
    for (const campo of ["inizio", "fine"]) {
      $(`shift-${campo}`).textContent = shift?.[campo] ?? "";
      $(`shift-${campo}-originale`).textContent = shift?.[`${campo}_originale`] ?? "";
    }
    avviso("shift-guasto", shift?.guasto);
    $("shift-campi").disabled = !shift || Boolean(shift.guasto);
  }

  async function leggiShift() {
    const mia = sessione;
    try {
      const shift = await invoke("shift");
      if (mia === sessione) mostraShift(shift);
    } catch (e) {
      if (mia === sessione) mostraErrore(String(e));
    }
  }

  function salvaShift() {
    const [ore, minuti, secondi] = CAMPI.map((id) => Number($(id).value));
    const interi = [ore, minuti, secondi].every((n) => Number.isInteger(n) && n >= 0);
    if (!interi || minuti > 59 || secondi > 59 || CAMPI.some((id) => $(id).validity.badInput)) {
      avviso("shift-errore", "Scrivi numeri interi: i minuti e i secondi vanno da 0 a 59.");
      return;
    }
    const totale = Number($("shift-verso").value) * (ore * 3600 + minuti * 60 + secondi);
    const mia = sessione;
    scrittura = scrittura.then(async () => {
      if (mia !== sessione) return;
      try {
        await invoke("salva_scarto", { secondi: totale });
      } catch (e) {
        /* I campi restano com'erano scritti, con il motivo. */
        if (mia === sessione) avviso("shift-errore", String(e));
        return;
      }
      if (mia !== sessione) return;
      avviso("shift-errore", null);
      await leggiShift();
    });
  }

  /* Il nome del sensore sta nel titolo del grafico; la matita lo trasforma in un campo. */
  let nomeSensore = "";

  function chiudiRinomina() {
    $("sensore-modulo").hidden = true;
    $("titolo-segnale-riga").hidden = false;
  }

  function mostraSensore(sensore) {
    nomeSensore = sensore?.nome ?? "";
    $("titolo-segnale").textContent = $("titolo-segnale").title = `${nomeSensore || "Segnale"} (mV, 100 Hz)`;
    $("sensori-usati").replaceChildren(...(sensore?.usati ?? []).map((nome) => {
      const scelta = el("option");
      scelta.value = nome;
      return scelta;
    }));
    avviso("sensore-errore", sensore?.guasto);
    /* Nascosta, non spenta: `chiama()` riaccende i pulsanti. */
    $("sensore-rinomina").hidden = !sensore || Boolean(sensore.guasto);
  }

  async function leggiSensore() {
    const mia = sessione;
    try {
      const sensore = await invoke("sensore");
      if (mia === sessione) mostraSensore(sensore);
    } catch (e) {
      if (mia === sessione) mostraErrore(String(e));
    }
  }

  function annullaRinomina() {
    chiudiRinomina();
    avviso("sensore-errore", null);
    $("sensore-rinomina").focus();
  }

  function salvaSensore() {
    const nome = $("sensore").value;
    const mia = sessione;
    scrittura = scrittura.then(async () => {
      if (mia !== sessione) return;
      try {
        await invoke("salva_sensore", { nome });
      } catch (e) {
        /* Il campo resta com'era scritto, con il motivo. */
        if (mia === sessione) avviso("sensore-errore", String(e));
        return;
      }
      if (mia !== sessione) return;
      await leggiSensore();
      chiudiRinomina();
      $("sensore-rinomina").focus();
    });
  }

  $("sensore-rinomina").addEventListener("click", () => {
    $("sensore").value = nomeSensore;
    $("titolo-segnale-riga").hidden = true;
    $("sensore-modulo").hidden = false;
    $("sensore").select();
  });
  $("sensore-modulo").addEventListener("submit", (evento) => {
    evento.preventDefault();
    salvaSensore();
  });
  $("sensore-annulla").addEventListener("click", annullaRinomina);
  /* Sulla finestra, in cattura: viene prima dell'Esc della finestrella della nota. */
  window.addEventListener("keydown", (evento) => {
    if (evento.key !== "Escape" || !$("sensore-modulo").contains(evento.target)) return;
    /* Fermato qui: per il grafico Esc libererebbe il punto. */
    evento.preventDefault();
    annullaRinomina();
  }, true);
  document.addEventListener("notte", leggiSensore);

  for (const id of ["shift-verso", ...CAMPI]) $(id).addEventListener("change", salvaShift);

  document.addEventListener("notte", leggiShift);
  document.addEventListener("sessione", () => {
    sessione++;
    if (finestra.open) finestra.close();
    mostraShift(null);
    avviso("shift-errore", null);
    chiudiRinomina();
    mostraSensore(null);
  });
})();
