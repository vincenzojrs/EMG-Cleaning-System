"""Test di riepilogo_segnale.py. Tutti i segnali sono sintetici, da un seme fisso."""

import contextlib
import io
import math
import os
import random
import tempfile
import unittest

from riepilogo_segnale import main, riepiloga

HZ = 100
RIPOSO = 1380


def protocollo():
    """1 min fermo, 15 strette di 2 s con 6 s di pausa, 1 min fermo: un bool per campione."""
    stretta = [True] * (2 * HZ) + [False] * (6 * HZ)
    return [False] * (60 * HZ) + stretta * 15 + [False] * (60 * HZ)


def inviluppo(attivo):
    """Rumore rettificato e lisciato, sopra il riposo."""
    caso, liscio, valori = random.Random(1), 0.0, []
    for a in attivo:
        liscio += 0.1 * (abs(caso.gauss(0, 200 if a else 5)) - liscio)
        valori.append(RIPOSO + liscio)
    return valori


def grezzo(attivo):
    """Rumore a media zero attorno al riposo."""
    caso = random.Random(2)
    return [RIPOSO + caso.gauss(0, 120 if a else 5) for a in attivo]


def movimento(attivo):
    """Onde simmetriche e lisce a 1,5 Hz."""
    caso = random.Random(3)
    return [RIPOSO + caso.gauss(0, 3) + (150 * math.sin(2 * math.pi * 1.5 * i / HZ) if a else 0)
            for i, a in enumerate(attivo)]


def logger():
    """Ampiezze dell'hardware: riposo 1390 mV, strette di 2 s a circa +67 mV, inviluppo
    livellato poco (20 ms), rumore ADC di 3 mV, 30 s con ingresso scollegato a 2750 mV.

    Limite noto: con inizio di ogni stretta a secondi esatti, o con tratti piatti più lunghi,
    un livellamento così leggero dà "incerto" (somiglianza bassa).
    """
    caso = random.Random(0)
    attivo = [False] * (60 * HZ)
    for _ in range(15):
        attivo += [True] * (2 * HZ) + [False] * (6 * HZ + caso.randrange(HZ))
    attivo += [False] * (60 * HZ)
    peso = 1 - math.exp(-1 / 20)  # passo di 1 ms
    liscio, valori = 0.0, []
    for a in attivo:
        for _ in range(10):  # EMG a 1000 Hz, raddrizzato, un campione salvato ogni 10
            x = abs(caso.gauss(0, 1)) * 67 / math.sqrt(2 / math.pi) if a else 0.0
            liscio += peso * (x - liscio)
        valori.append(1390 + liscio + caso.gauss(0, 3))
    scollegato = [2750 + caso.gauss(0, 3) for _ in range(30 * HZ)]
    return valori[:30 * HZ] + scollegato + valori[30 * HZ:]


def con_deriva(valori):
    return [v + 100 * i / len(valori) for i, v in enumerate(valori)]


def con_distacco(valori):
    """120 s di elettrodi staccati nel primo minuto fermo."""
    taglio = 30 * HZ
    return valori[:taglio] + [1800] * (120 * HZ) + valori[taglio:]


def riga(campione, tempo_ms, mv):
    return f"{campione},{tempo_ms},{round(mv)}\n"


def csv(valori):
    return ["# EMG sintetico\n", "# frequenza_hz,100\n", "campione,tempo_ms,mV\n"] + [
        riga(i, 6000 + 10 * i, v) for i, v in enumerate(valori)]


def esegui(percorso):
    uscita, errori = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(uscita), contextlib.redirect_stderr(errori):
        codice = main([percorso])
    return codice, uscita.getvalue(), errori.getvalue()


class Esito(unittest.TestCase):
    def verifica(self, genera, atteso):
        with self.subTest("pulito"):
            r = riepiloga(csv(genera(protocollo())))
            self.assertEqual(r["esito"], atteso)
            self.assertEqual(r["finestre_escluse"], 0)
        with self.subTest("deriva"):
            self.assertEqual(riepiloga(csv(con_deriva(genera(protocollo()))))["esito"], atteso)
        with self.subTest("elettrodi staccati"):
            r = riepiloga(csv(con_distacco(genera(protocollo()))))
            self.assertEqual(r["esito"], atteso)
            self.assertEqual(r["finestre_escluse"], 120)
            self.assertEqual(r["finestre_valide"], 240)

    def test_inviluppo(self):
        self.verifica(inviluppo, "inviluppo")

    def test_grezzo(self):
        self.verifica(grezzo, "grezzo")

    def test_onde_simmetriche_e_lisce_sono_incerte(self):
        self.assertEqual(riepiloga(csv(movimento(protocollo())))["esito"], "incerto")

    def test_ampiezze_del_logger(self):
        r = riepiloga(csv(logger()))
        self.assertEqual(r["esito"], "inviluppo")
        self.assertEqual(r["finestre_escluse"], 30)

    def test_solo_riposo(self):
        r = riepiloga(csv(grezzo([False] * (240 * HZ))))
        self.assertEqual(r["esito"], "dati insufficienti")
        self.assertEqual(r["finestre_attive"], 0)

    def test_elettrodi_a_zero_esclusi(self):
        r = riepiloga(csv([0] * (3 * HZ) + [RIPOSO] * (2 * HZ)))
        self.assertEqual((r["finestre_escluse"], r["finestre_valide"]), (3, 2))


