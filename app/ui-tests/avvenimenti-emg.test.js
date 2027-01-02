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

/* Dieci note nei primi 10 s e un segnaposto a 50 s: la colonna ha più righe di quante ne mostri. */
const affollata = (dati) => {
  dati.note = Array.from({ length: 10 }, (_, i) => ({ id: i + 1, s: i + 1, testo: `Nota ${i + 1}` }));
  dati.segnaposti = [[50_000, 51_000]];
};
const clicRiga = async (p, chiave) => {
  const riga = [...tabella(p)].find((tr) => tr.dataset.chiave === chiave);
  riga.emetti("click", { target: riga.querySelector("td") });
  await p.calma();
};
const rigaInColonna = (p, chiave) => [...colonna(p)].find((li) => li.dataset.chiave === chiave);
const aVista = (p, chiave) => {
  const { top, bottom } = rigaInColonna(p, chiave).getBoundingClientRect();
  return top >= 0 && bottom <= 100;
};
const ingrandisci = async (p, da, a) => {
  const x = (quota) => 48 + quota * 844;
  for (const [tipo, quota] of [["pointerdown", da], ["pointermove", a], ["pointerup", a]]) {
    p.$("cons-grafico").emetti(tipo, { button: 0, pointerId: 1, clientX: x(quota), clientY: 150 });
  }
  await p.calma();
};

test("il clic su una riga della tabella scorre solo l'elenco della colonna, mai la pagina", async () => {
  const p = await apri({ prepara: affollata });
  p.document.scorsi.length = 0;
  await clicRiga(p, "n8");
  assert.equal(aVista(p, "n8"), true);
  assert.deepEqual(p.document.scorsi.filter((n) => p.$("colonna-righe").contains(n)), []);
});

test("la riga scelta in tabella fuori vista si vede in colonna quando la vista arriva", async () => {
  const p = await apri({ prepara: affollata });
  await ingrandisci(p, 0.5, 1);
  assert.equal(colonna(p).length, 1);
  await clicRiga(p, "n10");
  assert.equal(aVista(p, "n10"), true);
});

test("la riga scelta in tabella entra in colonna anche se il filtro per tipo la nasconde", async () => {
  const p = await apri();
  await p.premi('[data-colonna="breve"]');
  assert.equal(rigaInColonna(p, "s30000"), undefined);
  await clicRiga(p, "s30000");
  assert.equal(rigaInColonna(p, "s30000").querySelector(".voce-riga").getAttribute("aria-current"), "true");
});

test("un tipo senza voci in elenco lo dice, e dice che cosa fare", async () => {
  const p = await apri();
  await p.premi('[data-filtro="rilevati"]');
  for (const [tipo, testo] of [["breve", "Nessuna breve"], ["punta", "Nessuna punta"]]) {
    p.$("voci-tipo").value = tipo;
    p.$("voci-tipo").emetti("change");
    await p.calma();
    assert.equal(p.$("voci-nessuna").textContent, `${testo} in elenco: scegli un altro tipo.`);
  }
});

test("il riquadro del segnale non usabile accenna ai tratti senza campioni di tutta la notte", async () => {
  const p = await apri({ prepara: (dati) => { dati.interruzioni = [[1000, 2000]]; } });
  assert.equal(p.$("notte-senza").textContent, "1 tratto senza campioni");
  await ingrandisci(p, 0.5, 1);
  assert.equal(p.$("notte-senza").textContent, "1 tratto senza campioni");
  const due = await apri({ prepara: (dati) => { dati.interruzioni = [[1000, 2000], [50_000, 51_000]]; } });
  assert.equal(due.$("notte-senza").textContent, "2 tratti senza campioni");
  assert.equal((await apri()).$("notte-senza").textContent, "");
});

test("l'ora di inizio in testata è senza secondi, come nel menu", async () => {
  assert.equal((await apri()).$("notte-inizio").textContent, "01:00");
});

test("nei 5 secondi la nota rimossa conta tra gli eliminati anche nel riassunto della tabella", async () => {
  const p = await apri();
  assert.equal(p.$("voci-riassunto").textContent, "3 in elenco");
  await p.premi('#tabella-voci [data-chiave="n1"] [data-azione="rimuovi"]');
  assert.equal(p.$("voci-riassunto").textContent, "2 in elenco, 1 eliminato");
});

test("nei 5 secondi ogni filtro ha sul pulsante il numero delle righe che mostra", async () => {
  const p = await apri();
  await p.premi('#tabella-voci [data-chiave="n1"] [data-azione="rimuovi"]');
  const visti = {};
  for (const filtro of ["tutto", "rilevati", "tuoi", "sospetto", "assente", "eliminato"]) {
    await p.premi(`[data-filtro="${filtro}"]`);
    const numero = Number(p.uno(`[data-filtro="${filtro}"]`).textContent.match(/\d+/)[0]);
    assert.equal(numero, tabella(p).length, filtro);
    visti[filtro] = numero;
  }
  /* La nota in attesa resta in "Tutto" e "Tuoi", barrata: tra gli eliminati la conta il riassunto. */
  assert.deepEqual(visti, { tutto: 3, rilevati: 1, tuoi: 2, sospetto: 0, assente: 0, eliminato: 0 });
});

test("Invio tenuto premuto su Elimina in tabella elimina una volta sola", async () => {
  const p = await apri({ prepara: (dati) => { dati.segnaposti = [[30_000, 31_000], [40_000, 41_000], [50_000, 51_000]]; } });
  p.uno('#tabella-voci [data-chiave="s30000"] [data-azione="stato"]').focus();
  /* Come nel browser: Invio, e le sue ripetizioni, premono il tasto che ha il fuoco. */
  for (let i = 0; i < 6; i++) {
    const conFuoco = p.document.activeElement;
    if (!conFuoco.emetti("keydown", { key: "Enter", repeat: i > 0 }).defaultPrevented) conFuoco.click();
    await p.calma();
  }
  assert.equal(p.chiamati.filter((c) => c === "cancella").length, 1);
});

