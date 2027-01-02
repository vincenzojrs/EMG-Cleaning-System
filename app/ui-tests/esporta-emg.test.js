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

for (const dove of ["#tabella-voci", "#colonna-righe"]) {
  test(`eliminazione fallita mentre c'è la domanda di Esporta (${dove}): l'errore resta e Esporta non si apre`, async () => {
    const p = await apri();
    p.guasti.rimuovi_nota = "Il disco è pieno.";
    await p.premi(`${dove} [data-chiave="n1"] [data-azione="rimuovi"]`);
    await p.premi('#tabella-voci [data-chiave="n2"] [data-azione="modifica"]');
    p.uno("#finestrella textarea").value = "Testo riscritto";
    await p.premi("#esporta-apri");
    await p.tempo.avanti(5000);
    await scarta(p);
    assert.equal(p.$("esporta").open, false);
    assert.equal(p.$("errore").textContent, "La nota non è stata eliminata: Il disco è pieno.");
    assert.equal(p.$("errore").visibile(), true);
  });
}

test("un'eliminazione fallita già vista non ferma l'Esporta dopo", async () => {
  const p = await apri();
  p.guasti.rimuovi_nota = "Il disco è pieno.";
  await p.premi('#tabella-voci [data-chiave="n1"] [data-azione="rimuovi"]');
  await p.tempo.avanti(5000);
  await p.premi("#esporta-apri");
  assert.equal(p.$("esporta").open, true);
});

test("lettura non riuscita: Riprova torna alle scelte e non esporta", async () => {
  const p = await apri();
  p.guasti.finestra_esporta = "Non riesco a leggere.";
  await p.premi("#esporta-apri");
  delete p.guasti.finestra_esporta;
  await p.premi("#esporta-avvia");
  assert.equal(p.$("esporta-titolo").textContent, "Esporta per Sleep Guardian");
  assert.equal(p.chiamati.includes("esporta"), false);
});

test("Annulla esportazione ferma la scrittura e lascia la finestra aperta", async () => {
  const p = await apri();
  p.fermi.esporta = null;
  await p.premi("#esporta-apri");
  await p.premi("#esporta-avvia");
  await p.premi("#esporta-annulla");
  assert.equal(p.chiamati.includes("annulla_esportazione"), true);
  assert.equal(p.$("esporta").open, true);
});

const SHIFT = {
  secondi: 90, testo: "+1 min 30 s", inizio: "01:01:30", fine: "01:02:30",
  inizio_originale: "01:00:00", fine_originale: "01:01:00", guasto: null,
};
async function scrivi(p, campo, valore) {
  p.$(`shift-${campo}`).value = valore;
  p.$(`shift-${campo}`).emetti("change");
  await p.calma();
}
const conShift = () => apri({ prepara: (dati) => { dati.shift = SHIFT; } });
const FRASE = "agli orari spostati dallo Shift temporale";
const shiftScritto = (p) => ["shift-riassunto", "shift-inizio", "shift-fine"].map((id) => p.$(id).textContent);

test("Shift scritto male: riassunto Non valido, niente orari spostati; corretto, tornano", async () => {
  const p = await conShift();
  await scrivi(p, "minuti", "75");
  assert.deepEqual(shiftScritto(p), ["Non valido", "-", "-"]);
  assert.equal(p.$("shift-inizio-originale").textContent, "01:00:00");
  await p.premi("#esporta-apri");
  assert.equal(p.$("esporta-originale-testo").textContent.includes(FRASE), false);
  await p.premi("#esporta-annulla");
  await scrivi(p, "minuti", "1");
  assert.deepEqual(shiftScritto(p), ["+1 min 30 s", "01:01:30", "01:02:30"]);
  await p.premi("#esporta-apri");
  assert.equal(p.$("esporta-originale-testo").textContent.includes(FRASE), true);
});