class Lettura(unittest.TestCase):
    def test_pausa_salto_evento_e_riga_troncata(self):
        righe = ["# minimo_valido,mV,0\n", "campione,tempo_ms,mV\n"]
        righe += [riga(i, 10 * i, RIPOSO) for i in range(200)]          # 0 .. 1990 ms
        righe += ["# evento,ora_mac,200,1766268000000\n"]               # prima del suo campione
        righe += [riga(i, 490 + 10 * i, RIPOSO) for i in range(200, 400)]  # pausa di 500 ms
        righe += [riga(i, 490 + 10 * i, RIPOSO) for i in range(405, 605)]  # salto di campione, 60 ms
        righe += ["605,6540,13"]                                        # troncata, senza a capo
        r = riepiloga(righe)
        self.assertEqual(r["pause"], 2)
        self.assertAlmostEqual(r["durata_pause_s"], 0.56)
        self.assertEqual(r["righe_scartate"], 1)
        self.assertAlmostEqual(r["frequenza_hz"], 100)
        self.assertEqual(r["finestre_valide"], 6)

    def test_righe_illeggibili_e_tempo_che_torna_indietro(self):
        righe = csv([RIPOSO] * HZ) + ["100,x,1380\n", "101,7010,nan\n"]
        righe += [riga(i, 10 * (i - 100), RIPOSO) for i in range(100, 200)]
        r = riepiloga(righe)
        self.assertEqual(r["righe_scartate"], 2)
        self.assertEqual(r["pause"], 1)
        self.assertEqual(r["finestre_valide"], 2)


class SenzaTratti(unittest.TestCase):
    def test_intestazione_valida_ma_nessuna_finestra(self):
        casi = {"un solo campione": [(0, 0)],
                "tempo fermo": [(i, 500) for i in range(200)],
                "un campione ogni 20 ms": [(i, 20 * i) for i in range(200)]}
        for nome, campioni in casi.items():
            with self.subTest(nome), tempfile.TemporaryDirectory() as cartella:
                percorso = os.path.join(cartella, "prova.CSV")
                with open(percorso, "w", encoding="utf-8") as f:
                    f.write("campione,tempo_ms,mV\n")
                    f.writelines(riga(c, t, RIPOSO) for c, t in campioni)
                codice, uscita, errori = esegui(percorso)
                self.assertEqual((codice, errori), (0, ""))
                self.assertIn("Esito: dati insufficienti", uscita)


class Programma(unittest.TestCase):
    def test_non_rivela_dati_e_non_scrive(self):
        righe = csv(grezzo(protocollo()))
        righe.insert(3, "# evento,ora_mac,0,1766268000000\n")
        with tempfile.TemporaryDirectory() as cartella:
            percorso = os.path.join(cartella, "nome-riservato.CSV")
            with open(percorso, "w", encoding="utf-8") as f:
                f.writelines(righe)
            codice, uscita, errori = esegui(percorso)
            self.assertEqual(os.listdir(cartella), ["nome-riservato.CSV"])
            with open(percorso, encoding="utf-8") as f:
                self.assertEqual(f.readlines(), righe)
        self.assertEqual(codice, 0)
        self.assertIn("Esito: grezzo", uscita)
        for vietato in ["nome-riservato", cartella, "1766268000000", "ora_mac"] + [r.strip() for r in righe[4:]]:
            self.assertNotIn(vietato, uscita + errori)

    def test_errori_senza_contenuto_ne_percorso(self):
        with tempfile.TemporaryDirectory() as cartella:
            senza = os.path.join(cartella, "nome-riservato.CSV")
            with open(senza, "w", encoding="utf-8") as f:
                f.write("0,6000,1234\n1,6010,1235\n")
            for percorso in (senza, os.path.join(cartella, "nome-assente.CSV"), cartella):
                codice, uscita, errori = esegui(percorso)
                self.assertEqual(codice, 1)
                self.assertEqual(uscita, "")
                self.assertTrue(errori)
                for vietato in ("nome-", cartella, "1234", "Traceback"):
                    self.assertNotIn(vietato, errori)

    def test_tempo_enorme_senza_traceback(self):
        with tempfile.TemporaryDirectory() as cartella:
            percorso = os.path.join(cartella, "nome-riservato.CSV")
            with open(percorso, "w", encoding="utf-8") as f:
                f.write("campione,tempo_ms,mV\n0,0,1234\n1,1" + "0" * 400 + ",1234\n")
            codice, uscita, errori = esegui(percorso)
        self.assertEqual((codice, uscita), (1, ""))
        self.assertEqual(errori, "Errore: valori fuori scala nel file.\n")


if __name__ == "__main__":
    unittest.main()
