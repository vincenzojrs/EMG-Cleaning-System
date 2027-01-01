"use strict";
// Colonna, tabella e testata della notte di EMGPAP, con gli script veri:
// node --test app/ui-tests/*.test.js
const test = require("node:test");
const assert = require("node:assert/strict");
const { apri } = require("./schermate.js");

const colonna = (p) => p.document.querySelectorAll("#colonna-righe li");
const tabella = (p) => p.document.querySelectorAll("#tabella-voci tr");
const scelte = (righe) => righe.map((r) => r.querySelector(".voce-riga").getAttribute("aria-current") === "true");
const freccia = async (p, lista, riga, key) => {
  p.$(lista).emetti("keydown", { key, target: riga.querySelector(".voce-riga") });
  await p.calma();
};

test("la colonna mostra il testo della nota e il conteggio", async () => {
  const p = await apri();
  await p.premi('[data-colonna="tutte"]');
  assert.deepEqual(colonna(p).map((li) => li.querySelector(".avv-testo").textContent), ["Prima prova", "Seconda prova", "Lunga"]);
  assert.equal(p.$("colonna-conta").textContent, "3 in elenco");
});

test("la colonna è un solo fermo del Tab e si scorre con Su e Giù", async () => {
  const p = await apri();
  const fermi = () => colonna(p).map((li) => li.querySelectorAll("button").every((b) => b.tabIndex === 0));
  assert.deepEqual(fermi(), [true, false, false]);
  await freccia(p, "colonna-righe", colonna(p)[0], "ArrowDown");
  assert.deepEqual(fermi(), [false, true, false]);
  assert.deepEqual(scelte(colonna(p)), [false, true, false]);
  assert.equal(p.document.activeElement, colonna(p)[1].querySelector(".voce-riga"));
  assert.match(p.$("cons-punto").textContent, /alle 00:00:20/);
});

test("un clic su una riga della tabella fissa lì il punto, e la sceglie anche in colonna; Esc toglie la scelta", async () => {
  const p = await apri();
  const riga = () => tabella(p).find((tr) => tr.dataset.chiave === "n2");
  riga().emetti("click", { target: riga().querySelector("td") });
  await p.calma();
  assert.match(p.$("cons-punto").textContent, /alle 00:00:20/);
  assert.equal(riga().querySelector(".voce-riga").getAttribute("aria-current"), "true");
  assert.equal(colonna(p)[1].querySelector(".voce-riga").getAttribute("aria-current"), "true");
  p.document.emetti("keydown", { key: "Escape", target: riga().querySelector(".voce-riga") });
  await p.calma();
  assert.equal(riga().querySelector(".voce-riga").getAttribute("aria-current"), null);
});

test("un difetto scelto in tabella resta scelto, anche se la colonna non lo ha", async () => {
  const difetto = {
    genere: "difetto", famiglia: "sospetto", voce: "Saturazione", n: "D1", id: null, dettaglio: "meno di 1 s",
    inizio: "01:00:40", inizio_ms: 40_000, fine: "01:00:41", stato: "Automatico", tratto: null,
  };
  const p = await apri({ prepara: (dati) => { dati.difetti = [difetto]; } });
  const riga = () => tabella(p).find((tr) => tr.dataset.chiave === "dD1");
  riga().emetti("click", { target: riga().querySelector("td") });
  await p.calma();
  assert.equal(riga().querySelector(".voce-riga").getAttribute("aria-current"), "true");
});

test("il filtro per tipo c'è con Rilevati ed è lo stesso della colonna", async () => {
  const p = await apri();
  assert.equal(p.$("voci-tipo").visibile(), false);
  await p.premi('[data-filtro="rilevati"]');
  assert.equal(p.$("voci-tipo").visibile(), true);
  assert.equal(tabella(p).length, 1);
  p.$("voci-tipo").value = "breve";
  p.$("voci-tipo").emetti("change");
  await p.calma();
  assert.equal(tabella(p).length, 0);
  assert.equal(p.$("voci-nessuna").visibile(), true);
  assert.equal(p.uno('[data-colonna="breve"]').getAttribute("aria-pressed"), "true");
  await p.premi('[data-colonna="lunga"]');
  assert.equal(p.$("voci-tipo").value, "lunga");
  assert.equal(tabella(p).length, 1);
});

test("oltre 500 righe la tabella dice quante restano", async () => {
  /* Rust manda solo le prime: il totale arriva a parte. */
  const p = await apri({
    prepara: (dati) => {
      dati.segnaposti = Array.from({ length: 500 }, (_, i) => [i * 100, i * 100 + 50]);
      dati.totale = 1429;
    },
  });
  await p.premi("#titolo-voci");
  assert.equal(tabella(p).length, 500);
  /* 1429 rilevati e 2 note. */
  assert.equal(p.$("voci-altre").textContent, "Altri 931: restringi con i filtri");
});

test("i dettagli della sessione sono aperti da 1000 px, chiusi sotto, anche dopo un'altra apertura", async () => {
  assert.equal((await apri()).$("dettagli").open, true);
  assert.equal((await apri({ largo: false })).$("dettagli").open, false);
});
