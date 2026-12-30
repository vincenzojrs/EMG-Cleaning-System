"use strict";

/* Il pad: durata minima in orizzontale, intensità minima sopra il riposo in verticale, su assi
   logaritmici. Mentre si muove, Rust ricalcola i segnaposti; al rilascio salva.
   `vistaGrafico` è di consultazione.js. */

(() => {
  const tela = $("pad-tela");
  const SINISTRA = 52;
  const DESTRA = 10;
  const ALTO = 10;
  const BASSO = 34;
  /* Gli stessi limiti di Rust. La durata va a passi di 10 ms, un campione. */
  const ASSI = {
    durata: { minimo: 50, massimo: 5000, passo: 10 },
    soglia: { minimo: 5, massimo: 200, passo: 1 },
  };
  const secondi = (ms) => `${(ms / 1000).toLocaleString("it-IT")} s`;
  const millivolt = (mv) => `+${mv} mV`;
  const TESTI = { durata: secondi, soglia: millivolt };
  const nellAsse = ({ minimo, massimo }, v) => Math.log(v / minimo) / Math.log(massimo / minimo);
  const dallAsse = ({ minimo, massimo, passo }, quota) =>
    Math.round((minimo * (massimo / minimo) ** Math.max(0, Math.min(1, quota))) / passo) * passo;
  /* I cursori scorrono un elenco di valori diversi: ogni freccia ne cambia uno. */
  const VALORI = Object.fromEntries(Object.entries(ASSI).map(([nome, asse]) =>
    [nome, [...new Set(Array.from({ length: 101 }, (_, i) => dallAsse(asse, i / 100)))]]));

  let valori = null; /* `{ durata, soglia }`; `null` finché la notte non è arrivata */
  let quanti = 0;
  let punti = [];
  let trascino = false;
  let daMuovere = false;
  let daSalvare = false;
  let inCorso = false;
  let sessione = 0; /* le risposte per una sessione di prima si scartano */

  function errore(testo) {
    $("pad-errore").textContent = testo ?? "";
    $("pad-errore").hidden = !testo;
  }

  function scrivi() {
    for (const nome of Object.keys(ASSI)) {
      const cursore = $(`pad-${nome}`);
      const testo = valori ? TESTI[nome](valori[nome]) : "";
      cursore.disabled = !valori;
      cursore.setAttribute("aria-valuetext", testo);
      $(`pad-${nome}-valore`).textContent = testo;
    }
    const detti = quanti === 1 ? "1 segnaposto" : `${quanti} segnaposti`;
    $("pad-regola").textContent = valori
      ? `Da ${secondi(valori.durata)}, da ${millivolt(valori.soglia)}: ${detti}.`
      : "";
    if (valori) $("notte-segnaposti").textContent = quanti;
    tela.setAttribute("aria-label", `Pad di durata e intensità. ${$("pad-regola").textContent} Da tastiera si usano i due cursori qui sotto.`);
  }

  /* I cursori si spostano solo se il valore non è già il loro, così le frecce avanzano. */
  function cursori() {
    for (const nome of Object.keys(ASSI)) {
      const elenco = VALORI[nome];
      const vicino = elenco.reduce((a, v, i) => (Math.abs(v - valori[nome]) < Math.abs(elenco[a] - valori[nome]) ? i : a), 0);
      $(`pad-${nome}`).value = vicino;
    }
  }

  function dipingi() {
    const larghezza = tela.clientWidth;
    const altezza = tela.clientHeight;
    /* Nascosto: si ridisegna quando torna visibile. */
    if (!larghezza) return;
    const css = getComputedStyle(tela);
    const colore = (nome) => css.getPropertyValue(nome).trim();
    const g = tela.getContext("2d");
    const rapporto = window.devicePixelRatio || 1;
    tela.width = larghezza * rapporto;
    tela.height = altezza * rapporto;
    g.scale(rapporto, rapporto);
    g.clearRect(0, 0, larghezza, altezza);
    g.font = `12px ${css.fontFamily}`;
    const largo = larghezza - SINISTRA - DESTRA;
    const alto = altezza - ALTO - BASSO;
    const x = (quota) => SINISTRA + quota * largo;
    const y = (quota) => ALTO + (1 - quota) * alto;

    g.fillStyle = colore("--superficie-quieta");
    g.fillRect(SINISTRA, ALTO, largo, alto);
    const scelto = valori && [nellAsse(ASSI.durata, valori.durata), nellAsse(ASSI.soglia, valori.soglia)];
    if (scelto) {
      g.fillStyle = colore("--accento-tenue");
      g.fillRect(x(scelto[0]), ALTO, x(1) - x(scelto[0]), y(scelto[1]) - ALTO);
    }
    for (const [durata, soglia] of punti) {
      const preso = scelto && durata >= scelto[0] && soglia >= scelto[1];
      g.fillStyle = preso ? colore("--accento-pieno") : css.color;
      g.fillRect(x(durata) - 1.5, y(soglia) - 1.5, 3, 3);
    }

    g.fillStyle = colore("--testo-secondario");
    g.textBaseline = "top";
    for (const [ms, allinea] of [[50, "left"], [500, "center"], [5000, "right"]]) {
      g.textAlign = allinea;
      g.fillText(secondi(ms), x(nellAsse(ASSI.durata, ms)), ALTO + alto + 4);
    }
    g.textAlign = "center";
    g.fillText("durata", x(0.5), ALTO + alto + 19);
    g.textAlign = "right";
    for (const [mv, linea] of [[5, "bottom"], [40, "middle"], [200, "top"]]) {
      g.textBaseline = linea;
      g.fillText(`${mv} mV`, SINISTRA - 4, y(nellAsse(ASSI.soglia, mv)));
    }

    if (scelto) {
      g.strokeStyle = colore("--accento-pieno");
      g.lineWidth = 1.5;
      g.strokeRect(x(scelto[0]), ALTO, x(1) - x(scelto[0]), y(scelto[1]) - ALTO);
      g.fillStyle = colore("--accento-pieno");
      g.beginPath();
      g.arc(x(scelto[0]), y(scelto[1]), 6, 0, 2 * Math.PI);
      g.fill();
    }
  }

  function aggiorna() {
    scrivi();
    dipingi();
  }

  /* Una richiesta per volta; se intanto il pad si è mosso, poi l'ultima posizione. */
  async function lavora() {
    if (inCorso) return;
    inCorso = true;
    while (daMuovere || daSalvare) {
      const mia = sessione;
      const salvo = !daMuovere;
      if (salvo) daSalvare = false;
      else daMuovere = false;
      try {
        if (salvo) {
          const voci = await invoke("salva_regolazione");
          if (mia !== sessione) continue;
          errore(null);
          vistaGrafico.voci(voci);
          vistaGrafico.ricarica();
        } else {
          const vista = vistaGrafico.disegnato();
          if (!vista) continue;
          const nuovi = await invoke("muovi", {
            sogliaMv: valori.soglia,
            durataMs: valori.durata,
            vista: [vista.da_ms, vista.a_ms],
          });
          if (mia !== sessione) continue;
          quanti = nuovi.quanti;
          vistaGrafico.segnaposti(nuovi);
          aggiorna();
        }
      } catch (e) {
        if (mia !== sessione) continue;
        errore(String(e));
        if (!salvo) continue;
        /* Non salvato: pad, intestazione, grafico e tabella si rileggono, così concordano. */
        try {
          const voci = await invoke("voci");
          if (mia !== sessione) continue;
          vistaGrafico.voci(voci);
          vistaGrafico.ricarica();
        } catch {
          /* Resta l'errore del salvataggio. */
        }
      }
    }
    inCorso = false;
  }

  function muovi(nuovi) {
    if (!valori || (nuovi.durata === valori.durata && nuovi.soglia === valori.soglia)) return;
    valori = nuovi;
    aggiorna();
    daMuovere = true;
    lavora();
  }

  function salva() {
    if (!valori) return;
    daSalvare = true;
    lavora();
  }

  /* La regolazione e il conteggio che arrivano con il grafico: non mentre il pad si muove. */
  vistaGrafico.pad = (segnaposti) => {
    if (trascino || daMuovere || daSalvare || inCorso) return;
    valori = { durata: segnaposti.durata_ms, soglia: segnaposti.soglia_mv };
    quanti = segnaposti.quanti;
    cursori();
    aggiorna();
  };

  function punta(evento) {
    const riquadro = tela.getBoundingClientRect();
    muovi({
      durata: dallAsse(ASSI.durata, (evento.clientX - riquadro.left - SINISTRA) / (riquadro.width - SINISTRA - DESTRA)),
      soglia: dallAsse(ASSI.soglia, 1 - (evento.clientY - riquadro.top - ALTO) / (riquadro.height - ALTO - BASSO)),
    });
    if (valori) cursori();
  }
  function lascia() {
    if (!trascino) return;
    trascino = false;
    salva();
  }
  tela.addEventListener("pointerdown", (evento) => {
    if (evento.button !== 0 || !valori) return;
    tela.setPointerCapture(evento.pointerId);
    trascino = true;
    punta(evento);
  });
  tela.addEventListener("pointermove", (evento) => {
    if (trascino) punta(evento);
  });
  tela.addEventListener("pointerup", lascia);
  tela.addEventListener("pointercancel", lascia);

  for (const nome of Object.keys(ASSI)) {
    const cursore = $(`pad-${nome}`);
    cursore.max = VALORI[nome].length - 1;
    cursore.addEventListener("input", () => {
      if (valori) muovi({ ...valori, [nome]: VALORI[nome][cursore.value] });
    });
    cursore.addEventListener("change", salva);
  }

  document.addEventListener("notte", async () => {
    const mia = sessione;
    try {
      const letti = await invoke("punti_pad");
      if (mia !== sessione) return;
      punti = letti;
      dipingi();
    } catch (e) {
      if (mia === sessione) errore(String(e));
    }
  });
  document.addEventListener("sessione", () => {
    sessione++;
    valori = null;
    punti = [];
    quanti = 0;
    trascino = daMuovere = daSalvare = false;
    errore(null);
    aggiorna();
  });

  new ResizeObserver(dipingi).observe(tela);
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", dipingi);
})();
