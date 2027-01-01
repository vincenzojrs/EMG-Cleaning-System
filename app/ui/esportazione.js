"use strict";

/* La finestra "Esporta", il box "Shift temporale" e il nome del sensore. Conteggi, nomi, ore e limiti li dà Rust. */

(() => {
  const finestra = $("esporta");
  const TITOLI = {
    scelta: "Esporta per Sleep Guardian",
    corso: "Esportazione in corso...",
    riuscita: "Esportazione riuscita",
    fallita: "Esportazione non riuscita",
  };
  const TESTI = {
    scelta: "Sleep Guardian riceve un solo file con tutti i dati. Scegli che cosa aggiungere al segnale originale: la sessione resta invariata.",
    corso: "Preparo il pacchetto. La sessione di partenza resta invariata.",
    riuscita: "La sessione di partenza è invariata. Importa questo file in Sleep Guardian. Se esporti e importi di nuovo, la registrazione si aggiorna senza doppioni.",
    fallita: "",
  };
  /* I pulsanti di ogni fase, sinistra e destra. */
  const TASTI = {
    scelta: ["Annulla", "Esporta"],
    corso: ["Annulla esportazione", ""],
    riuscita: ["Chiudi", "Mostra nella cartella"],
    fallita: ["Chiudi", "Riprova"],
  };
  let parte = "scelta";
  let letto = null; /* ciò che la finestra mostra */
  let motivo = null; /* l'errore di ciò che non è riuscito */
  let daRileggere = false; /* non riuscita è la lettura: "Riprova" torna alle scelte */
  let scritto = null; /* il nome del pacchetto creato */
  let shiftInvalido = false; /* nei campi dello Shift c'è un valore che non vale */
  let sessione = 0; /* le risposte per una sessione di prima si scartano */
  /* Ogni esportazione ha il suo numero; partendo dall'ora non si ripete ricaricando la pagina. */
  let numero = Date.now();
  /* Le scritture di shift e sensore vanno una dopo l'altra, così vale l'ultima. */
  let scrittura = Promise.resolve();

  /* Con gli eventi spuntati e illeggibili non si esporta: la spunta la toglie chi usa l'app. */
  function impedimento() {
    return letto?.blocco
      || (shiftInvalido ? "Shift temporale non valido: correggilo prima di esportare." : null)
      || ($("esporta-eventi").checked ? letto?.senza_eventi : null);
  }

  function avviso(id, testo) {
    $(id).textContent = testo ?? "";
    $(id).hidden = !testo;
  }

  /* Che cosa si vede in ogni fase. */
  function disegna() {
    const scegliendo = parte === "scelta";
    const fallita = parte === "fallita";
    const errore = scegliendo ? impedimento() : motivo;
    $("esporta-titolo").textContent = TITOLI[parte];
    avviso("esporta-testo", TESTI[parte]);
    avviso("esporta-fuso", scegliendo ? letto?.fuso : null);
    avviso("esporta-errore", errore);
    $("esporta-scelte").hidden = !scegliendo;
    $("esporta-originale-testo").textContent = `Sempre incluso: EMG in mV a 100 Hz, compresi i tratti difettosi${
      letto && letto.scarto !== "Nessuno" && !shiftInvalido ? ", agli orari spostati dallo Shift temporale" : ""}.`;
    $("esporta-avanzamento").hidden = parte !== "corso";
    $("esporta-destinazione").hidden = parte === "corso" || !letto;
    $("esporta-riga-orari").hidden = !scegliendo || shiftInvalido;
    $("esporta-riga-cartella").hidden = $("esporta-cambia").hidden = parte === "riuscita";
    $("esporta-riga-contenuto").hidden = parte !== "riuscita";
    $("esporta-nome-titolo").textContent = fallita && !daRileggere ? "Pacchetto non creato" : "Pacchetto";
    $("esporta-nome").textContent = (parte === "riuscita" ? scritto : letto?.nome) ?? "";
    $("esporta-voci").textContent = letto ? `${letto.voci} Quelli eliminati restano fuori.` : "";
    $("esporta-orari").textContent = !letto ? ""
      : letto.scarto === "Nessuno" ? "Come registrati: nessuno shift temporale."
        : `Shift temporale di ${letto.scarto}: si applica a tutto il pacchetto.`;
    $("esporta-cartella").textContent = letto?.cartella ?? "";
    const [sinistra, destra] = TASTI[parte];
    $("esporta-annulla").textContent = sinistra;
    $("esporta-avvia").textContent = destra;
    $("esporta-avvia").hidden = !destra;
    $("esporta-avvia").disabled = scegliendo && (!letto || Boolean(errore));
  }

  function passa(nome, errore = null) {
    parte = nome;
    motivo = errore;
    disegna();
    if (finestra.open) $("esporta-titolo").focus();
  }

  function lettura(errore) {
    daRileggere = true;
    passa("fallita", errore);
  }

  /* Rilegge i dati della finestra; `comando` può prima chiedere un'altra cartella. */
  async function leggi(comando) {
    const mia = sessione;
    try {
      /* Nome e shift sono quelli dello shift appena scritto. */
      await scrittura;
      const nuovo = await invoke(comando);
      if (mia !== sessione) return;
      letto = nuovo;
      disegna();
    } catch (e) {
      if (mia === sessione) lettura(String(e));
    }
  }

  async function esporta() {
    const mia = sessione;
    const eventi = $("esporta-eventi").checked;
    const media = $("esporta-media").checked ? vistaGrafico.media() : null;
    const contenuto = [
      "Segnale originale: EMG in mV",
      eventi && `Note e avvenimenti: ${letto.voci.replace(/\.$/, "")}`,
      media && `Medie mobili: Segnale ${media} s`,
      `Shift temporale: ${letto.scarto}`,
    ].filter(Boolean);
    const avanza = (percento) => {
      $("esporta-barra").setAttribute("aria-valuenow", percento);
      $("esporta-barra").firstElementChild.style.width = `${percento}%`;
      $("esporta-percento").textContent = `${percento}%`;
    };
    avanza(0);
    daRileggere = false;
    passa("corso");
    const avanzamento = new window.__TAURI__.core.Channel();
    avanzamento.onmessage = avanza;
    let nome;
    numero += 1;
    try {
      nome = await invoke("esporta", { eventi, media, numero, avanzamento });
    } catch (e) {
      if (mia === sessione) {
        passa("fallita", `${e} La sessione è invariata e non è rimasto nessun file incompleto. Riprova usa le stesse scelte.`);
      }
      return;
    }
    if (mia !== sessione) return;
    /* Annullata: si torna alle scelte. */
    if (nome === null) {
      passa("scelta");
      leggi("finestra_esporta");
      return;
    }
    scritto = nome;
    $("esporta-contenuto").replaceChildren(...contenuto.map((testo) => el("li", testo)));
    passa("riuscita");
  }

  const ferma = () => invoke("annulla_esportazione", { numero });

  $("esporta-apri").addEventListener("click", async () => {
    /* Una nota scritta e non salvata non si perde senza una domanda. Una rimozione può fallire
       mentre c'è la domanda: rimuovi() lo scrive in `nonRimossa`. */
    nonRimossa = null;
    if (!(await vistaGrafico.puoLasciare())) return;
    if (nonRimossa) {
      mostraErrore(nonRimossa);
      return;
    }
    /* Le rimozioni in attesa finiscono prima: riassunto ed export le devono già contare. */
    const errore = await rimozioniInAttesa();
    mostraErrore(errore);
    if (errore) return;
    letto = null;
    daRileggere = false;
    /* La media si esporta con l'ampiezza che si vede sul grafico: spenta, non si può. */
    const media = vistaGrafico.media();
    $("esporta-media").checked = media !== null;
    $("esporta-media").disabled = media === null;
    $("esporta-media-testo").textContent = media === null
      ? "Per includerle accendi \"Media mobile\" sopra il grafico."
      : `EMG, ${media} s: un secondo canale, senza i tratti difettosi.`;
    passa("scelta");
    finestra.showModal();
    $("esporta-titolo").focus();
    leggi("finestra_esporta");
  });
  $("esporta-eventi").addEventListener("change", disegna);
  $("esporta-cambia").addEventListener("click", () => leggi("scegli_cartella_esportazione"));
  $("esporta-avvia").addEventListener("click", async () => {
    if (parte === "riuscita") {
      try {
        await invoke("mostra_esportato");
      } catch (e) {
        passa("riuscita", String(e));
      }
    } else if (parte === "fallita" && daRileggere) {
      daRileggere = false;
      passa("scelta");
      leggi("finestra_esporta");
    } else if (parte !== "corso") {
      esporta();
    }
  });
  $("esporta-annulla").addEventListener("click", () => {
    if (parte === "corso") ferma();
    else finestra.close();
  });
  $("sessione-mostra").addEventListener("click", async () => {
    mostraErrore(null);
    try {
      await invoke("mostra_sessione");
    } catch (e) {
      mostraErrore(String(e));
    }
  });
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

  let shiftSalvato = null;

  /* Con un valore che non vale, il riassunto e "Con lo shift" non mostrano orari. */
  function riassumi() {
    $("shift-riassunto").textContent = shiftInvalido ? "Non valido" : shiftSalvato?.testo ?? "";
    for (const campo of ["inizio", "fine"]) {
      $(`shift-${campo}`).textContent = shiftInvalido ? "-" : shiftSalvato?.[campo] ?? "";
      $(`shift-${campo}-originale`).textContent = shiftSalvato?.[`${campo}_originale`] ?? "";
    }
  }

  function mostraShift(shift) {
    shiftInvalido = false;
    shiftSalvato = shift;
    const s = Math.abs(shift?.secondi ?? 0);
    /* Con zero resta il verso scelto: si sceglie anche prima di scrivere i numeri. */
    if (!shift) $("shift-verso").value = "1";
    else if (shift.secondi) $("shift-verso").value = shift.secondi < 0 ? "-1" : "1";
    const parti = [Math.floor(s / 3600), Math.floor(s / 60) % 60, s % 60];
    CAMPI.forEach((id, i) => {
      $(id).value = shift ? parti[i] : "";
    });
    riassumi();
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
    shiftInvalido = !interi || minuti > 59 || secondi > 59 || ore * 3600 + minuti * 60 + secondi > 86400
      || CAMPI.some((id) => $(id).validity.badInput);
    riassumi();
    if (shiftInvalido) {
      avviso("shift-errore", "Shift temporale non valido: scrivi numeri interi senza segno, con minuti e secondi da 0 a 59, al massimo 24 ore.");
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
