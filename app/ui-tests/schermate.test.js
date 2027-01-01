"use strict";
// Le schermate di EMGPAP, con gli script veri: node --test app/ui-tests/*.test.js
const test = require("node:test");
const assert = require("node:assert/strict");
const { apri } = require("./schermate.js");

const GUASTO = "Non riesco a salvare le note: prova.";

// Una rimozione in attesa, che fallirà quando parte.
async function conRimozione() {
  const p = await apri();
  p.guasti.rimuovi_nota = GUASTO;
  await p.premi('#tabella-voci [data-fuoco="rimuovi 1"]');
  return p;
}

const siLegge = (p) => {
  assert.equal(p.$("errore").textContent, GUASTO);
  assert.equal(p.$("errore").visibile(), true);
};

test("rimozione fallita premendo Apri: l'errore si vede nell'elenco e non si apre", async () => {
  const p = await conRimozione();
  await p.premi("#cons-torna");
  p.chiamati.length = 0;
  await p.premi('[data-fuoco="apri altra"]');
  siLegge(p);
  assert.equal(p.$("cons-elenco").visibile(), true);
  assert.equal(p.chiamati.includes("apri"), false);
});

test("rimozione fallita premendo Chiudi sessione: si resta sulla notte, con l'errore", async () => {
  const p = await conRimozione();
  await p.premi("#chiudi");
  siLegge(p);
  assert.equal(p.$("cons-grafico-vista").visibile(), true);
  assert.equal(p.chiamati.includes("chiudi_sessione"), false);
});

test("rimozione fallita premendo Esporta: l'errore si vede e la finestra non si apre", async () => {
  const p = await conRimozione();
  await p.premi("#esporta-apri");
  siLegge(p);
  assert.equal(p.$("esporta").open, false);
});
