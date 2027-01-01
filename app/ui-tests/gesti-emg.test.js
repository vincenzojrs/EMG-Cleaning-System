"use strict";
// Mouse e tastiera sul grafico di EMGPAP, con gli script veri: node --test app/ui-tests/*.test.js
// La notte finta dura 60 s e il grafico è largo 900 px: 844 coi dati, dopo 48 di margine.
const test = require("node:test");
const assert = require("node:assert/strict");
const { apri } = require("./schermate.js");

const SINISTRA = 48;
const LARGO = 844;
const x = (quota) => SINISTRA + quota * LARGO;

async function notte() {
  const p = await apri();
  const tela = p.$("cons-grafico");
  const manda = async (tipo, quota, dati = {}) => {
    tela.emetti(tipo, { button: 0, pointerId: 1, clientX: x(quota), clientY: 150, ...dati });
    await p.calma();
  };
  const clic = async (quota) => {
    await manda("pointerdown", quota);
    await manda("pointerup", quota);
  };
  const trascina = async (da, a, dati) => {
    await manda("pointerdown", da, dati);
    await manda("pointermove", a, dati);
    await manda("pointerup", a, dati);
  };
  // Il tasto arriva dal grafico, se non si dice da dove.
  const tasto = async (key, altro = {}, target = p.$("cons-riquadro")) => {
    p.document.emetti("keydown", { key, target, ...altro });
    await p.calma();
  };
  // La vista chiesta al navigatore, in secondi, e il punto fissato come lo legge chi non lo vede.
  const vista = () => {
    const [da, a] = p.uno(".navigatore-finestra").getAttribute("aria-valuetext").match(/\d\d:\d\d:\d\d/g)
      .map((ora) => Number(ora.slice(-2)) + 60 * Number(ora.slice(3, 5)));
    return [da, a];
  };
  const punto = () => /alle (\d\d:\d\d:\d\d)/.exec(p.$("cons-punto").textContent)?.[1] ?? null;
  const nota = () => p.uno("#finestrella form");
  const campo = (i) => p.document.querySelectorAll("#finestrella input")[i].value;
  return { ...p, manda, clic, trascina, tasto, vista, punto, nota, campo };
}

test("clic: fissa il punto, senza cambiare la vista", async () => {
  const p = await notte();
  await p.clic(0.25);
  assert.equal(p.punto(), "00:00:15");
  assert.deepEqual(p.vista(), [0, 60]);
});

test("trascinare: ingrandisce il tratto, anche all'indietro", async () => {
  const p = await notte();
  await p.trascina(0.75, 0.25);
  assert.deepEqual(p.vista(), [15, 45]);
});

test("Maiusc e trascinare: sposta la vista e non fissa niente", async () => {
  const p = await notte();
  await p.trascina(0.25, 0.75);
  await p.trascina(0.75, 0.5, { shiftKey: true });
  assert.deepEqual(p.vista(), [22, 52]);
  assert.equal(p.punto(), null);
});

test("doppio clic: apre la nota su quell'istante", async () => {
  const p = await notte();
  await p.clic(0.25);
  await p.clic(0.25);
  await p.manda("dblclick", 0.25);
  assert.equal(p.nota().hidden, false);
  assert.equal(p.campo(0), "00:00:15");
});

test("con la nota aperta il clic sceglie l'istante e il trascinamento l'intervallo", async () => {
  const p = await notte();
  await p.manda("dblclick", 0.25);
  await p.clic(0.5);
  assert.deepEqual([p.campo(0), p.campo(1)], ["00:00:30", ""]);
  await p.trascina(0.25, 0.75);
  assert.deepEqual([p.campo(0), p.campo(1)], ["00:00:15", "00:00:45"]);
  assert.deepEqual(p.vista(), [0, 60]);
});

test("Esc: toglie il punto, e senza punto torna alla notte intera", async () => {
  const p = await notte();
  await p.trascina(0.25, 0.75);
  await p.clic(0.5);
  await p.tasto("Escape");
  assert.equal(p.punto(), null);
  assert.deepEqual(p.vista(), [15, 45]);
  await p.tasto("Escape");
  assert.deepEqual(p.vista(), [0, 60]);
});

test("A: apre la nota sul punto fissato; senza punto non fa niente", async () => {
  const p = await notte();
  await p.tasto("a");
  assert.equal(p.nota().hidden, true);
  await p.clic(0.25);
  await p.tasto("a");
  assert.equal(p.nota().hidden, false);
  assert.equal(p.campo(0), "00:00:15");
});

test("Invio sul grafico: il punto al centro della vista; fuori dal grafico niente", async () => {
  const p = await notte();
  await p.tasto("Enter", {}, p.$("cons-torna"));
  assert.equal(p.punto(), null);
  await p.tasto("Enter");
  assert.equal(p.punto(), "00:00:30");
});

test("frecce: spostano la vista dell'80 per cento", async () => {
  const p = await notte();
  await p.trascina(0, 0.25);
  await p.tasto("ArrowRight");
  assert.deepEqual(p.vista(), [12, 27]);
  await p.tasto("ArrowLeft");
  assert.deepEqual(p.vista(), [0, 15]);
});

test("Maiusc e frecce: spostano il punto, non la vista", async () => {
  const p = await notte();
  await p.clic(0.5);
  await p.tasto("ArrowRight", { shiftKey: true });
  assert.equal(p.punto(), "00:00:31");
  await p.tasto("ArrowLeft", { shiftKey: true });
  await p.tasto("ArrowLeft", { shiftKey: true });
  assert.equal(p.punto(), "00:00:29");
  assert.deepEqual(p.vista(), [0, 60]);
});

