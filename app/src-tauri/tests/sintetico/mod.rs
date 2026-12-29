// Generatore di file del logger v2: solo dati sintetici, a seme fisso.
#![allow(dead_code)] // ogni test e l'esempio ne usano una parte

use std::ops::Range;

/// Valore del campione: dipende solo da seme e indice, così un blocco riscritto è identico.
pub fn mv(seme: u64, i: u32) -> i16 {
    let mut x = (seme << 32 | u64::from(i)).wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    // Riposo attorno a 1380 mV, con uno scatto di 1 s ogni 20 s.
    let scatto = if i % 2000 < 100 { (x >> 8) % 300 } else { 0 };
    1377 + (x % 7) as i16 + scatto as i16
}

/// 10 ms per campione, il primo circa 6 s dopo l'accensione.
pub fn tempo(i: u32) -> u32 {
    6000 + 10 * i
}

pub fn intestazione(avvio: u32, causa: u32) -> String {
    format!(
        "# EMG massetere - logger notturno\n\
         # frequenza_hz,100\n\
         # ingresso,D34 (mV al nodo della rete; riposo ~1380 mV)\n\
         # righe '# evento,tipo,campione,valore': marcatore, ora_mac (epoch ms), wifi_spento, persi, avvio (causa reset), segnale_perso, segnale_ok (mV)\n\
         campione,tempo_ms,mV\n\
         # evento,avvio,{avvio},{causa}\n"
    )
}

pub fn evento(tipo: &str, campione: u32, valore: i64) -> String {
    format!("# evento,{tipo},{campione},{valore}\n")
}

pub fn riga(i: u32, mv: i16) -> String {
    format!("{i},{},{mv}\n", tempo(i))
}

pub fn righe(seme: u64, campioni: Range<u32>) -> String {
    campioni.map(|i| riga(i, mv(seme, i))).collect()
}

/// Un file come lo apre il logger: intestazione, `avvio` e i campioni.
pub fn file(seme: u64, causa: u32, campioni: Range<u32>) -> String {
    intestazione(campioni.start, causa) + &righe(seme, campioni)
}

/// Errore di scrittura al campione `guasto`: il primo file si ferma con la riga a metà, il
/// secondo riparte dall'inizio del blocco fallito (al massimo 2048 byte).
pub fn guasto(seme: u64, causa: u32, campioni: Range<u32>, guasto: u32) -> (String, String) {
    let (mut blocco, mut byte) = (campioni.start, 0);
    for i in campioni.start..=guasto {
        byte += riga(i, mv(seme, i)).len();
        if byte > 2048 {
            (blocco, byte) = (i, riga(i, mv(seme, i)).len());
        }
    }
    let mut primo = file(seme, causa, campioni.start..guasto);
    primo += &riga(guasto, mv(seme, guasto))[..5];
    (primo, file(seme, causa, blocco..campioni.end))
}