test("la colonna non conta gli eliminati tra le voci in elenco", async () => {
  const p = await apri();
  await p.premi('#colonna-righe [data-chiave="s30000"] [data-azione="stato"]');
  assert.equal(p.$("colonna-conta").textContent, "2 in elenco, 1 eliminato");
});

test("la tabella porta la vista sulla voce che non si vede", async () => {
  const p = await apri();
  await ingrandisci(p, 0.5, 1);
  await clicRiga(p, "n1");
  assert.match(p.uno(".navigatore-finestra").getAttribute("aria-valuetext"), /00:00:00.*00:00:30/);
});

test("in tabella Su e Giù scelgono la riga e fissano lì il punto", async () => {
  const p = await apri();
  await clicRiga(p, "n1");
  const righe = [...tabella(p)];
  await freccia(p, "tabella-voci", righe.find((tr) => tr.dataset.chiave === "n1"), "ArrowDown");
  assert.equal([...tabella(p)].find((tr) => tr.dataset.chiave === "n2").querySelector(".voce-riga").getAttribute("aria-current"), "true");
  assert.match(p.$("cons-punto").textContent, /alle 00:00:20/);
});

for (const dove of ["tabella-voci", "colonna-righe"]) {
  test(`Modifica da ${dove} con una bozza aperta la lascia com'è`, async () => {
    const p = await apri();
    p.$("cons-grafico").emetti("dblclick", { clientX: 470, clientY: 150 });
    await p.calma();
    const testo = p.uno("#finestrella textarea");
    testo.value = "Bozza";
    await p.premi(`#${dove} [data-chiave="n1"] [data-azione="modifica"]`);
    assert.equal(p.uno("#finestrella textarea").value, "Bozza");
    assert.equal(p.document.querySelectorAll("#finestrella input")[0].value, "00:00:30");
  });
}

test("la risposta in ritardo di Elimina non tocca la sessione aperta dopo", async () => {
  const p = await apri();
  p.fermi.cancella = null;
  await p.premi('#tabella-voci [data-chiave="s30000"] [data-azione="stato"]');
  p.dati.segnaposti = [[30_000, 31_000]];
  p.dati.cancellati = [];
  await p.premi("#cons-torna");
  await p.premi('[data-fuoco="apri altra"]');
  p.fermi.cancella();
  await p.calma();
  assert.equal(p.$("voci-riassunto").textContent, "3 in elenco");
});

test("la soglia è una linea del colore del testo, con l'alone del colore del fondo", async () => {
  const p = await apri({ prepara: (dati) => { dati.riposo = [[[0, 10], [60_000, 10]]]; } });
  const alone = p.document.tratti.findIndex(([colore, spessore]) => colore === "--superficie" && spessore === 4);
  assert.notEqual(alone, -1);
  assert.deepEqual(p.document.tratti[alone + 1], ["--testo", 1.5]);
});

test("i dettagli della sessione sono aperti da 1000 px, chiusi sotto, anche dopo un'altra apertura", async () => {
  assert.equal((await apri()).$("dettagli").open, true);
  assert.equal((await apri({ largo: false })).$("dettagli").open, false);
});

test("eliminati tutti i rilevati, non c'è un altro tipo da scegliere", async () => {
  const p = await apri();
  await p.premi('#tabella-voci [data-chiave="s30000"] [data-azione="stato"]');
  await p.premi('[data-filtro="rilevati"]');
  assert.equal(p.$("voci-nessuna").textContent, "Non ci sono avvenimenti.");
});

test("i Dettagli seguono la larghezza quando cambia", async () => {
  const p = await apri();
  p.allarga(false);
  assert.equal(p.$("dettagli").open, false);
  p.allarga(true);
  assert.equal(p.$("dettagli").open, true);
});

test("una seconda Elimina non parte mentre la prima è in corso", async () => {
  const p = await apri({ prepara: (dati) => { dati.segnaposti = [[30_000, 31_000], [40_000, 41_000]]; } });
  p.fermi.cancella = null;
  await p.premi('#tabella-voci [data-chiave="s30000"] [data-azione="stato"]');
  await p.premi('#tabella-voci [data-chiave="s40000"] [data-azione="stato"]');
  /* Le richieste vanno in fila: la seconda, se ci fosse, partirebbe alla risposta della prima. */
  p.fermi.cancella();
  await p.calma();
  assert.equal(p.chiamati.filter((c) => c === "cancella").length, 1);
});

test("con il file degli eliminati guasto non ci sono i tasti Elimina", async () => {
  const p = await apri({ prepara: (dati) => { dati.eliminatiGuasti = true; } });
  assert.equal(rigaInColonna(p, "s30000") !== undefined, true);
  assert.equal(p.document.querySelectorAll('#tabella-voci [data-azione="stato"]').length, 0);
  assert.equal(p.document.querySelectorAll('#colonna-righe [data-azione="stato"]').length, 0);
});

test("il punto fissato dal grafico porta a vista la sua riga in colonna", async () => {
  const p = await apri({ prepara: affollata });
  assert.equal(aVista(p, "s50000"), false);
  for (const tipo of ["pointerdown", "pointerup"]) {
    p.$("cons-grafico").emetti(tipo, { button: 0, pointerId: 1, clientX: 48 + (50.5 / 60) * 844, clientY: 150 });
  }
  await p.calma();
  assert.equal(aVista(p, "s50000"), true);
});
