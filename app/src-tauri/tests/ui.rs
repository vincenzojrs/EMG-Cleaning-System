// L'interfaccia usa solo i colori di tokens.css e non carica nulla dalla rete.

fn read(name: &str) -> String {
    let path = format!("{}/../ui/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Il testo senza i commenti di riga, che iniziano con `// ` (un indirizzo no).
fn without_comments(text: &str) -> String {
    text.lines()
        .filter(|line| !matches!(line.trim_start().split(' ').next(), Some("//")))
        .map(|line| line.split(" // ").next().unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Il primo colore scritto a mano o indirizzo di rete trovato.
fn forbidden(text: &str) -> Option<String> {
    let text = text.to_lowercase();
    for part in [
        "http:", "https:", "//", "rgb(", "rgba(", "hsl(", "hsla(", "hwb(", "lab(", "lch(", "color(",
    ] {
        if text.contains(part) {
            return Some(part.into());
        }
    }
    let hex = text.split('#').skip(1).find_map(|after| {
        let word: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        (matches!(word.len(), 3 | 4 | 6 | 8) && word.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| format!("#{word}"))
    });
    hex.or_else(|| {
        text.split(|c: char| !c.is_ascii_alphabetic() && c != '-')
            .find(|word| {
                [
                    "white", "black", "gray", "grey", "silver", "red", "green", "blue", "yellow",
                    "orange", "purple",
                ]
                .contains(word)
            })
            .map(String::from)
    })
}

#[test]
fn no_hand_written_colours_and_no_network() {
    for name in [
        "index.html",
        "style.css",
        "importazione.js",
        "consultazione.js",
        "revisione.js",
        "esportazione.js",
    ] {
        assert_eq!(forbidden(&read(name)), None, "{name}");
    }
    for name in [
        "gesti.js",
        "navigatore.js",
        "navigatore.css",
        "annota.js",
        "annota.css",
        "etichette.js",
        "etichette.css",
        "avvenimenti.js",
        "avvenimenti.css",
    ] {
        // `color("--...")` è la sua funzione che legge un token, non il colore CSS `color()`.
        let text = without_comments(&read(name)).replace("color(\"--", "token(\"--");
        assert_eq!(forbidden(&text), None, "{name}");
    }
}

/// Nomi e motivi vengono dai file scelti: entrano nella pagina solo come testo.
#[test]
fn no_html_built_from_text() {
    for name in [
        "importazione.js",
        "consultazione.js",
        "gesti.js",
        "revisione.js",
        "esportazione.js",
        "navigatore.js",
        "annota.js",
        "etichette.js",
        "avvenimenti.js",
    ] {
        let script = read(name);
        for part in [
            "innerHTML",
            "outerHTML",
            "insertAdjacentHTML",
            "document.write",
        ] {
            assert!(!script.contains(part), "{name}: {part}");
        }
    }
}

/// Una sola area: il menu ha solo Consultazione e l'importazione parte dall'elenco.
#[test]
fn a_single_area_with_import_in_the_list() {
    let page = read("index.html");
    let nav = page.split("<nav").nth(1).unwrap();
    let nav = nav.split("</nav>").next().unwrap();
    assert_eq!(nav.matches("<button").count(), 1, "{nav}");
    assert!(nav.contains(">Consultazione<"));
    assert_eq!(page.matches(">Importa file EMG...<").count(), 2);
}

/// La pagina carica gli script in ordine: `consultazione.js` collega i gesti comuni. Che cosa
/// fa ogni gesto lo prova `ui-tests/gesti-emg.test.js`.
#[test]
fn gestures_are_loaded_before_the_charts() {
    let page = read("index.html");
    let at = |name| page.find(name).unwrap_or_else(|| panic!("{name}"));
    assert!(at("gesti.js") < at("consultazione.js"));
    assert!(at("consultazione.js") < at("revisione.js"));
}

/// `vista` è la schermata di `importazione.js`, che `consultazione.js` legge: una sua
/// variabile con lo stesso nome la coprirebbe.
#[test]
fn charts_do_not_shadow_the_import_screen() {
    assert!(read("importazione.js").contains("\nlet vista = "));
    let script = read("consultazione.js");
    for line in script.lines().map(str::trim_start) {
        let declared = ["let ", "const "]
            .iter()
            .find_map(|keyword| line.strip_prefix(keyword));
        let name = declared.map(|rest| rest.split(|c: char| !c.is_alphanumeric()).next());
        assert_ne!(name.flatten(), Some("vista"), "{line}");
    }
}

/// Niente pad né cursori: in tabella i segnaposti si filtrano per tipo e i dati della notte
/// li contano. Della regola delle contrazioni, della prova e del normalizzato non resta nulla.
#[test]
fn the_typed_activity_markers_are_on_screen_and_the_pad_is_gone() {
    let page = read("index.html");
    for part in [
        "<dt>Avvenimenti</dt>",
        ">Avvenimenti della notte<",
        "data-filtro=\"tutto\"",
        "data-filtro=\"rilevati\"",
        "data-filtro=\"tuoi\"",
        "data-filtro=\"sospetto\"",
        "data-filtro=\"assente\"",
        "data-filtro=\"eliminato\">Eliminati<",
    ] {
        assert!(page.contains(part), "{part}");
    }
    for part in ["pad.js", "id=\"pad"] {
        assert!(!page.contains(part), "{part}");
    }
    assert_eq!(page.matches("type=\"range\"").count(), 1);
    let pad = format!("{}/../ui/pad.js", env!("CARGO_MANIFEST_DIR"));
    assert!(!std::path::Path::new(&pad).exists());
    assert!(read("revisione.js").contains("elenco.segnaposti"));
    for name in [
        "index.html",
        "style.css",
        "consultazione.js",
        "gesti.js",
        "revisione.js",
        "esportazione.js",
    ] {
        let text = read(name).to_lowercase();
        for part in [
            "contrazion",
            "normalizz",
            "prova di massim",
            "prova_massimo",
        ] {
            assert!(!text.contains(part), "{name}: {part}");
        }
    }
}

/// Il pulsante, la finestra e il box dello shift sono a video e si usano da tastiera.
#[test]
fn export_and_shift_are_on_screen() {
    let page = read("index.html");
    for part in [
        "id=\"esporta-apri\"",
        "<dialog class=\"ap-finestra\" id=\"esporta\"",
        ">Segnale originale<",
        ">Note e avvenimenti<",
        ">Mostra nella cartella<",
        ">Cambia...<",
        "id=\"shift\"",
        "gli orari esportati si spostano in avanti",
    ] {
        assert!(page.contains(part), "{part}");
    }
    let at = |name| page.find(name).unwrap_or_else(|| panic!("{name}"));
    assert!(at("consultazione.js") < at("esportazione.js"));
    assert!(at("esportazione.js") < at("revisione.js"));
    assert!(read("esportazione.js").contains("\"Annulla esportazione\""));
}

/// `chiama()` riabilita ogni pulsante, scelta e campo: solo un `fieldset disabled` tiene
/// spenta la casella del segnale originale, che è sempre incluso.
#[test]
fn the_original_signal_cannot_be_unticked() {
    let page = read("index.html");
    let fieldset = page.split("<fieldset disabled").nth(1).expect("fieldset");
    let fieldset = fieldset.split("</fieldset>").next().unwrap();
    assert!(fieldset.contains("type=\"checkbox\" checked"), "{fieldset}");
    assert!(fieldset.contains(">Segnale originale<"), "{fieldset}");
}

/// La stessa famiglia di PolarPAP: riquadro del titolo, box sintetici, Shift in alto,
/// colonna delle voci e barra di annotazione.
#[test]
fn the_night_screen_has_the_family_layout() {
    let page = read("index.html");
    let at = |part: &str| page.find(part).unwrap_or_else(|| panic!("{part}"));
    let order = [
        "class=\"ap-scheda ap-notte\"",
        "class=\"ap-sintesi\"",
        "id=\"shift\"",
        "class=\"ap-grafici\"",
        "id=\"cons-grafico\"",
        "class=\"colonna-voci\"",
        "id=\"voci\"",
    ];
    assert!(order.map(at).is_sorted(), "{order:?}");
    let part = |from: &str, to: &str| &page[at(from)..][..page[at(from)..].find(to).unwrap()];
    let boxes = part("class=\"ap-sintesi\"", "</dl>");
    assert_eq!(boxes.matches("<div><dt>").count(), 3, "{boxes}");
    let title = part("class=\"ap-scheda ap-notte\"", "class=\"ap-sintesi\"");
    for id in [
        "titolo-cons-grafico",
        "esporta-apri",
        "note-guasto",
        "notte-difetti",
        "notte-fuso",
        "notte-origine",
        "notte-originali",
        "notte-cartella",
    ] {
        assert!(title.contains(id), "{id}");
    }
    // Niente "Comandi" né testo di istruzioni.
    for part in ["class=\"comandi\"", "Trascina sul grafico"] {
        assert!(!page.contains(part), "{part}");
    }
    // "Comandi" è solo l'intestazione di colonna della tabella per chi non vede.
    assert_eq!(
        page.matches(">Comandi<").count(),
        page.matches("class=\"solo-lettori\">Comandi<").count()
    );
    let column = part("class=\"colonna-voci\"", "</section>");
    // Il contenuto è il menu comune: l'app gli dà i filtri.
    assert!(
        column.contains("aria-labelledby=\"colonna-titolo\""),
        "{column}"
    );
    let review = read("revisione.js");
    assert!(review.contains("window.avvenimenti.menu(document.querySelector(\".colonna-voci\")"));
    for filtro in ["\"Tutte\"", "\"Lunghe\"", "\"Brevi\"", "\"Punte\""] {
        assert!(review.contains(filtro), "{filtro}");
    }
}

/// Niente "Altro", "Annota" né "Cancella" accanto al grafico; in colonna ogni riga ha i suoi
/// pulsanti con un nome per esteso, e un clic su una voce o su un'ora non cambia la durata.
#[test]
fn the_column_replaces_the_extra_buttons_and_a_click_does_not_zoom() {
    let page = read("index.html");
    for part in [
        "menu-altro",
        ">Altro<",
        "nota-aggiungi",
        "segnaposto-cancella",
    ] {
        assert!(!page.contains(part), "{part}");
    }
    let review = read("revisione.js");
    for part in [
        "tasto(\"elimina\", \"stato\", `Elimina ${nome}`",
        "tasto(\"recupera\", \"stato\", `Recupera ${nome}`",
        "tasto(\"modifica\", \"modifica\", `Modifica ${n}`",
        "tasto(\"elimina\", \"rimuovi\", `Elimina ${n}`",
    ] {
        assert!(review.contains(part), "{part}");
    }
    // I rilevati non hanno la matita: si eliminano e al loro posto si crea una nota.
    assert!(!review.contains("\"annota\","));
    assert!(read("avvenimenti.js").contains("nodo.title = etichetta;"));
    // Niente dettaglio a comparsa, e in tabella gli stessi tasti tondi: niente pulsanti scritti.
    for part in [
        "voce-scelta",
        "azione(\"Modifica\"",
        "\"tieni\"",
        "pulsante(",
    ] {
        assert!(!review.contains(part), "{part}");
    }
    for part in [
        "window.avvenimenti.rigaTabella(",
        "window.avvenimenti.riga(",
        "window.avvenimenti.taglia(",
    ] {
        assert!(review.contains(part), "{part}");
    }
    assert!(read("avvenimenti.css")
        .contains(".avv-riga--eliminata .voce-riga { text-decoration: line-through;"));
    assert!(!review.contains("vistaGrafico.vai(v.ms)"));
    // La vista a 10 minuti a cui portava un'ora non c'è più.
    assert!(!read("consultazione.js").contains("RIGA"));
}

/// Con un filtro la colonna dice quanti altri segnaposti del tratto andranno comunque in export.
#[test]
fn the_column_counts_what_the_filter_hides() {
    assert!(read("avvenimenti.js").contains("\"colonna-altre\""));
    let review = read("revisione.js");
    assert!(review.contains("menu.altre(nascosti);"));
    assert!(review.contains("let tipoColonna = \"lunga\";"));
    assert!(read("avvenimenti.js").contains("in export"));
}

/// Un punto non ancora disegnato non è visto, o la sua riga non si sceglie; e un comando che
/// sparisce passa il fuoco a chi resta. Il comportamento si prova a schermo.
#[test]
fn a_point_out_of_view_is_still_picked_and_focus_is_not_lost() {
    let review = read("revisione.js");
    for part in [
        "punto < disegnato.da_ms || punto >= disegnato.a_ms",
        // Visto nulla: un Esc che torna a `null` deve comunque spegnere "Annota".
        "puntoVisto = undefined;",
        "if (nascosto && document.activeElement === $(\"annota\")) $(\"cons-riquadro\").focus",
    ] {
        assert!(review.contains(part), "{part}");
    }
}

/// I testi di riepilogo sono da 13 px; lo Shift ha riassunto e freccia a destra e, aperto,
/// gli orari originali accanto a quelli con lo scarto.
#[test]
fn summary_texts_and_the_shift_box_are_like_polarpap() {
    let components = read("componenti.css");
    for part in [
        ".ap-dati{display:flex;flex-wrap:wrap;gap:var(--spazio-3) var(--spazio-7);margin:0;font-size:13px}",
        ".ap-sintesi dt{font-size:13px;",
        ".ap-sintesi small{font-size:13px;",
        ".ap-riassunto{min-width:0;margin-left:auto;text-align:right;font-size:13px;",
    ] {
        assert!(components.contains(part), "{part}");
    }
    assert!(read("avvenimenti.css").contains(".avv-quante { font-size: 13px;"));
    let page = read("index.html");
    let shift = page.split("id=\"shift\"").nth(1).unwrap();
    let shift = shift.split("</details>").next().unwrap();
    for part in [
        "class=\"ap-freccia\"",
        "<fieldset class=\"ap-shift\"",
        ">Originale</th>",
        ">Con lo shift</th>",
        "id=\"shift-inizio-originale\"",
        "id=\"shift-fine-originale\"",
    ] {
        assert!(shift.contains(part), "{part}");
    }
}

/// Media mobile come in PolarPAP, da 1 a 60 s con partenza a 10: curva blu dei segnaposti,
/// originale grigio sotto, e la casella nella finestra "Esporta".
#[test]
fn the_moving_average_controls_are_on_screen() {
    let page = read("index.html");
    for part in [
        "id=\"media-attiva\" type=\"checkbox\"",
        "id=\"media-ampiezza\" type=\"range\" min=\"1\" max=\"60\" step=\"1\" value=\"10\"",
        "id=\"esporta-media\"",
        ">Medie mobili<",
    ] {
        assert!(page.contains(part), "{part}");
    }
    let script = read("consultazione.js");
    assert!(script.contains("colore(\"--accento-medio\")"));
    assert!(script.contains("curve(grafico.media, colore(\"--accento\"), 2.5)"));
    assert!(page.contains("ap-tratto ap-tratto--media"));
    assert!(
        read("componenti.css").contains(".ap-tratto--media{border-top:3px solid var(--accento)}")
    );
}

/// Il navigatore comune a PolarPAP, in basso: la notte in piccolo al posto delle durate e
/// della riga dello zoom, senza "Annota alle". Il modulo della nota sta sopra.
#[test]
fn the_navigator_replaces_the_zoom_row() {
    let page = read("index.html");
    let at = |part: &str| page.find(part).unwrap_or_else(|| panic!("{part}"));
    assert!(page.contains("href=\"navigatore.css\""));
    assert!(at("navigatore.js") < at("consultazione.js"));
    assert!(at("id=\"rev-note\"") < at("id=\"cons-navigatore\""));
    for part in [
        "data-durata",
        "cons-zoom",
        "cons-intervallo",
        "cons-indietro",
        "cons-avanti",
        "Annulla zoom",
    ] {
        assert!(!page.contains(part), "{part}");
    }
    let charts = read("consultazione.js");
    for part in [
        "window.navigatore($(\"cons-navigatore\")",
        "nav.watch([riquadro]);",
    ] {
        assert!(charts.contains(part), "{part}");
    }
    assert!(!charts.contains("storia"));
    assert!(!charts.contains("nota-alle"));
    // "<" e ">" hanno tutti gli istanti, anche oltre le righe della tabella.
    assert!(read("revisione.js").contains("elenco?.istanti"));
}

/// Sotto il grafico i box richiudibili sono come quello dello Shift temporale: titolo,
/// riassunto a destra e freccia, senza il triangolino del sistema.
#[test]
fn collapsible_boxes_look_like_the_time_shift_one() {
    let page = read("index.html");
    let boxes: Vec<&str> = page
        .split("<details ")
        .skip(1)
        .filter(|part| part.starts_with("class=\"ap-scheda ap-richiudibile\""))
        .collect();
    assert_eq!(boxes.len(), 2);
    for part in boxes {
        let head = part.split("</summary>").next().unwrap();
        for wanted in [
            "class=\"ap-sezione\"",
            "class=\"ap-riassunto\"",
            "class=\"ap-freccia\"",
        ] {
            assert!(head.contains(wanted), "{wanted}: {head}");
        }
    }
    assert!(page.contains(">Shift temporale</h2>"));
    assert!(!page.contains(">Shift</h2>"));
    let export = read("esportazione.js");
    for old in ["Shift di ", "Nessuno shift.", "`Shift: "] {
        assert!(!export.contains(old), "{old}");
    }
}

/// Il navigatore sta dove stava "Annota alle", 48 px sopra il fondo, e la pagina gli lascia il
/// posto. I tondi della colonna sono compatti e le righe staccate.
#[test]
fn the_navigator_height_and_the_small_round_buttons() {
    assert!(read("index.html").contains("id=\"rev-note\" class=\"navigatore-posto\""));
    assert!(read("navigatore.css")
        .contains(".navigatore-posto { position: sticky; bottom: var(--spazio-9);"));
    assert!(read("tokens.css").contains("--spazio-9: 48px;"));
    let shared = read("avvenimenti.css");
    for part in [
        "button.avv-tasto { display: grid; place-items: center;",
        "width: var(--comando-compatto); min-width: var(--comando-compatto); height: var(--comando-compatto);",
        ".avv-riga + .avv-riga { margin-top: var(--spazio-1); }",
    ] {
        assert!(shared.contains(part), "{part}");
    }
}

/// Il sensore si rinomina accanto al titolo del grafico: una matita, il campo, le unità
/// fuori dal campo, salva e annulla.
#[test]
fn the_sensor_is_renamed_next_to_the_chart_title() {
    let page = read("index.html");
    let card = page.split("class=\"ap-media\"").nth(1).unwrap();
    let card = card.split("id=\"cons-riquadro\"").next().unwrap();
    for part in [
        "id=\"titolo-segnale\">Segnale (mV, 100 Hz)</h2>",
        "id=\"sensore-rinomina\" aria-label=\"Rinomina il sensore\"",
        "<span class=\"avv-icona avv-icona--modifica\" aria-hidden=\"true\"></span></button>",
        "id=\"sensore-modulo\"",
        "list=\"sensori-usati\"",
        "<span class=\"unita\">(mV, 100 Hz)</span>",
        "id=\"sensore-annulla\"",
        "title=\"Invio salva, Esc annulla - Nome originale: Segnale\"",
    ] {
        assert!(card.contains(part), "{part}");
    }
    assert!(!page.contains("campo-sensore"));
    // Niente riga sotto il campo: entrando e uscendo dalla modifica nulla si sposta.
    assert!(!page.contains("sensore-aiuto"));
    // Salvare il nome è un'azione di contesto, azzurra.
    assert!(card.contains(
        "class=\"ap-btn ap-btn--contesto ap-btn--compatto ap-btn--icona\" id=\"sensore-salva\""
    ));
    assert!(read("style.css").contains(
        ".titolo-segnale, #sensore-modulo { display: flex; align-items: center; gap: var(--spazio-2); height: 20px; min-width: 0; margin: 0; }"
    ));
    let script = read("esportazione.js");
    for part in [
        "evento.key !== \"Escape\"",
        "$(\"sensore-rinomina\").focus()",
    ] {
        assert!(script.contains(part), "{part}");
    }
}

/// La nota si scrive nella finestrella accanto al cursore, comune a PolarPAP: niente più
/// modulo in fondo alla pagina.
#[test]
fn notes_are_written_in_the_window_next_to_the_cursor() {
    let page = read("index.html");
    assert!(page.contains("href=\"annota.css\""));
    let at = |part: &str| page.find(part).unwrap_or_else(|| panic!("{part}"));
    assert!(at("annota.js") < at("revisione.js"));
    assert!(page.contains("id=\"finestrella\""));
    assert!(page.contains("id=\"bozza-conferma\""));
    assert!(!page.contains("nota-modulo"));
    let review = read("revisione.js");
    for part in [
        "window.annota($(\"finestrella\")",
        "[\"Artefatto\", \"Picco\", \"Nota\", \"Risveglio\"]",
        "testo.maxLength = 200;",
        "finestra.twice(",
        "finestra.dirty()",
    ] {
        assert!(review.contains(part), "{part}");
    }
    assert!(read("consultazione.js").contains("vistaGrafico.dove ="));
}

/// "Mostra nella cartella" sta nella testata, a destra accanto a "Esporta"; la pagina non
/// passa nessun percorso.
#[test]
fn the_session_folder_button_sits_next_to_export() {
    let page = read("index.html");
    let head = page.split("ap-scheda ap-notte").nth(1).unwrap();
    let head = head.split("<dl").next().unwrap();
    let at = |part: &str| head.find(part).unwrap_or_else(|| panic!("{part}"));
    assert!(at(">Mostra nella cartella</button>") < at(">Esporta</button>"));
    assert!(read("esportazione.js").contains("invoke(\"mostra_sessione\")"));
}

/// "Annota" sta nel navigatore, col tasto A in silenzio: sul grafico non c'è un secondo
/// pulsante e nessun tasto è scritto.
#[test]
fn annotate_lives_in_the_navigator_without_written_keys() {
    let page = read("index.html");
    for part in ["id=\"annota\"", "<kbd", "segnale-comandi"] {
        assert!(!page.contains(part), "{part}");
    }
    let charts = read("consultazione.js");
    for part in [
        "annotate: () => vistaGrafico.apriNota(scelto)",
        "nav.annotate.id = \"annota\";",
    ] {
        assert!(charts.contains(part), "{part}");
    }
}

/// Lo schema comune a PolarPAP: trattini senza nomi, sotto una riga sola di scritte, poi il
/// riquadro con il solo segnale e l'asse senza triangoli.
#[test]
fn the_chart_has_the_shared_layout() {
    let page = read("index.html");
    let at = |part: &str| page.find(part).unwrap_or_else(|| panic!("{part}"));
    assert!(page.contains("href=\"etichette.css\""));
    assert!(at("etichette.js") < at("consultazione.js"));
    let script = read("consultazione.js");
    for part in [
        "BAR_TOP",
        "BAR_HIGH",
        "PLOT_TOP",
        "nomi = window.avvenimenti.sopra(",
        "window.etichette.at(nomi",
        "window.etichette.list(gruppo)",
        "grafico.interruzioni",
        "\"Marcatore\"",
    ] {
        assert!(script.contains(part), "{part}");
    }
    // La riga delle scritte la disegna il componente comune, con etichette.js.
    let shared = read("avvenimenti.js");
    for part in ["etichette.countWidth(g)", "etichette.draw(g, scritte"] {
        assert!(shared.contains(part), "{part}");
    }
    for part in [
        "f.n, qui",
        "g.fillText(n.n",
        "g.fillText(d.nome",
        "g.closePath()",
        "FASCIA_NOMI",
    ] {
        assert!(!script.contains(part), "{part}");
    }
    assert!(!script.contains("i triangoli"));
}

/// Annota è il primo comando del navigatore e il più grande.
#[test]
fn annotate_is_the_first_and_biggest_navigator_button() {
    let css = read("navigatore.css");
    for part in [
        "font-size: 14px;",
        "min-width: 120px;",
        "min-height: var(--spazio-8);",
    ] {
        let rule = css
            .split(".navigatore .navigatore-annota {")
            .nth(1)
            .unwrap();
        assert!(rule.split('}').next().unwrap().contains(part), "{part}");
    }
}

/// Le quattro famiglie: componente comune sui grafici, legenda in cima alla colonna e,
/// quando la colonna non c'è, in una riga sopra il primo grafico.
#[test]
fn the_night_events_use_the_shared_component() {
    let page = read("index.html");
    let at = |part: &str| page.find(part).unwrap_or_else(|| panic!("{part}"));
    assert!(page.contains("href=\"avvenimenti.css\""));
    assert!(at("etichette.js") < at("avvenimenti.js"));
    assert!(at("avvenimenti.js") < at("consultazione.js"));
    assert!(at("id=\"avv-legenda-riga\"") < at("id=\"cons-grafico\""));
    // La legenda in cima alla colonna la mette il menu comune, prima del titolo.
    let menu = read("avvenimenti.js");
    let within = |part: &str| menu.find(part).unwrap_or_else(|| panic!("{part}"));
    assert!(within("conId(\"avv-legenda\"") < within("conId(\"colonna-titolo\""));
    let charts = read("consultazione.js");
    for part in [
        "window.avvenimenti.sfondo(",
        "window.avvenimenti.sopra(",
        "window.avvenimenti.motivo(",
        "zones: vistaGrafico.zone?.()",
    ] {
        assert!(charts.contains(part), "{part}");
    }
    // Il filtro della colonna vale anche per "<" e ">", mai per il grafico.
    assert!(read("revisione.js").contains("tipoColonna === \"tutte\" || tipo === tipoColonna"));
    assert!(!charts.contains("tipoColonna"));
}

/// La rimozione di una nota non chiede conferma: aspetta 5 secondi, e chi cambia sessione o
/// esporta la fa partire prima e la aspetta.
#[test]
fn removals_are_flushed_before_the_session_changes_or_is_exported() {
    assert!(!read("index.html").contains("nota-conferma"));
    let chiama = read("importazione.js");
    assert!(chiama.contains("await window.avvenimenti.attese.subito()"));
    let flush = chiama.find("errore = await rimozioniInAttesa();").unwrap();
    assert!(
        flush
            < chiama
                .find("stato = await invoke(comando, argomenti);")
                .unwrap()
    );
    let export = read("esportazione.js");
    let open = export.split("$(\"esporta-apri\")").nth(1).unwrap();
    let flush = open.find("await rimozioniInAttesa();").unwrap();
    assert!(flush < open.find("leggi(\"finestra_esporta\")").unwrap());
    let note = read("revisione.js");
    assert_eq!(note.matches("\"rimuovi_nota\"").count(), 1);
    assert!(note.contains("inFila(\"rimuovi_nota\""));
    assert!(note.contains("attese.avvia(chiaveDi(id)"));
    assert!(note.contains("attese.ripristina(chiaveDi(inModifica))"));
}

/// I pulsanti con un solo simbolo lo disegnano: un carattere non sta al centro.
#[test]
fn single_symbol_buttons_are_drawn_not_typed() {
    let page = read("index.html");
    for symbol in ['\u{270E}', '\u{2713}', '\u{2715}'] {
        assert!(!page.contains(symbol), "{symbol}");
    }
    for icon in ["modifica", "spunta", "elimina"] {
        assert!(
            page.contains(&format!("avv-icona avv-icona--{icon}")),
            "{icon}"
        );
    }
}

/// Negli stili dell'app nessun testo sotto 12 px e nessun peso oltre 600 (i colori scritti a mano
/// li cerca il primo test). `strong` di sistema è 700: qui torna 600.
#[test]
fn own_styles_have_no_small_text_and_no_bold_700() {
    let style = read("style.css");
    for after in style.split("font-size:").skip(1) {
        let size: String = after
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        assert!(size.parse::<u32>().unwrap() >= 12, "font-size: {after}");
    }
    for part in ["700", "bold"] {
        assert!(!style.contains(part), "{part}");
    }
    assert!(style.contains("strong { font-weight: 600; }"));
}
