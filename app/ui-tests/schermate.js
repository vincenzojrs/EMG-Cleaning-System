"use strict";
// La pagina vera di EMGPAP in un DOM finto, per schermate.test.js: index.html e tutti i
// suoi script, con un orologio a mano e un Rust finto. Solo dati inventati.
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const UI = path.join(__dirname, "../ui");
const VUOTI = new Set(["meta", "link", "input", "br", "path"]);
const camel = (nome) => nome.replace(/-(\w)/g, (_, c) => c.toUpperCase());

// Selettori: solo ciò che la pagina usa (tag, #id, .classe, [attr], [attr="v"], [attr^="v"],
// discendenti e virgole).
function passi(selettore) {
  return selettore.match(/(?:[^\s"[\]]|\[[^\]]*\])+/g).map((passo) => ({
    tag: /^[a-z][\w-]*/i.exec(passo)?.[0],
    id: /#([\w-]+)/.exec(passo.replace(/\[[^\]]*\]/g, ""))?.[1],
    classi: [...passo.replace(/\[[^\]]*\]/g, "").matchAll(/\.([\w-]+)/g)].map((m) => m[1]),
    attr: [...passo.matchAll(/\[([\w-]+)(?:(\^?=)"([^"]*)")?\]/g)].map((m) => m.slice(1)),
  }));
}

function prova(nodo, p) {
  return (!p.tag || nodo.tag === p.tag) && (!p.id || nodo.id === p.id)
    && p.classi.every((c) => nodo.classi().includes(c))
    && p.attr.every(([nome, segno, valore]) => {
      const v = nodo.getAttribute(nome);
      return v !== null && (!segno || (segno === "=" ? v === valore : v.startsWith(valore)));
    });
}

function corrisponde(nodo, selettore) {
  return selettore.split(",").some((uno) => {
    const catena = passi(uno.trim());
    if (!prova(nodo, catena.pop())) return false;
    for (let su = nodo.parentElement; su && catena.length; su = su.parentElement) {
      if (prova(su, catena.at(-1))) catena.pop();
    }
    return catena.length === 0;
  });
}

function pagina() {
  let attivo = null;
  const ascolti = (nodo) => {
    const mappa = new Map();
    nodo.addEventListener = (tipo, fai) => mappa.set(tipo, [...(mappa.get(tipo) ?? []), fai]);
    nodo.emetti = (tipo, dati = {}) => {
      const evento = { target: nodo, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; }, stopPropagation() {}, ...dati };
      for (const fai of mappa.get(tipo) ?? []) fai(evento);
      return evento;
    };
  };
  /* I tratti disegnati sul grafico: con che colore e quanto spessi. */
  const tratti = [];
  /* Chi ha chiesto di farsi scorrere a video: nel browser scorre anche la pagina. */
  const scorsi = [];
  const tela = new Proxy({ stroke() { tratti.push([this.strokeStyle, this.lineWidth]); } }, {
    get: (fatti, nome) => fatti[nome] ?? (nome === "measureText" ? () => ({ width: 10 }) : () => {}),
    set: (fatti, nome, valore) => ((fatti[nome] = valore), true),
  });

  class Testo {
    constructor(testo) { this.textContent = testo; }
  }

  class Nodo {
    constructor(tag) {
      this.tag = tag;
      this.nodi = [];
      this.attr = new Map();
      this.parentElement = null;
      this.value = "";
      this.returnValue = "";
      this.scrollTop = 0;
      this.style = { setProperty() {} };
      this.validity = {};
      const nodo = this;
      this.dataset = new Proxy({}, {
        get: (_, nome) => nodo.attr.get(`data-${nome.replace(/[A-Z]/g, "-$&").toLowerCase()}`),
        set: (_, nome, v) => (nodo.setAttribute(`data-${nome.replace(/[A-Z]/g, "-$&").toLowerCase()}`, v), true),
      });
      this.classList = {
        add: (...c) => { nodo.className = [...nodo.classi(), ...c].join(" "); },
        toggle: (c, si) => { nodo.className = [...nodo.classi().filter((x) => x !== c), ...(si ? [c] : [])].join(" "); },
      };
      ascolti(this);
    }
    setAttribute(nome, v) { this.attr.set(nome, String(v)); }
    getAttribute(nome) { return this.attr.get(nome) ?? null; }
    removeAttribute(nome) { this.attr.delete(nome); }
    classi() { return this.className.split(/\s+/).filter(Boolean); }
    get className() { return this.getAttribute("class") ?? ""; }
    set className(v) { this.setAttribute("class", v); }
    get id() { return this.getAttribute("id") ?? ""; }
    set id(v) { this.setAttribute("id", v); }
    get type() { return this.getAttribute("type") ?? ""; }
    set type(v) { this.setAttribute("type", v); }
    get hidden() { return this.attr.has("hidden"); }
    set hidden(v) { if (v) this.setAttribute("hidden", ""); else this.attr.delete("hidden"); }
    get open() { return this.attr.has("open"); }
    set open(v) { if (v) this.setAttribute("open", ""); else this.attr.delete("open"); }
    get children() { return this.nodi.filter((n) => n instanceof Nodo); }
    get rows() { return this.children.filter((n) => n.tag === "tr"); }
    set rows(v) {} // le righe di una textarea
    get childElementCount() { return this.children.length; }
    get firstElementChild() { return this.children[0] ?? null; }
    get firstChild() { return this.nodi[0] ?? null; }
    get textContent() { return this.nodi.map((n) => n.textContent).join(""); }
    set textContent(v) { this.replaceChildren(...(v === "" || v === null ? [] : [String(v)])); }
    append(...nuovi) {
      for (let n of nuovi) {
        if (typeof n !== "object") n = new Testo(String(n));
        n.parentElement = this;
        this.nodi.push(n);
      }
    }
    replaceChildren(...nuovi) {
      // Come nel browser: togliendo l'elemento col fuoco, il fuoco va al corpo.
      if (attivo && attivo !== this && this.contains(attivo)) attivo = null;
      for (const n of this.nodi) n.parentElement = null;
      this.nodi = [];
      this.append(...nuovi);
    }
    contains(altro) {
      for (let n = altro; n; n = n.parentElement) if (n === this) return true;
      return false;
    }
    closest(selettore) {
      for (let n = this; n; n = n.parentElement) if (corrisponde(n, selettore)) return n;
      return null;
    }
    *tutti() {
      for (const figlio of this.children) {
        yield figlio;
        yield* figlio.tutti();
      }
    }
    querySelectorAll(selettore) { return [...this.tutti()].filter((n) => corrisponde(n, selettore)); }
    querySelector(selettore) { return this.querySelectorAll(selettore)[0] ?? null; }
    createTHead() { const n = new Nodo("thead"); this.append(n); return n; }
    createTBody() { const n = new Nodo("tbody"); this.append(n); return n; }
    insertRow() { const n = new Nodo("tr"); this.append(n); return n; }
    insertCell() { const n = new Nodo("td"); this.append(n); return n; }
    // Si vede: attaccato alla pagina e senza un antenato nascosto o un dialogo chiuso.
    visibile() {
      for (let n = this; n; n = n.parentElement) {
        if (n.hidden || (n.tag === "dialog" && !n.open)) return false;
        if (n === radice) return true;
      }
      return false;
    }
    focus(opzioni) {
      if (!this.visibile() || this.disabled) return;
      attivo = this;
      this.senzaScorrere = opzioni?.preventScroll === true;
    }
    click() {
      if (this.disabled) return;
      this.emetti("click", { detail: 1 });
      const dialogo = this.closest("dialog");
      if (dialogo && this.closest("form")?.getAttribute("method") === "dialog") dialogo.close(this.getAttribute("value") ?? undefined);
    }
    showModal() { this.open = true; }
    close(valore) {
      if (!this.open) return;
      if (valore !== undefined) this.returnValue = valore;
      this.open = false;
      queueMicrotask(() => this.emetti("close"));
    }
    select() {}
    setPointerCapture() {}
    requestSubmit() { this.emetti("submit"); }
    setSelectionRange() {}
    scrollIntoView() { scorsi.push(this); }
    /* Solo la colonna ha una geometria: alta 100, con righe di 40. */
    getBoundingClientRect() {
      if (this.id === "colonna-righe") return { left: 0, top: 0, bottom: 100 };
      const elenco = this.parentElement;
      if (elenco?.id !== "colonna-righe") return { left: 0, top: 0, bottom: 0 };
      const top = elenco.children.indexOf(this) * 40 - elenco.scrollTop;
      return { left: 0, top, bottom: top + 40 };
    }
    getClientRects() { return this.visibile() ? [{}] : []; }
    getContext() { return tela; }
    get clientWidth() { return 900; }
    get offsetWidth() { return 300; }
    get offsetHeight() { return 300; }
  }

  const radice = new Nodo("html");
  const pila = [radice];
  const html = fs.readFileSync(path.join(UI, "index.html"), "utf8").replace(/<!--[\s\S]*?-->|<!doctype[^>]*>/gi, "");
  for (const [, chiude, tag, resto, testo] of html.matchAll(/<(\/?)([a-zA-Z][\w-]*)((?:"[^"]*"|[^>"])*)>([^<]*)/g)) {
    if (!chiude) {
      const nodo = new Nodo(tag);
      for (const [, nome, v] of resto.matchAll(/([\w-]+)(?:="([^"]*)")?/g)) nodo.setAttribute(nome, v ?? "");
      if (nodo.attr.has("disabled")) nodo.disabled = true;
      if (nodo.attr.has("checked")) nodo.checked = true;
      nodo.value = nodo.getAttribute("value") ?? "";
      pila.at(-1).append(nodo);
      if (!VUOTI.has(tag) && !resto.endsWith("/")) pila.push(nodo);
    } else if (!VUOTI.has(tag)) pila.pop();
    if (testo) pila.at(-1).append(testo);
  }

  const document = {
    createElement: (tag) => new Nodo(tag),
    documentElement: radice,
    body: radice.querySelector("body"),
    get activeElement() { return attivo && radice.contains(attivo) ? attivo : this.body; },
    getElementById: (id) => radice.querySelector(`#${id}`),
    querySelector: (s) => radice.querySelector(s),
    querySelectorAll: (s) => radice.querySelectorAll(s),
  };
  ascolti(document);
  document.dispatchEvent = (evento) => document.emetti(evento.type, { detail: evento.detail });
  Object.assign(document, { tratti, scorsi });
  return document;
}