test("lo Shift arriva a 24 ore giuste, non oltre", async () => {
  const p = await conShift();
  /* I campi si rileggono dopo ogni scrittura: si riempiono tutti prima dell'unico "change". */
  const scriviTutto = async (ore, minuti, secondi) => {
    p.$("shift-minuti").value = minuti;
    p.$("shift-secondi").value = secondi;
    await scrivi(p, "ore", ore);
  };
  await scriviTutto("24", "0", "0");
  assert.equal(p.$("shift-errore").visibile(), false);
  assert.equal(p.argomenti.salva_scarto.at(-1).secondi, 86400);
  await scriviTutto("24", "0", "1");
  assert.equal(p.$("shift-riassunto").textContent, "Non valido");
  assert.equal(p.argomenti.salva_scarto.length, 1);
});

test("un valore sbagliato dello Shift non passa alla sessione aperta dopo", async () => {
  const p = await apri();
  await scrivi(p, "minuti", "75");
  await p.premi("#cons-torna");
  await p.premi('[data-fuoco="apri altra"]');
  await p.premi("#esporta-apri");
  assert.equal(p.$("esporta-errore").visibile(), false);
  assert.equal(p.$("esporta-avvia").disabled, false);
});

test("esportazione annullata: si torna alle scelte, non è riuscita", async () => {
  const p = await apri({ prepara: (dati) => { dati.annullata = true; } });
  await p.premi("#esporta-apri");
  await p.premi("#esporta-avvia");
  assert.equal(p.$("esporta-titolo").textContent, "Esporta per Sleep Guardian");
  assert.equal(p.$("esporta-scelte").visibile(), true);
});

test("Riprova tiene la media mobile", async () => {
  const p = await apri();
  p.$("media-attiva").checked = true;
  p.guasti.esporta = "Disco pieno.";
  await p.premi("#esporta-apri");
  await p.premi("#esporta-avvia");
  delete p.guasti.esporta;
  await p.premi("#esporta-avvia");
  assert.deepEqual(p.argomenti.esporta.map((a) => a.media), [10, 10]);
});

test("con le note illeggibili non si esporta finché la loro scelta è spuntata", async () => {
  const p = await apri({ prepara: (dati) => { dati.senzaEventi = "Le note non si leggono."; } });
  await p.premi("#esporta-apri");
  assert.equal(p.$("esporta-errore").textContent, "Le note non si leggono.");
  assert.equal(p.$("esporta-avvia").disabled, true);
  p.$("esporta-eventi").checked = false;
  p.$("esporta-eventi").emetti("change");
  assert.equal(p.$("esporta-errore").visibile(), false);
  assert.equal(p.$("esporta-avvia").disabled, false);
});

test("dall'importazione, Continua a scrivere torna alla nota", async () => {
  const { p, testo } = await conBozza();
  await p.premi("#cons-torna");
  await p.premi('[data-fuoco="importa elenco"]');
  assert.equal(p.$("proposta").visibile(), true);
  await p.premi("#crea");
  await continua(p);
  assert.equal(p.$("area-importazione").visibile(), false);
  assert.equal(testo.visibile(), true);
  assert.equal(p.document.activeElement, testo);
});

const riquadro = (p) => [p.$("notte-avvenimenti").textContent, p.$("notte-rilevati").textContent];

test("il riquadro Avvenimenti conta quelli in elenco e, a parte, i rilevati", async () => {
  const p = await apri();
  assert.deepEqual(riquadro(p), ["3", "1 rilevato"]);
  await p.premi('#tabella-voci [data-chiave="n1"] [data-azione="rimuovi"]');
  assert.deepEqual(riquadro(p), ["2", "1 rilevato"]);
});

test("con le note illeggibili il totale degli avvenimenti non si sa", async () => {
  const p = await apri({ prepara: (dati) => { dati.guasto = "Le note non si leggono."; } });
  assert.deepEqual(riquadro(p), ["-", "1 rilevato"]);
});

test("un rilevato eliminato si vede barrato nel filtro Eliminati", async () => {
  const p = await apri();
  await p.premi('#tabella-voci [data-chiave="s30000"] [data-azione="stato"]');
  await p.premi('[data-filtro="eliminato"]');
  const righe = p.document.querySelectorAll("#tabella-voci tr");
  assert.equal(righe.length, 1);
  assert.equal(righe[0].classi().includes("avv-tr--eliminata"), true);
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

test("l'avviso di Windows ha le parole del design", async () => {
  const p = await apri();
  assert.equal(p.$("windows").textContent, "Su Windows non ancora provata");
});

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
