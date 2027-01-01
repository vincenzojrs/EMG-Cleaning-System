"use strict";
// Le parole della tabella comune (design, "Testi"): quelle vietate non tornano nei testi a
// schermo di HTML, JS e Rust. Identificatori, campi e formati non contano.
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const VIETATE = /\b(segnapost[oi]|scart[oi]|offset|annotazion[ei]|voc[ei]|rimuovi|rimoss[aoie]|cancellat[aoie]|cancella|cancellare|sveglia)\b|Qualcosa non ha funzionato|SleepGuardian/i;

// Le parole sole che sono identificatori, una per ogni uso: comandi e risposte tra pagina e Rust,
// nomi di campo, la cartella dei pacchetti. Un uso in più, o altrove, può arrivare a schermo.
const IDENTIFICATORI = {
  "revisione.js": ["cancella", "segnaposto", "rimuovi", "rimuovi", "rimuovi", "rimuovi", "voci"],
  "sessione.rs": ["cancellati", "cancellati"],
  "main.rs": ["SleepGuardian"],
};
// Id, classi e selettori hanno un trattino o cominciano con un punto, senza spazi.
const selettore = (testo) => /^[.#]?[\w-]*$/.test(testo) && /^[.#]|-/.test(testo);

const leggi = (...dove) => fs.readFileSync(path.join(__dirname, "..", ...dove), "utf8");
const file = (cartella, fine) => fs.readdirSync(path.join(__dirname, "..", cartella))
  .filter((n) => n.endsWith(fine)).map((n) => [cartella, n]);

// Le stringhe di un sorgente JS, anche quelle dentro `${}`, senza commenti ed espressioni regolari.
function stringheJs(sorgente) {
  const trovate = [];
  let i = 0;
  // Fino alla fine, o alla graffa che chiude un `${`.
  function codice(inTemplate) {
    let graffe = 0;
    let prima = ""; // gli ultimi caratteri di codice: dopo un operatore `/` apre un'espressione
    while (i < sorgente.length) {
      const c = sorgente[i];
      if (c === "/" && sorgente[i + 1] === "/") { i = (sorgente.indexOf("\n", i) + 1) || sorgente.length; continue; }
      if (c === "/" && sorgente[i + 1] === "*") { i = sorgente.indexOf("*/", i) + 2; continue; }
      if (c === "/" && /(^|[(,=:[!&|?{};+*<>-]|return)$/.test(prima)) {
        for (let classe = false, j = ++i; ; j = ++i) {
          if (sorgente[j] === "\\") i++;
          else if (sorgente[j] === "[") classe = true;
          else if (sorgente[j] === "]") classe = false;
          else if (sorgente[j] === "/" && !classe) break;
        }
        i++;
        prima = "x";
        continue;
      }
      if (c === '"' || c === "'" || c === "`") {
        let testo = "";
        for (i++; sorgente[i] !== c; i++) {
          if (sorgente[i] === "\\") testo += sorgente[i] + sorgente[++i];
          else if (c === "`" && sorgente.startsWith("${", i)) { i += 2; codice(true); i--; }
          else testo += sorgente[i];
        }
        trovate.push(testo);
        prima = "x";
      } else if (c === "}" && inTemplate && !graffe) {
        i++;
        return;
      } else if (c === "{") graffe++;
      else if (c === "}") graffe--;
      if (!/\s/.test(c) && c !== '"' && c !== "'" && c !== "`") prima = (prima + c).slice(-6);
      i++;
    }
  }
  codice(false);
  return trovate;
}

// Le stringhe di un sorgente Rust, senza commenti e caratteri come '"'.
const stringheRust = (sorgente) => [...sorgente.matchAll(/\/\/[^\n]*|b?'(?:[^'\\\n]|\\.)'|"(?:[^"\\]|\\[\s\S])*"/g)]
  .map((m) => m[0]).filter((s) => s[0] === '"')
  .map((s) => s.slice(1, -1).replace(/\\\n\s*/g, "").replace(/\{[^}]*\}/g, ""));

function testi() {
  const pagina = leggi("ui", "index.html").replace(/<!--[\s\S]*?-->/g, "");
  const html = [
    ...[...pagina.matchAll(/>([^<]+)</g)].map((m) => m[1]),
    ...[...pagina.matchAll(/(?:aria-label|title|placeholder|alt)="([^"]*)"/g)].map((m) => m[1]),
  ].map((testo) => ["index.html", testo]);
  const js = file("ui", ".js").flatMap((f) => stringheJs(leggi(...f)).map((testo) => [f[1], testo]));
  const rust = file("src-tauri/src", ".rs")
    .flatMap((f) => stringheRust(leggi(...f).split("#[cfg(test)]")[0]).map((testo) => [f[1], testo]));
  return [...html, ...js, ...rust];
}

test("nessuna parola vietata nei testi a schermo", () => {
  const ammessi = structuredClone(IDENTIFICATORI);
  const identificatore = (dove, testo) => {
    const i = ammessi[dove]?.indexOf(testo) ?? -1;
    if (i >= 0) ammessi[dove].splice(i, 1);
    return i >= 0;
  };
  const trovate = testi()
    .filter(([dove, testo]) => VIETATE.test(testo.replaceAll("Documenti/SleepGuardian", ""))
      && !selettore(testo) && !identificatore(dove, testo))
    .map(([dove, testo]) => `${dove}: ${testo.trim()}`);
  assert.deepEqual(trovate, []);
  /* Un identificatore tolto dal sorgente esce anche da qui. */
  assert.deepEqual(Object.values(ammessi).flat(), []);
});

test("il controllo legge anche dentro i template e salta commenti ed espressioni", () => {
  const sorgente = 'const a = `x ${b ? "dentro" : `${c} annidata`} y`; // "commento"\n/* "altro" */ d.replace(/"/g, \'dopo\');';
  assert.deepEqual(stringheJs(sorgente).sort(), [" annidata", "dentro", "dopo", "x  y"]);
  assert.equal(testi().some(([dove, testo]) => dove === "index.html" && testo === "Shift temporale"), true);
  assert.equal(testi().some(([dove]) => dove === "consultazione.rs"), true);
  assert.equal(VIETATE.test("Scarta il testo"), false);
});