function orologio() {
  let ora = 0;
  let prossimo = 0;
  const timer = new Map();
  return {
    setTimeout: (fai, dopo) => { timer.set(++prossimo, { fai, quando: ora + dopo }); return prossimo; },
    clearTimeout: (id) => timer.delete(id),
    now: () => ora,
    async avanti(ms) {
      ora += ms;
      for (const [id, t] of timer) if (t.quando <= ora) { timer.delete(id); t.fai(); }
      await calma();
    },
  };
}

const calma = async () => { for (let i = 0; i < 3; i++) await new Promise(setImmediate); };

// Il Rust finto: una sessione aperta con due note e un segnaposto.
function rust() {
  const ore = (s) => `01:00:${String(s).padStart(2, "0")}`;
  const dati = {
    note: [{ id: 1, s: 10, testo: "Prima prova" }, { id: 2, s: 20, testo: "Seconda prova" }],
    segnaposti: [[30_000, 31_000]],
    cancellati: [],
  };
  const voci = () => {
    const note = dati.note.map((n, i) => ({
      genere: "nota", famiglia: "tuoi", voce: "Nota", n: `N${i + 1}`, id: n.id, dettaglio: n.testo,
      inizio: ore(n.s), inizio_ms: n.s * 1000, fine: "", stato: "A mano", tratto: null,
    }));
    const segnaposto = (stato) => (t) => ({
      genere: "segnaposto", famiglia: "rilevati", voce: "Lunga", n: "S1", id: null, dettaglio: "lunga",
      inizio: ore(t[0] / 1000), inizio_ms: t[0], fine: ore(t[1] / 1000), stato, tratto: t, tipo: "lunga",
    });
    return {
      voci: [...dati.segnaposti.map(segnaposto("Automatico")), ...dati.cancellati.map(segnaposto("Eliminato")), ...note, ...(dati.difetti ?? [])],
      istanti: dati.segnaposti.map(([ms]) => [ms, "lunga"]), segnaposti: dati.totale ?? dati.segnaposti.length, cancellati: dati.cancellati.length,
      guasto: dati.guasto ?? null, attivita_guasto: dati.eliminatiGuasti ? "Il file degli eliminati non si legge." : null,
    };
  };
  const stato = () => ({
    fase: "vuoto", errore: null, cartella: "sessioni", registrazioni: [], rifiutati: [], esclusi: [], fatte: [],
    aperta: { apertura: 1, titolo: "Sessione di prova", inizio: ore(0), durata: "1 min" },
  });
  const fascia = (t) => ({ da_ms: t[0], a_ms: t[1], tipo: "lunga", inizio: ore(t[0] / 1000), n: "S1" });
  const comandi = {
    stato,
    apri: stato,
    chiudi_sessione: () => ({ ...stato(), aperta: null }),
    scegli: () => ({ ...stato(), fase: "proposta", riassunto: "", conclusione: "", blocco: null, ore_perse: null }),
    elenco: () => ({ errore: null, sessioni: ["prova", "altra"].map((nome) => ({ nome, titolo: `Sessione ${nome}`, inizio: ore(0), durata: "1 min", aperta: nome === "prova", motivo: null })) }),
    grafico: ({ finestra }) => ({
      da_ms: finestra?.[0] ?? 0, a_ms: finestra?.[1] ?? 60_000, fuso: "UTC", vedi: "", buchi: null, senza_riposo: null, riposo: dati.riposo ?? [], tratti: [], scala: [0, 100], tacche: [],
      difetti: [], marcatori: [], media: [],
      interruzioni: (dati.interruzioni ?? []).filter(([da, a]) => a > (finestra?.[0] ?? 0) && da < (finestra?.[1] ?? 60_000)),
      note: dati.note.map((n, i) => ({ n: `N${i + 1}`, famiglia: "tuoi", da_ms: n.s * 1000, a_ms: null }))
        .filter((n) => n.da_ms >= (finestra?.[0] ?? 0) && n.da_ms < (finestra?.[1] ?? 60_000)),
      segnaposti: { fasce: dati.segnaposti.map(fascia), cancellate: dati.cancellati.map(fascia), cancellabili: !dati.eliminatiGuasti, soglia_mv: 5 },
    }),
    voci,
    dati: () => ({ difetti: "0", non_usabile: "0 s", inizio: ore(0), origine: "a mano", fuso: "UTC", originali: [], cartella: "prova" }),
    valore: () => ({ mv: 1, sopra: 0 }),
    finestra_esporta: () => ({ voci: "2 note, 1 rilevato.", scarto: dati.shift?.testo ?? "Nessuno", nome: "prova.zip", cartella: dati.cartella ?? "Documenti/SleepGuardian", fuso: null, blocco: null, senza_eventi: dati.senzaEventi ?? null }),
    scegli_cartella_esportazione: () => { dati.cartella = "/esempio/altra"; return comandi.finestra_esporta(); },
    esporta: () => (dati.annullata ? null : "prova.zip"),
    shift: () => dati.shift ?? null,
    salva_scarto: () => null,
    sensore: () => null,
    rimuovi_nota: ({ id }) => { dati.note = dati.note.filter((n) => n.id !== id); return voci(); },
    cancella: ({ tratto }) => {
      dati.segnaposti = dati.segnaposti.filter(([da]) => da !== tratto[0]);
      dati.cancellati = [...dati.cancellati, tratto];
      return voci();
    },
  };
  return { dati, comandi };
}

