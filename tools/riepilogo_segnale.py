"""Riepilogo di un CSV del logger EMG: il segnale è un inviluppo o grezzo?

Stampa solo numeri riassuntivi e non scrive file.
Uso: python3 tools/riepilogo_segnale.py <file>
"""

import math
import sys
from statistics import median

# Soglie di partenza, non prese dalla letteratura (piano EP-02).
INTERVALLO_MASSIMO_MS = 15
FINESTRA_S = 1
BLOCCO_RIPOSO_MS = 60_000
STACCATO_MV = 1700
ZERO_MV = 5
ATTIVA_VOLTE = 3
ATTIVA_MINIMO_MV = 5
ATTIVE_MINIME = 10
INVILUPPO_ASIMMETRIA = 0.6
INVILUPPO_SOMIGLIANZA = 0.7
GREZZO_ASIMMETRIA = 0.3
GREZZO_SOMIGLIANZA = 0.5


def leggi(righe):
    """Primo canale, diviso in tratti continui di (tempo_ms, mV)."""
    intestazione = None
    tratti, scartate, pause, durata_ms, epoca = [], 0, 0, 0, 0
    precedente = None
    for riga in righe:
        if riga.startswith("#") or not riga.strip():
            continue
        campi = riga.strip().split(",")
        if intestazione is None:
            if campi[:2] != ["campione", "tempo_ms"] or len(campi) < 3:
                raise ValueError("intestazione assente")
            intestazione = len(campi)
            continue
        try:
            # Senza a capo l'ultima riga è troncata: il valore può essere monco.
            if len(campi) != intestazione or not riga.endswith("\n"):
                raise ValueError
            campione, tempo, mv = int(campi[0]), int(campi[1]), float(campi[2])
            if not math.isfinite(mv):
                raise ValueError
        except ValueError:
            scartate += 1
            continue
        if precedente is None:
            tratti.append((epoca, []))
        else:
            intervallo = tempo - precedente[1]
            if campione != precedente[0] + 1 or not 0 <= intervallo <= INTERVALLO_MASSIMO_MS:
                pause += 1
                durata_ms += max(intervallo, 0)
                epoca += intervallo < 0  # il logger è ripartito
                tratti.append((epoca, []))
        tratti[-1][1].append((tempo, mv))
        precedente = campione, tempo
    if intestazione is None:
        raise ValueError("intestazione assente")
    return tratti, scartate, pause, durata_ms / 1000


def somiglianza_vicini(valori):
    media = sum(valori) / len(valori)
    scarti = [v - media for v in valori]
    energia = sum(s * s for s in scarti)
    if not energia:
        return 1.0  # finestra costante: liscia per definizione
    return sum(a * b for a, b in zip(scarti, scarti[1:])) / energia


def asimmetria_di(finestre):
    """Da -1 (solo sotto il riposo) a 1 (solo sopra), su coppie (riposo, valori); 0 senza scostamenti."""
    sopra = sum(v - r for r, valori in finestre for v in valori if v > r)
    sotto = sum(r - v for r, valori in finestre for v in valori if v < r)
    return (sopra - sotto) / (sopra + sotto) if sopra + sotto else 0.0


def riepiloga(righe):
    tratti, scartate, pause, durata_pause = leggi(righe)

    intervalli = sum(len(t) - 1 for _, t in tratti)
    tempo_ms = sum(t[-1][0] - t[0][0] for _, t in tratti)
    frequenza = 1000 * intervalli / tempo_ms if tempo_ms else None
    n = round(frequenza * FINESTRA_S) if frequenza else 0

    # Finestre intere di n campioni, ognuna dentro un solo tratto.
    valide, escluse, inizio = [], 0, {}
    for epoca, tratto in tratti:
        zero = inizio.setdefault(epoca, tratto[0][0])
        for i in range(0, len(tratto) - n + 1, n) if n > 1 else ():
            valori = [v for _, v in tratto[i:i + n]]
            if 2 * sum(v >= STACCATO_MV or v <= ZERO_MV for v in valori) >= n:
                escluse += 1
            else:
                valide.append(((epoca, (tratto[i][0] - zero) // BLOCCO_RIPOSO_MS), valori))

    blocchi = {}
    for blocco, valori in valide:
        blocchi.setdefault(blocco, []).append(median(valori))
    riposi = {blocco: median(m) for blocco, m in blocchi.items()}
    scostamenti = [sum(abs(v - riposi[b]) for v in valori) / len(valori) for b, valori in valide]
    soglia = ATTIVA_VOLTE * median(scostamenti) if scostamenti else 0
    attive = [(riposi[b], valori) for (b, valori), s in zip(valide, scostamenti)
              if s > soglia and s >= ATTIVA_MINIMO_MV]

    asimmetria = somiglianza = None
    esito = "dati insufficienti"
    if len(attive) >= ATTIVE_MINIME:
        asimmetria = asimmetria_di(attive)
        somiglianza = median(somiglianza_vicini(valori) for _, valori in attive)
        if asimmetria >= INVILUPPO_ASIMMETRIA and somiglianza >= INVILUPPO_SOMIGLIANZA:
            esito = "inviluppo"
        # Il grezzo oscilla dentro ogni finestra: un riposo che si sposta si compensa solo nella somma.
        elif (abs(asimmetria) <= GREZZO_ASIMMETRIA and somiglianza <= GREZZO_SOMIGLIANZA
              and median(abs(asimmetria_di([f])) for f in attive) <= GREZZO_ASIMMETRIA):
            esito = "grezzo"
        else:
            esito = "incerto"

    # Solo dalle finestre valide: con almeno una, nessun percentile è il minimo o il massimo.
    ordinati = sorted(v for _, valori in valide for v in valori)
    percentili = {p: ordinati[(len(ordinati) - 1) * p // 100] if ordinati else None
                  for p in (5, 25, 50, 75, 95)}

    return {
        "percentili": percentili,
        "asimmetria": asimmetria,
        "somiglianza": somiglianza,
        "frequenza_hz": frequenza,
        "pause": pause,
        "durata_pause_s": durata_pause,
        "righe_scartate": scartate,
        "finestre_valide": len(valide),
        "finestre_escluse": escluse,
        "finestre_attive": len(attive),
        "esito": esito,
    }


def numero(valore, decimali=2):
    return "-" if valore is None else f"{valore:.{decimali}f}"


def main(argv):
    if len(argv) != 1:
        print("Uso: python3 tools/riepilogo_segnale.py <file>", file=sys.stderr)
        return 1
    try:
        with open(argv[0], encoding="utf-8-sig", errors="replace") as file:
            r = riepiloga(file)
    except OSError:
        print("Errore: file illeggibile.", file=sys.stderr)
        return 1
    except ValueError:
        print("Errore: intestazione campione,tempo_ms assente.", file=sys.stderr)
        return 1
    except OverflowError:
        print("Errore: valori fuori scala nel file.", file=sys.stderr)
        return 1
    for p, valore in r["percentili"].items():
        print(f"Percentile {p} (mV): {numero(valore, 0)}")
    print(f"Asimmetria: {numero(r['asimmetria'])}")
    print(f"Somiglianza: {numero(r['somiglianza'])}")
    print(f"Frequenza reale (Hz): {numero(r['frequenza_hz'])}")
    print(f"Pause: {r['pause']}, durata totale (s): {numero(r['durata_pause_s'])}")
    print(f"Righe scartate: {r['righe_scartate']}")
    print(f"Finestre valide: {r['finestre_valide']}, escluse: {r['finestre_escluse']}, "
          f"attive: {r['finestre_attive']}")
    print(f"Esito: {r['esito']}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
