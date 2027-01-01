"use strict";
// La finestra "Esporta", la nota non salvata, le scelte rapide e l'avviso di Windows, con gli
// script veri: node --test app/ui-tests/*.test.js
const test = require("node:test");
const assert = require("node:assert/strict");
const { apri } = require("./schermate.js");

async function conBozza() {
  const p = await apri();
  await p.premi('#tabella-voci [data-chiave="n1"] [data-azione="modifica"]');
  const testo = p.uno("#finestrella textarea");
  testo.value = "Testo riscritto";
  testo.emetti("input");
  return { p, testo };
}
const continua = (p) => p.premi("#bozza-conferma button[autofocus]");
const scarta = (p) => p.premi('#bozza-conferma button[value="scarta"]');

test("Esporta con una nota non salvata chiede prima; Continua a scrivere torna alla nota", async () => {
  const { p, testo } = await conBozza();
  await p.premi("#esporta-apri");
  assert.equal(p.$("bozza-conferma").open, true);
  assert.equal(p.$("esporta").open, false);
  await continua(p);
  assert.equal(p.$("esporta").open, false);
  assert.equal(testo.value, "Testo riscritto");
  assert.equal(p.document.activeElement, testo);
});

test("Esporta con una nota non salvata, Scarta il testo: si apre la finestra", async () => {
  const { p, testo } = await conBozza();
  await p.premi("#esporta-apri");
  await scarta(p);
  assert.equal(p.$("esporta").open, true);
  assert.equal(testo.visibile(), false);
});

for (const [nome, vai] of [
  ["Apri un'altra sessione", (p) => p.premi('[data-fuoco="apri altra"]')],
  ["Chiudi sessione", (p) => p.premi("#chiudi")],
]) {
  test(`dall'elenco, ${nome} e poi Continua a scrivere: si torna alla nota`, async () => {
    const { p, testo } = await conBozza();
    await p.premi("#cons-torna");
    assert.equal(testo.visibile(), false);
    await vai(p);
    await continua(p);
    assert.equal(testo.visibile(), true);
    assert.equal(p.$("cons-elenco").visibile(), false);
    assert.equal(testo.value, "Testo riscritto");
    assert.equal(p.document.activeElement, testo);
  });
}

async function fallita() {
  const p = await apri();
  p.guasti.esporta = "Lo spazio sul disco non basta.";
  await p.premi("#esporta-apri");
  p.$("esporta-eventi").checked = false;
  p.$("esporta-eventi").emetti("change");
  await p.premi("#esporta-avvia");
  return p;
}

test("esportazione fallita: motivo, che cosa è salvo e dove si stava salvando", async () => {
  const p = await fallita();
  assert.equal(p.$("esporta-titolo").textContent, "Esportazione non riuscita");
  assert.equal(
    p.$("esporta-errore").textContent,
    "Lo spazio sul disco non basta. La sessione è invariata e non è rimasto nessun file incompleto. Riprova usa le stesse scelte.",
  );
  assert.equal(p.$("esporta-cartella").textContent, "Documenti/SleepGuardian");
  assert.equal(p.$("esporta-cambia").visibile(), true);
  assert.equal(p.$("esporta-scelte").visibile(), false);
  assert.equal(p.$("esporta-avvia").textContent, "Riprova");
});

test("esportazione fallita: si cambia cartella e si riprova con le stesse scelte", async () => {
  const p = await fallita();
  await p.premi("#esporta-cambia");
  assert.equal(p.$("esporta-titolo").textContent, "Esportazione non riuscita");
  assert.equal(p.$("esporta-cartella").textContent, "/esempio/altra");
  delete p.guasti.esporta;
  await p.premi("#esporta-avvia");
  assert.equal(p.$("esporta-titolo").textContent, "Esportazione riuscita");
  const [prima, dopo] = p.argomenti.esporta.map(({ eventi, media }) => ({ eventi, media }));
  assert.deepEqual(dopo, prima);
  assert.deepEqual(dopo, { eventi: false, media: null });
  assert.deepEqual(p.document.querySelectorAll("#esporta-contenuto li").map((li) => li.textContent), [
    "Segnale originale: EMG in mV",
    "Shift temporale: Nessuno",
  ]);
  assert.equal(p.$("esporta-avvia").textContent, "Mostra nella cartella");
});

test("con lo Shift scritto male non si esporta e gli Orari spariscono", async () => {
  const p = await apri();
  p.$("shift-minuti").value = "75";
  p.$("shift-minuti").emetti("change");
  await p.premi("#esporta-apri");
  assert.equal(p.$("esporta-errore").textContent, "Shift temporale non valido: correggilo prima di esportare.");
  assert.equal(p.$("esporta-avvia").disabled, true);
  assert.equal(p.$("esporta-orari").visibile(), false);
});

test("le scelte rapide della nota: Testo rapido, con Risveglio", async () => {
  const p = await apri();
  assert.equal(p.uno("#finestrella .annota-etichetta")?.textContent, "Testo rapido");
  assert.deepEqual(
    p.uno("#finestrella .annota-scelte").children.map((b) => b.textContent),
    ["Artefatto", "Picco", "Nota", "Risveglio"],
  );
});

for (const [sistema, si] of [["Mozilla/5.0 (Windows NT 10.0; Win64; x64)", true], ["Mozilla/5.0 (Macintosh)", false]]) {
  test(`l'avviso su Windows ${si ? "si vede su Windows" : "non si vede sugli altri sistemi"}`, async () => {
    const p = await apri({ sistema });
    assert.equal(p.$("windows").visibile(), si);
    assert.equal(p.uno(".ap-piede").children.at(-1).textContent, "Non è per diagnosi.");
  });
}

test("un comando fallito mostra il motivo, senza prefissi", async () => {
  const p = await apri();
  p.guasti.chiudi_sessione = "Il file non si legge.";
  await p.premi("#chiudi");
  assert.equal(p.$("errore").textContent, "Il file non si legge.");
});

test("un elenco che non si legge mostra il motivo, senza prefissi", async () => {
  const p = await apri();
  p.guasti.elenco = "La cartella non si legge.";
  await p.premi("#cons-torna");
  assert.equal(p.$("errore").textContent, "La cartella non si legge.");
});
