"use strict";

/* Mouse e tastiera sul grafico: gli stessi gesti di PolarPAP e Sleep Guardian.
   La vista, il punto e il disegno sono di consultazione.js, che li offre in `vistaGrafico`. */

(() => {
  const PARTENZA = 5; /* prima di 5 px è un clic, non un trascinamento */
  const g = vistaGrafico;
  let trascino = null;

  for (const tela of document.querySelectorAll(".chart canvas")) {
    tela.addEventListener("pointerdown", (evento) => {
      const disegnato = g.disegnato();
      if (evento.button !== 0 || !disegnato) return;
      tela.setPointerCapture(evento.pointerId);
      const da = g.istante(tela, evento, disegnato);
      trascino = {
        x: evento.clientX, disegnato, finestra: g.finestra(), sposta: evento.shiftKey, da, a: da, mosso: false,
      };
    });
    tela.addEventListener("pointermove", (evento) => {
      const disegnato = g.disegnato();
      if (!disegnato) return;
      if (trascino && (trascino.mosso || Math.abs(evento.clientX - trascino.x) >= PARTENZA)) {
        trascino.mosso = true;
        if (trascino.sposta) {
          const [da, a] = trascino.finestra;
          g.zoom(da - ((evento.clientX - trascino.x) / g.largo(tela)) * (a - da), a - da);
        } else {
          trascino.a = g.istante(tela, evento, trascino.disegnato);
          g.seleziona([Math.min(trascino.da, trascino.a), Math.max(trascino.da, trascino.a)]);
        }
      }
      g.passa(g.dentro(tela, evento) ? g.istante(tela, evento, disegnato) : null, evento);
    });
    tela.addEventListener("pointerup", (evento) => {
      const fatto = trascino;
      trascino = null;
      g.seleziona(null);
      if (!fatto || fatto.sposta) return;
      const [da, a] = [Math.min(fatto.da, fatto.a), Math.max(fatto.da, fatto.a)];
      if (!fatto.mosso) g.scegli(fatto.da, evento);
      /* Con la nota aperta il tratto è suo; altrimenti ingrandisce. */
      else if (!g.trascinato(da, a, fatto.disegnato.a_ms)) g.zoom(da, a - da);
    });
    tela.addEventListener("pointercancel", () => {
      trascino = null;
      g.seleziona(null);
    });
    tela.addEventListener("pointerleave", () => {
      if (!trascino) g.passa(null);
    });
    tela.addEventListener("dblclick", (evento) => {
      const disegnato = g.disegnato();
      if (disegnato && !evento.shiftKey) g.apriNota(g.istante(tela, evento, disegnato));
    });
  }

  document.addEventListener("keydown", (evento) => {
    const disegnato = g.disegnato();
    if (!disegnato || $("cons-grafico-vista").closest("[hidden]")) return;
    if (evento.defaultPrevented || evento.altKey || evento.ctrlKey || evento.metaKey) return;
    /* Nei campi e con un dialogo aperto i tasti restano loro. */
    if (document.querySelector("dialog[open]") || evento.target.closest?.("input, select, textarea")) return;
    const sulGrafico = Boolean(evento.target.closest?.(".chart"));
    const verso = { ArrowLeft: -1, ArrowRight: 1 }[evento.key];
    if (evento.key === "Escape") {
      if (g.punto() !== null) g.libera();
      else g.notteIntera();
    } else if (evento.key === "a" || evento.key === "A") {
      /* Spento senza un punto fissato: allora non fa niente. */
      $("annota").click();
    } else if (evento.key === "Enter" && sulGrafico) {
      if (!evento.repeat) g.invio();
    } else if (verso && evento.shiftKey) {
      g.passo(verso);
    } else if (verso) {
      g.sposta(verso < 0 ? "indietro" : "avanti");
    } else if ((evento.key === "Home" || evento.key === "End") && sulGrafico) {
      g.fissa(evento.key === "Home" ? disegnato.da_ms : disegnato.a_ms);
    } else {
      return;
    }
    evento.preventDefault();
  });

  document.addEventListener("sessione", () => {
    trascino = null;
  });
})();
