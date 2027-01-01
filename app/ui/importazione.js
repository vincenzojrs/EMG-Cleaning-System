"use strict";

/* La pagina disegna lo stato che riceve. Ciò che viene dai file entra solo con textContent. */

const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

let stato = null;
let inModifica = null; /* l'accensione di cui si sta scrivendo l'ora */
let occupato = false;
let vista = "";

function el(tag, testo, classe) {
  const nodo = document.createElement(tag);
  if (testo !== undefined) nodo.textContent = testo;
  if (classe) nodo.className = classe;
  return nodo;
}

function pulsante(testo, fuoco, azione) {
  const nodo = el("button", testo, "ap-btn");
  nodo.type = "button";
  nodo.dataset.fuoco = fuoco;
  nodo.addEventListener("click", azione);
  return nodo;
}

function tabella(colonne, righe) {
  const nodo = el("table", undefined, "ap-tabella");
  const testa = nodo.createTHead().insertRow();
  for (const colonna of colonne) testa.append(el("th", colonna));
  const corpo = nodo.createTBody();
  for (const celle of righe) {
    const riga = corpo.insertRow();
    for (const cella of celle) riga.insertCell().append(cella);
  }
  return nodo;
}

/* Il menu "Sta in" di un file. `qui` è la voce scelta. */
function menu(file, qui) {
  const select = el("select");
  select.setAttribute("aria-label", `Sposta ${file}`);
  select.dataset.fuoco = `sposta ${file}`;
  const voci = stato.registrazioni.map((_, i) => [`Registrazione ${i + 1}`, { in: i }]);
  voci.push(["Nuova registrazione", "nuova"], ["Non importare", "fuori"]);
  for (const [testo, destinazione] of voci) {
    const scelta = JSON.stringify(destinazione);
    select.append(new Option(testo, scelta, false, scelta === JSON.stringify(qui)));
  }
  select.addEventListener("change", () =>
    chiama("sposta", { file, destinazione: JSON.parse(select.value) }),
  );
  const campo = el("label", undefined, "ap-campo");
  campo.append(select);
  return campo;
}

function tabellaFile(file, qui) {
  const nodo = el("div", undefined, "scorre");
  nodo.append(
    tabella(
      ["File", "Durata", "Inizio", "Fine", "Campioni", "Marcatori", "Sta in"],
      file.map((f) => [f.nome, f.durata, f.inizio, f.fine, f.campioni, String(f.marcatori), menu(f.nome, qui)]),
    ),
  );
  return nodo;
}

function registrazione(r, i) {
  const scheda = el("div", undefined, "ap-scheda");
  scheda.append(el("h2", r.titolo, "ap-sezione"));
  for (const a of r.accensioni) {
    const inizio = el("div", undefined, "ap-comandi");
    inizio.append(el("strong", a.inizio));
    if (a.ora_modificabile) {
      const testo = a.ha_ora ? "Correggi l'ora" : "Scrivi l'ora";
      inizio.append(
        pulsante(testo, `ora ${a.id}`, () => {
          inModifica = a.id;
          $("data").value = a.data;
          $("orario").value = a.ora;
          $("errore").hidden = true;
          $("doppia").hidden = true;
          disegna();
        }),
      );
    }
    scheda.append(inizio);
    for (const nota of a.note) scheda.append(el("p", nota, "ap-nota"));
    scheda.append(tabellaFile(a.file, { in: i }));
    for (const avviso of a.avvisi) scheda.append(el("p", avviso, "ap-avviso"));
  }
  return scheda;
}

function proposta() {
  const piena = stato.registrazioni.length > 0;
  $("riassunto").textContent = stato.riassunto;
  $("riassunto").hidden = !piena;
  $("conclusione").textContent = stato.conclusione;
  $("conclusione").hidden = !piena;
  $("rifiutati").hidden = stato.rifiutati.length === 0;
  $("elenco-rifiutati").replaceChildren(...stato.rifiutati.map((m) => el("li", m)));
  $("ore-perse").hidden = !stato.ore_perse;
  $("ore-perse").textContent = stato.ore_perse ?? "";
  $("registrazioni").replaceChildren(...stato.registrazioni.map(registrazione));
  $("esclusi").hidden = stato.esclusi.length === 0;
  $("tabella-esclusi").replaceChildren(tabellaFile(stato.esclusi, "fuori"));
  $("blocco").hidden = !stato.blocco;
  $("blocco").textContent = stato.blocco ?? "";
  $("crea").disabled = Boolean(stato.blocco);
}

/* Falso se l'accensione non c'è più. */
function schermataOra() {
  for (const [i, r] of stato.registrazioni.entries()) {
    const a = r.accensioni.find((x) => x.id === inModifica);
    if (!a) continue;
    const primo = a.file[0].nome;
    $("domanda").textContent = a.ha_ora
      ? `Correggi l'ora di inizio dell'accensione che comincia con ${primo}.`
      : `Il file ${primo} non sa che ora è. Scrivila tu.`;
    $("di-quale").textContent = stato.registrazioni[i].titolo;
    $("file-ora").replaceChildren(
      ...a.file.map((f) =>
        el("li", `${f.nome} - durata ${f.durata} - ${f.campioni} campioni - marcatori: ${f.marcatori}`),
      ),
    );
    return true;
  }
  return false;
}

function fatte() {
  const create = stato.fatte.filter((f) => !f.stato.startsWith("Non creata"));
  $("titolo-fatto").textContent = create.length ? "Sessioni create" : "Nessuna sessione creata";
  $("copiati").hidden = create.length < stato.fatte.length;
  $("apri-consultazione").hidden = !(stato.aperta && stato.fatte[0]?.stato.startsWith("Aperta"));
  $("tabella-fatte").replaceChildren(
    tabella(
      ["Sessione", "Cartella", "File copiati", "Stato"],
      stato.fatte.map((f) => [
        f.sessione,
        el("code", f.cartella),
        f.file,
        f.ora_a_mano ? `${f.stato} - ora inserita a mano` : f.stato,
      ]),
    ),
  );
}