// La pagina con la notte di prova aperta e a video. `largo`: la finestra è da 1000 px in su.
// `prepara(dati)` cambia la notte finta prima che la si apra; `sistema` è il browser.
async function apri({ largo = true, prepara, sistema = "Macintosh" } = {}) {
  const document = pagina();
  const tempo = orologio();
  const { dati, comandi } = rust();
  prepara?.(dati);
  const chiamati = [];
  /* Gli argomenti di ogni chiamata, per comando. */
  const argomenti = {};
  /* `guasti[comando]`: il motivo con cui fallisce. `fermi[comando]`: risponde quando lo si chiama. */
  const guasti = {};
  const fermi = {};
  const invoke = (comando, dato) => {
    chiamati.push(comando);
    (argomenti[comando] ??= []).push(dato);
    return new Promise((ok, no) => {
      if (guasti[comando]) return no(guasti[comando]);
      /* La risposta è lo stato di quando il comando è eseguito, anche se arriva dopo. */
      const risposta = structuredClone(comandi[comando]?.(dato) ?? null);
      if (comando in fermi) fermi[comando] = () => ok(risposta);
      else ok(risposta);
    });
  };
  const larghezza = { matches: largo, ascolta: [], addEventListener(_, fai) { this.ascolta.push(fai); } };
  /* La finestra passa sopra o sotto i 1000 px. */
  const allarga = (si) => {
    larghezza.matches = si;
    for (const fai of larghezza.ascolta) fai();
  };
  const contesto = {
    document, navigator: { userAgent: sistema }, setTimeout: tempo.setTimeout, clearTimeout: tempo.clearTimeout, structuredClone,
    __TAURI__: { core: { invoke, Channel: class {} } },
    CSS: { escape: (s) => s },
    CustomEvent: class { constructor(type, opzioni) { this.type = type; this.detail = opzioni?.detail; } },
    Option: class {},
    ResizeObserver: class { observe() {} },
    IntersectionObserver: class { observe() {} },
    matchMedia: () => larghezza,
    /* Il colore è il nome del token: il disegno si legge senza foglio di stile. */
    getComputedStyle: () => ({ getPropertyValue: (nome) => nome }),
    addEventListener() {}, scrollTo() {}, innerHeight: 800, devicePixelRatio: 1,
  };
  contesto.window = contesto;
  contesto.Date = class extends Date { static now() { return tempo.now(); } };
  vm.createContext(contesto);
  const indice = fs.readFileSync(path.join(UI, "index.html"), "utf8");
  for (const [, nome] of indice.matchAll(/<script src="([^"]+)"/g)) {
    vm.runInContext(fs.readFileSync(path.join(UI, nome), "utf8"), contesto, { filename: path.join(UI, nome) });
  }
  const $ = (id) => document.getElementById(id);
  const uno = (s) => document.querySelector(s);
  const premi = async (dove) => {
    const nodo = typeof dove === "string" ? uno(dove) : dove;
    if (!nodo?.visibile()) throw new Error(`Non si vede: ${dove}`);
    nodo.focus();
    nodo.click();
    await calma();
  };
  await calma();
  await premi('[data-fuoco="apri prova"]');
  return { $, uno, premi, calma, allarga, document, tempo, dati, chiamati, argomenti, guasti, fermi, finestra: contesto };
}

module.exports = { apri };
