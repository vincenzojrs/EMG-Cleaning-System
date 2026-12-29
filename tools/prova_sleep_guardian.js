// Prova in Sleep Guardian dei pacchetti scritti da `cargo run --example prova_completa`.
// Solo in locale, con Playwright e Chromium già installati in Sleep Guardian, che si legge soltanto.
// Uso: node tools/prova_sleep_guardian.js <cartella SleepGuardian> <cartella dei pacchetti>
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const [sg, dir] = process.argv.slice(2).map(p => path.resolve(p));
if (!dir) {
  console.error('Uso: node tools/prova_sleep_guardian.js <cartella SleepGuardian> <cartella dei pacchetti>');
  process.exit(1);
}
const {chromium} = require(require.resolve('playwright', {paths: [sg]}));
const {encode, settle, BACKENDS} = require(path.join(sg, 'tests/browser/helpers.js'));
const {therapyFile, stamp} = require(path.join(sg, 'tests/synthetic/sample-night.js'));

const attesi = JSON.parse(fs.readFileSync(path.join(dir, 'attesi.json'), 'utf8'));
const shots = path.join(dir, 'schermate');
const ORIGINALE = 'sensor:mV:EMG massetere', NORMALIZZATO = 'sensor:x:EMG massetere normalizzato (volte il riposo)';
const key = attesi.notte, scarto = attesi.scarto_s * 1000;
const clock = ms => new Date(ms).toISOString().slice(11, 19);
const secondi = ms => (ms / 1000).toLocaleString('it-IT', {useGrouping: 'always', maximumFractionDigits: 2});
const [[inizio, pausaDa], [pausaA, fine]] = attesi.tratti;
// Il nome con cui Sleep Guardian mostra ogni tipo: solo il marcatore ne ha uno suo.
const nome = tipo => tipo === 'marcatore' ? 'Marcatore' : tipo;
// Le righe dell'elenco sotto la registrazione: eventi e pause, in ordine di tempo.
const righe = (spostamento, eventi) => [
  ...eventi.map(e => [e.inizio, [clock(e.inizio + spostamento), nome(e.tipo), e.fine && `${secondi(e.fine - e.inizio)} s`].filter(Boolean).join(' · ')]),
  [pausaDa, `${clock(pausaDa + spostamento)} · pausa di ${secondi(pausaA - pausaDa)} s`],
].sort(([a], [b]) => a - b).map(([, testo]) => testo);

// Una notte PAP sintetica, dalle 21:55 alle 22:25 dell'orologio del PAP.
const pap = Date.parse(key + 'T21:55:00Z');
const notte = [{path: `DATALOG/${key.replaceAll('-', '')}/${stamp(pap)}_PLD.edf`, data: therapyFile('PLD', 0, pap, 1800, {'Press.2s': 9})}];

