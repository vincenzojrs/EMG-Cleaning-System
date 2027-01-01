"use strict";
// Le parole della tabella comune (design, "Testi"): quelle vietate non tornano nei testi a
// schermo di HTML, JS e Rust. Identificatori, campi e formati non contano.
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const VIETATE = /\b(segnapost[oi]|scart[oi]|offset|annotazion[ei]|voc[ei]|rimuovi|rimoss[aoie]|cancellat[aoie]|sveglia)\b|Qualcosa non ha funzionato|SleepGuardian/i;

// Un identificatore, un campo o un percorso è una parola tutta minuscola, senza spazi.
const aSchermo = (testo) => /\s|^[A-ZÀ-Ù]/.test(testo.trim()) && testo !== "SleepGuardian";

const leggi = (...dove) => fs.readFileSync(path.join(__dirname, "..", ...dove), "utf8");
const file = (cartella, fine) => fs.readdirSync(path.join(__dirname, "..", cartella))
  .filter((n) => n.endsWith(fine)).map((n) => [cartella, n]);

// Le stringhe di un sorgente JS o Rust, senza i commenti e, in Rust, i caratteri come '"'.
function stringhe(sorgente, apici) {
  const pezzi = new RegExp(`\\/\\*[\\s\\S]*?\\*\\/|\\/\\/[^\\n]*|${apici}`, "g");
  return [...sorgente.matchAll(pezzi)].map((m) => m[0]).filter((s) => s[0] !== "/" && !s.startsWith("b'") && !(apici.startsWith("b?") && s[0] === "'"))
    .map((s) => s.slice(1, -1).replace(/\\\n\s*/g, "").replace(/\$\{[^}]*\}|\{[^}]*\}/g, ""));
}

function testi() {
  const pagina = leggi("ui", "index.html").replace(/<!--[\s\S]*?-->/g, "");
  const html = [
    ...[...pagina.matchAll(/>([^<]+)</g)].map((m) => m[1]),
    ...[...pagina.matchAll(/(?:aria-label|title|placeholder|alt)="([^"]*)"/g)].map((m) => m[1]),
  ].map((testo) => ["index.html", testo]);
  const js = file("ui", ".js").flatMap((f) => stringhe(leggi(...f), String.raw`"(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|\x60(?:[^\x60\\]|\\.)*\x60`)
    .map((testo) => [f[1], testo]));
  // In Rust l'apostrofo non apre una stringa.
  const rust = file("src-tauri/src", ".rs").flatMap((f) => stringhe(leggi(...f).split("#[cfg(test)]")[0], String.raw`b?'(?:[^'\\\n]|\\.)'|"(?:[^"\\]|\\[\s\S])*"`)
    .map((testo) => [f[1], testo]));
  return [...html, ...js, ...rust];
}

test("nessuna parola vietata nei testi a schermo", () => {
  const trovate = testi()
    .filter(([, testo]) => aSchermo(testo) && VIETATE.test(testo.replaceAll("Documenti/SleepGuardian", "")))
    .map(([dove, testo]) => `${dove}: ${testo.trim()}`);
  assert.deepEqual(trovate, []);
});

test("il controllo guarda i testi e non gli identificatori", () => {
  assert.equal(testi().some(([dove, testo]) => dove === "index.html" && testo === "Shift temporale"), true);
  assert.equal(testi().some(([dove]) => dove === "consultazione.rs"), true);
  assert.equal(aSchermo("segnaposto"), false);
  assert.equal(aSchermo("Segnaposti"), true);
  assert.equal(VIETATE.test("Scarta il testo"), false);
});