function disegna() {
  if (inModifica && !(stato.fase === "proposta" && schermataOra())) inModifica = null;
  const nuova = inModifica ? "ora" : stato.fase;
  for (const id of ["proposta", "ora", "fatto"]) $(id).hidden = id !== nuova;
  $("imp-testa").hidden = nuova === "ora";
  if (nuova === "proposta") proposta();
  if (nuova === "fatto") fatte();

  $("destinazione").hidden = nuova === "ora";
  $("cartella").textContent = stato.cartella
    ? `Le sessioni si salvano in ${stato.cartella}`
    : 'Al primo "Crea sessioni" scegli la cartella in cui salvarle.';
  $("cambia").hidden = !stato.cartella;

  const aperta = stato.aperta;
  $("nessuna").hidden = Boolean(aperta);
  $("aperta").hidden = !aperta;
  if (aperta) {
    $("aperta-titolo").textContent = aperta.titolo;
    $("aperta-inizio").textContent = `Dalle ${aperta.inizio.slice(0, 5)}, ${aperta.durata}`;
  }

  /* Cambiando schermata il fuoco va al titolo. */
  if (vista && vista !== nuova) {
    window.scrollTo(0, 0);
    /* "vuoto" non ha una schermata: l'elenco lo mostra la Consultazione. */
    $(`titolo-${nuova}`)?.focus();
  }
  vista = nuova;
}

function mostraErrore(testo) {
  $("errore").textContent = testo ?? "";
  $("errore").hidden = !testo;
  if (testo) $("errore").scrollIntoView({ block: "nearest" });
}

/* Perché l'ultima rimozione non è riuscita: lo scrive revisione.js. */
let nonRimossa = null;

/* Le rimozioni in attesa partono adesso. `null` se sono riuscite tutte, altrimenti il motivo:
   chi le aspettava si ferma e lo dice dove si vede. */
async function rimozioniInAttesa() {
  nonRimossa = null;
  /* Mai `null` se è fallita, anche senza motivo: il comando partirebbe. */
  return (await window.avvenimenti.attese.subito()) ? null : (nonRimossa ?? "La nota non è stata eliminata.");
}

/* I comandi che possono cambiare la sessione aperta. */
const CAMBIANO_SESSIONE = ["apri", "riapri_creata", "crea", "chiudi_sessione"];

/* Un comando alla volta: finché non risponde i controlli restano fermi. Vero se è riuscito. */
async function chiama(comando, argomenti) {
  if (occupato) return false;
  const fuoco = document.activeElement?.dataset.fuoco;
  /* Con una nota scritta a metà prima si chiede, come in PolarPAP. */
  if (CAMBIANO_SESSIONE.includes(comando)) {
    nonRimossa = null;
    if (!(await vistaGrafico.puoLasciare())) return false;
    /* Una rimozione fallita durante la domanda: ci si ferma, o il comando ne cancellerebbe l'errore. */
    if (nonRimossa) {
      mostraErrore(nonRimossa);
      return false;
    }
  }
  occupato = true;
  const controlli = document.querySelectorAll("button, select, input");
  for (const controllo of controlli) controllo.disabled = true;
  mostraErrore(null);
  $("attesa").hidden = comando === "stato";
  let errore = null;
  let fermo = false;
  try {
    /* Le rimozioni in attesa finiscono prima: dopo, la sessione aperta può essere un'altra.
       Se una fallisce il comando non parte, la riga torna e l'errore si vede in cima. */
    errore = await rimozioniInAttesa();
    fermo = errore !== null;
    if (!fermo) {
      stato = await invoke(comando, argomenti);
      errore = stato.errore;
      if (comando === "imposta_ora") {
        $("doppia").hidden = !stato.chiedi_quale;
        if (!errore) inModifica = null;
      }
    }
  } catch (e) {
    errore = String(e);
  }
  for (const controllo of controlli) controllo.disabled = false;
  $("attesa").hidden = true;
  occupato = false;
  if (stato) {
    disegna();
    if (fuoco) document.querySelector(`[data-fuoco="${CSS.escape(fuoco)}"]`)?.focus();
  }
  mostraErrore(errore);
  /* Un comando fermato non è avvenuto: la schermata resta quella. */
  document.dispatchEvent(new CustomEvent("comando", { detail: fermo ? null : comando }));
  return !errore && !fermo;
}

function conferma(quale) {
  chiama("imposta_ora", {
    accensione: inModifica,
    data: $("data").value,
    ora: $("orario").value,
    quale,
  });
}

/* Su Windows l'app è solo compilata: lo si dice lì. */
$("windows").hidden = !/Windows/.test(navigator.userAgent);
for (const nodo of document.querySelectorAll("[data-scegli]")) {
  nodo.addEventListener("click", () => chiama("scegli"));
}
for (const nodo of document.querySelectorAll("[data-quale]")) {
  nodo.addEventListener("click", () => conferma(nodo.dataset.quale));
}
$("modulo").addEventListener("submit", (evento) => {
  evento.preventDefault();
  conferma(null);
});
$("indietro").addEventListener("click", () => {
  inModifica = null;
  mostraErrore(null);
  disegna();
});
$("crea").addEventListener("click", () => chiama("crea"));
$("cambia").addEventListener("click", () => chiama("cambia_cartella"));
$("chiudi").addEventListener("click", () => chiama("chiudi_sessione"));