async function prova(browser, archivio) {
  const env = await BACKENDS[archivio](browser);
  try {
    const page = await env.context.newPage(), errori = [];
    await page.setViewportSize({width: 1200, height: 900});
    page.on('pageerror', e => errori.push(e.message));
    await page.goto(env.origin + env.blank);
    await page.evaluate(async ([module, files]) => {
      const archive = await (await import(module)).openArchive();
      await archive.importSources(files.map(({path, data}) => ({path, file: new File([Uint8Array.from(atob(data), c => c.charCodeAt(0))], path.split('/').at(-1))})));
      archive.close();
    }, [env.module, encode(notte)]);
    await page.goto(env.origin + '/app/');
    await page.locator('#folder:enabled').waitFor({state: 'attached'});

    const visto = (cosa, testo) => console.log(`  [${archivio}] ${cosa}: ${testo}`);
    const foto = nomeFile => page.screenshot({path: path.join(shots, `${archivio}-${nomeFile}.png`), fullPage: true});

    async function collega(zip) {
      await page.locator('#sensor-files').setInputFiles(path.join(dir, zip));
      await page.locator('#sensor-confirm:enabled').waitFor();
      const anteprima = await page.locator('#sensor-times').textContent();
      assert.equal(await page.locator('#sensor-offset').inputValue(), '0');
      assert.deepEqual(await page.locator('#sensor-warnings li').allTextContents(), []);
      visto(`anteprima di ${zip}`, anteprima);
      await foto(`anteprima-${zip.replace('.zip', '')}`);
      await page.locator('#sensor-confirm').click();
      await page.waitForFunction(() => /collegati/.test(document.getElementById('status').textContent));
      return anteprima;
    }
    async function apri() {
      if (await page.locator('#night').isVisible()) await page.locator('#night-close').click();
      await page.locator('#chart').press('End');
      await page.locator('#open-night').click();
      await page.waitForFunction(() => document.getElementById('night-summary').textContent);
      await page.locator('#night-tabs button[value="regolazioni"]').click();
      await settle(page);
    }
    // Ciò che è salvato (al millisecondo) e ciò che si vede.
    async function controlla(spostamento, completo) {
      await apri();
      const salvati = await page.evaluate(async ([module, key]) => {
        const archive = await (await import(module)).openArchive();
        const {sensors} = await archive.getNight(key);
        archive.close();
        return sensors.map(s => ({start: s.start, end: s.end, pause: s.pauses.list.map(p => [p.start, p.end]),
          canali: s.channels.map(c => `sensor:${c.unit}:${c.name}`),
          eventi: s.events.map(e => [e.type, e.time, e.end ?? null, e.value])}));
      }, [env.module, key]);
      const eventi = completo ? attesi.eventi : [];
      const canali = completo ? [ORIGINALE, NORMALIZZATO] : [ORIGINALE];
      const piu = ms => ms === null ? null : ms + spostamento;
      assert.deepEqual(salvati, [{start: piu(inizio), end: piu(fine), pause: [[piu(pausaDa), piu(pausaA)]], canali,
        eventi: eventi.map(e => [e.tipo, piu(e.inizio), piu(e.fine), e.testo])}]);
      assert.equal(await page.locator('#sensor-list > li').count(), 1);
      assert.deepEqual(await page.locator('.sensor-events button').allTextContents(), righe(spostamento, eventi));
      const testo = await page.locator('#sensor-list > li').evaluate(li => li.firstChild.textContent);
      assert.match(testo, new RegExp(`${clock(inizio + spostamento)} - ${clock(fine + spostamento)}`));
      assert.deepEqual((await page.locator('.signal').evaluateAll(l => l.map(e => e.dataset.signal))).filter(s => s.startsWith('sensor:')), canali);
      return testo;
    }

    await collega('senza_scarto.zip');
    visto('registrazione', await controlla(0, true));
    visto('eventi e pause in elenco', (await page.locator('.sensor-events button').allTextContents()).join(' | '));
    await page.locator('#span button[value="all"]').click();
    await settle(page);
    await foto('notte');

    // Nomi, testo e durata: si annota cosa si vede.
    for (const tipo of ['contrazione', 'nota']) {
      await page.locator('.sensor-events button', {hasText: tipo}).first().click();
      await settle(page);
      const plot = page.locator(`.signal[data-signal="${ORIGINALE}"] .plot`);
      await plot.scrollIntoViewIfNeeded();
      const box = await plot.boundingBox();
      // Il salto mette l'inizio dell'evento a metà dei due minuti.
      await page.mouse.move(box.x + 60 + .5 * (box.width - 72), box.y + 80);
      await settle(page);
      visto(`passando sul grafico (${tipo})`, (await page.locator(`.signal[data-signal="${ORIGINALE}"] .tip:not([hidden])`).allTextContents()).join(' | '));
      await foto(`evento-${tipo}`);
    }
    const pagina = await page.evaluate(() => document.documentElement.textContent);
    for (const testo of new Set(attesi.eventi.map(e => e.testo))) visto(`testo "${testo}" nella pagina`, pagina.includes(testo) ? 'presente' : 'assente');

    const ripetuta = await collega('senza_scarto.zip');
    assert.match(ripetuta, /già collegata alla notte .*: si aggiorna/);
    await controlla(0, true);
    visto('reimporto dello stesso pacchetto', 'una registrazione, stessi eventi');

    assert.match(await collega('scarto.zip'), /scarto di 120 s già applicato/);
    const spostata = await controlla(scarto, true);
    assert.match(spostata, /scarto di 120 s già applicato/);
    assert.doesNotMatch(spostata, /scarto a mano/);
    visto('con lo scarto', spostata);
    await foto('scarto');

    await collega('solo_originale.zip');
    visto('senza eventi né normalizzato', await controlla(0, false));
    await foto('solo-originale');

    assert.deepEqual(errori, []);
  } finally { await env.close(); }
}

(async () => {
  fs.mkdirSync(shots, {recursive: true});
  const browser = await chromium.launch();
  try {
    for (const archivio of Object.keys(BACKENDS)) await prova(browser, archivio);
    console.log(`Tutti i controlli superati. Schermate: ${shots}`);
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