test("Inizio e Fine sul grafico: il punto ai bordi della vista", async () => {
  const p = await notte();
  await p.trascina(0.25, 0.75);
  await p.tasto("Home");
  assert.equal(p.punto(), "00:00:15");
  await p.tasto("End");
  assert.equal(p.punto(), "00:00:44");
});

test("nei campi i tasti restano al campo", async () => {
  const p = await notte();
  await p.clic(0.5);
  await p.tasto("Escape", {}, p.$("sensore"));
  assert.equal(p.punto(), "00:00:30");
});

test("un trascinamento in corso quando cambia la sessione non fa niente", async () => {
  const p = await notte();
  await p.manda("pointerdown", 0.25);
  await p.manda("pointermove", 0.75);
  p.document.emetti("sessione");
  await p.manda("pointerup", 0.75);
  assert.deepEqual(p.vista(), [0, 60]);
});

test("a grafico nascosto i tasti non muovono niente", async () => {
  const p = await notte();
  await p.trascina(0.25, 0.75);
  await p.premi("#cons-torna");
  const chieste = p.chiamati.filter((c) => c === "grafico").length;
  for (const key of ["Escape", "ArrowRight", "+"]) await p.tasto(key, {}, p.document.body);
  assert.deepEqual(p.vista(), [15, 45]);
  assert.equal(p.chiamati.filter((c) => c === "grafico").length, chieste);
});

for (const [verso, prima, tasto, atteso] of [
  ["avanti", [0.25, 0.75], "ArrowRight", "00:00:45"],
  ["indietro", [0.5, 1], "ArrowLeft", "00:00:21"],
]) {
  test(`con la nota aperta, spostata la vista ${verso}, Invio scrive l'ora della vista chiesta anche prima del grafico nuovo`, async () => {
    const p = await notte();
    await p.trascina(...prima);
    await p.manda("dblclick", 0.5);
    p.fermi.grafico = null;
    await p.tasto(tasto);
    await p.tasto("Enter");
    assert.equal(p.campo(0), atteso);
  });
}

test("a nota chiusa Invio prima del grafico nuovo fissa il punto nella vista chiesta", async () => {
  const p = await notte();
  await p.trascina(0.25, 0.75);
  p.fermi.grafico = null;
  await p.tasto("ArrowRight");
  await p.tasto("Enter");
  p.fermi.grafico();
  await p.calma();
  assert.deepEqual(p.vista(), [30, 60]);
  assert.equal(p.punto(), "00:00:45");
});

for (const [nome, prima, tasti, atteso] of [
  ["destra, poi Fine", [0.25, 0.75], [["ArrowRight"], ["End"]], "00:00:59"],
  ["destra, poi Maiusc e destra", [0.25, 0.75], [["ArrowRight"], ["ArrowRight", { shiftKey: true }]], "00:00:46"],
  ["destra, Invio, Maiusc e destra", [0.25, 0.75], [["ArrowRight"], ["Enter"], ["ArrowRight", { shiftKey: true }]], "00:00:46"],
  ["sinistra, poi Inizio", [0.5, 1], [["ArrowLeft"], ["Home"]], "00:00:06"],
]) {
  test(`${nome}, prima del grafico nuovo: il punto sta nella vista chiesta`, async () => {
    const p = await notte();
    await p.trascina(...prima);
    p.fermi.grafico = null;
    for (const [key, altro] of tasti) await p.tasto(key, altro);
    p.fermi.grafico();
    await p.calma();
    assert.equal(p.punto(), atteso);
  });
}

// La vista chiesta è [30, 60] e a video c'è ancora [15, 45].
async function zoomInArrivo({ nota } = {}) {
  const p = await notte();
  await p.trascina(0.25, 0.75);
  if (nota) await p.manda("dblclick", 0.5);
  p.fermi.grafico = null;
  await p.tasto("ArrowRight");
  return p;
}

test("con la nota aperta il clic al margine destro, a zoom in arrivo, vale sul grafico a video", async () => {
  const p = await zoomInArrivo({ nota: true });
  await p.clic(1);
  assert.equal(p.campo(0), "00:00:44");
});

for (const [quota, atteso] of [[0, "00:00:15"], [1, "00:00:44"]]) {
  test(`a zoom in arrivo il clic a ${quota} del grafico fissa il punto dove si è cliccato`, async () => {
    const p = await zoomInArrivo();
    await p.clic(quota);
    assert.equal(p.punto(), atteso);
  });
}

test("un clic accanto a una fascia sottile la prende", async () => {
  const p = await notte();
  const clientY = p.finestra.etichette.BAR_TOP + 1;
  for (const tipo of ["pointerdown", "pointerup"]) await p.manda(tipo, 0.5, { clientX: x(0.5) - 5, clientY });
  assert.equal(p.punto(), "00:00:30");
});

test("vista che sta cambiando: un clic su una riga che sta uscendo la sceglie e ci mette il punto", async () => {
  const p = await notte();
  await p.premi('[data-colonna="tutte"]');
  p.fermi.grafico = null;
  await p.tasto("ArrowRight");
  await p.trascina(0.5, 0.75);
  const riga = () => p.uno('#colonna-righe [data-chiave="n1"] .voce-riga');
  await p.premi(riga());
  assert.equal(riga().getAttribute("aria-current"), "true");
  assert.equal(p.punto(), "00:00:10");
});

test("una riga della colonna iniziata prima della vista porta il punto al bordo di ciò che si vede", async () => {
  const p = await notte();
  p.dati.segnaposti = [[10_000, 30_000]];
  /* La notte si rilegge con il rilevato lungo, poi si ingrandisce da 20 s in avanti. */
  await p.trascina(1 / 3, 0.9);
  await p.premi('[data-colonna="tutte"]');
  await p.premi('#colonna-righe [data-chiave="s10000"] .voce-riga');
  assert.equal(p.punto(), "00:00:20");
});
