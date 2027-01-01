"use strict";
// Le schermate di EMGPAP, con gli script veri: node --test app/ui-tests/*.test.js
const test = require("node:test");
const assert = require("node:assert/strict");
const { apri } = require("./schermate.js");

const GUASTO = "Non riesco a scrivere il file: prova.";
const DETTO = `La nota non è stata eliminata: ${GUASTO}`;

// Una rimozione in attesa, che fallirà quando parte.
async function conRimozione() {
  const p = await apri();
  p.guasti.rimuovi_nota = GUASTO;
  await p.premi('#tabella-voci [data-chiave="n1"] [data-azione="rimuovi"]');
  return p;
}

const siLegge = (p) => {
  assert.equal(p.$("errore").textContent, DETTO);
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

test("un'attesa fallita senza motivo ferma lo stesso il comando", async () => {
  const p = await apri();
  p.finestra.avvenimenti.attese.avvia("altra", () => Promise.reject(new Error("prova")), () => {});
  await p.premi("#chiudi");
  assert.equal(p.chiamati.includes("chiudi_sessione"), false);
  assert.equal(p.$("errore").textContent, "La nota non è stata eliminata.");
});

test("rimozione fallita premendo Esporta: l'errore si vede e la finestra non si apre", async () => {
  const p = await conRimozione();
  await p.premi("#esporta-apri");
  siLegge(p);
  assert.equal(p.$("esporta").open, false);
});

for (const [id, tasto] of [["voci-errore", '#tabella-voci [data-chiave="n1"] [data-azione="rimuovi"]'], ["colonna-errore", '#colonna-righe [data-chiave="n1"] [data-azione="rimuovi"]']]) {
  test(`rimozione fallita allo scadere dei 5 secondi: ${id} dice che la nota c'è ancora`, async () => {
    const p = await apri();
    p.guasti.rimuovi_nota = GUASTO;
    await p.premi(tasto);
    await p.tempo.avanti(5000);
    assert.equal(p.$(id).textContent, DETTO);
  });
}

async function conBozza() {
  const p = await apri();
  await p.premi('#tabella-voci [data-chiave="n1"] [data-azione="modifica"]');
  const testo = p.uno("#finestrella textarea");
  testo.value = "Testo riscritto";
  testo.emetti("input");
  return { p, testo };
}

const rispondi = async (p, scarta) => {
  await p.premi(`#bozza-conferma ${scarta ? 'button[value="scarta"]' : "button[autofocus]"}`);
};

for (const [dove, tasto] of [["tabella", '#tabella-voci [data-chiave="n1"] [data-azione="rimuovi"]'], ["colonna", '#colonna-righe [data-chiave="n1"] [data-azione="rimuovi"]']]) {
  test(`X sulla nota in modifica (${dove}), Continua a scrivere: nulla si elimina`, async () => {
    const { p, testo } = await conBozza();
    await p.premi(tasto);
    assert.equal(p.$("bozza-conferma").open, true);
    await rispondi(p, false);
    await p.tempo.avanti(10_000);
    assert.equal(p.chiamati.includes("rimuovi_nota"), false);
    assert.equal(testo.visibile(), true);
    assert.equal(testo.value, "Testo riscritto");
    assert.equal(p.document.activeElement, testo);
  });

  test(`X sulla nota in modifica (${dove}), Scarta il testo: parte la rimozione`, async () => {
    const { p, testo } = await conBozza();
    await p.premi(tasto);
    await rispondi(p, true);
    assert.equal(testo.visibile(), false);
    assert.equal(fuoco(p), "ripristina n1");
    assert.equal(p.document.activeElement.closest("#colonna-righe") !== null, dove === "colonna");
    await p.tempo.avanti(5000);
    assert.deepEqual(p.dati.note.map((n) => n.id), [2]);
  });
}

test("X sulla nota in modifica senza cambiamenti: nessuna domanda", async () => {
  const p = await apri();
  await p.premi('#tabella-voci [data-chiave="n1"] [data-azione="modifica"]');
  await p.premi('#tabella-voci [data-chiave="n1"] [data-azione="rimuovi"]');
  assert.equal(p.$("bozza-conferma").open, false);
  assert.equal(p.uno("#finestrella textarea").visibile(), false);
  await p.tempo.avanti(5000);
  assert.deepEqual(p.dati.note.map((n) => n.id), [2]);
});

/* Il fuoco come "comando voce": "rimuovi n2" è la croce della seconda nota. */
const fuoco = (p) => {
  const nodo = p.document.activeElement;
  const chiave = nodo.closest("[data-chiave]")?.dataset.chiave;
  return chiave ? `${nodo.dataset.azione ?? "ora"} ${chiave}` : nodo.id;
};
const inTabella = (p, nome) => {
  const [azione, chiave] = nome.split(" ");
  return p.uno(`#tabella-voci [data-chiave="${chiave}"] [data-azione="${azione}"]`);
};

test("rimozione dalla tabella: il fuoco va allo stesso comando della riga vicina", async () => {
  const p = await apri();
  await p.premi(inTabella(p, "rimuovi n1"));
  await p.tempo.avanti(5000);
  assert.equal(fuoco(p), "rimuovi n2");
});

test("rimozione dell'ultima riga: il fuoco va alla riga sopra", async () => {
  const p = await apri();
  await p.premi(inTabella(p, "rimuovi n2"));
  await p.tempo.avanti(5000);
  assert.equal(fuoco(p), "rimuovi n1");
});

test("se la riga vicina non ha quel comando, il fuoco va alla sua ora", async () => {
  const p = await apri();
  p.dati.note.pop();
  await p.premi(inTabella(p, "rimuovi n1"));
  await p.tempo.avanti(5000);
  assert.equal(p.document.activeElement.textContent, "01:00:30");
});

test("tabella vuota dopo la rimozione: il fuoco va al titolo del box", async () => {
  const p = await apri();
  p.dati.note.pop();
  p.dati.segnaposti = [];
  await p.premi('[data-filtro="tuoi"]');
  await p.premi(inTabella(p, "rimuovi n1"));
  await p.tempo.avanti(5000);
  assert.equal(fuoco(p), "titolo-voci");
});

test("chi nel frattempo è altrove non perde il fuoco", async () => {
  const p = await apri();
  await p.premi(inTabella(p, "rimuovi n1"));
  p.$("cons-torna").focus();
  await p.tempo.avanti(5000);
  assert.equal(fuoco(p), "cons-torna");
});

test("una risposta in ritardo non rimette in tabella la nota appena rimossa", async () => {
  const p = await apri();
  p.fermi.cancella = null;
  await p.premi(inTabella(p, "rimuovi n1"));
  /* "Elimina" parte prima, ma la sua risposta arriva dopo la scadenza dei 5 secondi. */
  await p.premi(inTabella(p, "stato s30000"));
  await p.tempo.avanti(5000);
  p.fermi.cancella();
  await p.calma();
  assert.deepEqual(p.dati.note.map((n) => n.id), [2]);
  assert.equal(inTabella(p, "modifica n1"), null);
});

// Allo scadere dei 5 secondi, con la schermata cambiata.
async function scadeAltrove(cambia) {
  const p = await conRimozione();
  await cambia(p);
  await p.tempo.avanti(5000);
  return p;
}

test("rimozione fallita mentre si è nell'elenco: l'errore si vede in cima", async () => {
  siLegge(await scadeAltrove((p) => p.premi("#cons-torna")));
});

test("rimozione fallita con il box degli avvenimenti chiuso: l'errore si vede in cima", async () => {
  siLegge(await scadeAltrove((p) => { p.$("voci").open = false; }));
});

test("rimozione fallita con il box aperto: basta l'errore accanto alla tabella", async () => {
  const p = await scadeAltrove((p) => { p.$("voci").open = true; });
  assert.equal(p.$("voci-errore").visibile(), true);
  assert.equal(p.$("errore").visibile(), false);
});

for (const [nome, comando, vai] of [
  ["Chiudi sessione", "chiudi_sessione", (p) => p.premi("#chiudi")],
  ["Apri un'altra sessione", "apri", async (p) => { await p.premi("#cons-torna"); await p.premi('[data-fuoco="apri altra"]'); }],
]) {
  test(`${nome} con una bozza, Continua a scrivere: il comando non parte`, async () => {
    const { p, testo } = await conBozza();
    p.chiamati.length = 0;
    await vai(p);
    assert.equal(p.$("bozza-conferma").open, true);
    await rispondi(p, false);
    assert.equal(p.chiamati.includes(comando), false);
    assert.equal(testo.value, "Testo riscritto");
    assert.equal(p.$("finestrella").querySelector("form").hidden, false);
  });

  test(`${nome} con una bozza, Scarta il testo: il comando parte`, async () => {
    const { p } = await conBozza();
    p.chiamati.length = 0;
    await vai(p);
    await rispondi(p, true);
    assert.equal(p.chiamati.includes(comando), true);
    assert.equal(p.$("finestrella").querySelector("form").hidden, true);
  });
}

test("rimozione fallita mentre c'è la domanda: il comando non parte e l'errore resta", async () => {
  const p = await conRimozione();
  await p.premi('#tabella-voci [data-chiave="n2"] [data-azione="modifica"]');
  const testo = p.uno("#finestrella textarea");
  testo.value = "Testo riscritto";
  await p.premi("#chiudi");
  await p.tempo.avanti(5000);
  await rispondi(p, true);
  assert.equal(p.chiamati.includes("chiudi_sessione"), false);
  siLegge(p);
});

test("allo scadere dei 5 secondi il fuoco si sposta senza far scorrere la pagina", async () => {
  const p = await apri();
  await p.premi(inTabella(p, "rimuovi n1"));
  await p.tempo.avanti(5000);
  assert.equal(fuoco(p), "rimuovi n2");
  assert.equal(p.document.activeElement.senzaScorrere, true);
});

test("la risposta di una rimozione della sessione di prima si scarta", async () => {
  const p = await apri();
  p.fermi.rimuovi_nota = null;
  await p.premi(inTabella(p, "rimuovi n1"));
  await p.tempo.avanti(5000);
  /* Dai comandi a video non ci si arriva, perché aspettano la rimozione: l'evento è quello
     con cui consultazione.js dice che la sessione è cambiata. */
  p.document.dispatchEvent({ type: "sessione" });
  p.fermi.rimuovi_nota();
  await p.calma();
  assert.equal(inTabella(p, "modifica n2"), null);
});
