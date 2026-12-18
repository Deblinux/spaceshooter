//! Progressi salvati su un semplice file di testo: record di punteggio e livello
//! massimo raggiunto (da cui derivano i settori sbloccati).
//!
//! Ogni operazione di I/O e' fallibile in modo "morbido": in caso di errore si
//! ricade su un valore di default o si restituisce l'errore, senza mai andare in panico.

use std::env;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::PathBuf;

const DIR_NAME: &str = "spaceshooter";
/// Stesso nome del vecchio file del solo record: il formato precedente (un
/// singolo numero) viene letto come punteggio.
const FILE_NAME: &str = "highscore.txt";
/// Il file contiene poche righe: ne leggiamo al massimo pochi byte.
const MAX_FILE_BYTES: u64 = 256;
/// Valore massimo accettato per il livello (protegge da file corrotti).
const MAX_LEVEL_SANE: u32 = 9_999;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Progress {
    pub high_score: u32,
    /// Livello massimo raggiunto (0 = mai giocato).
    pub max_level: u32,
}

fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Cartella dati dell'utente (XDG su Linux, APPDATA su Windows), con ripiego
/// sulla cartella corrente se nessuna variabile e' disponibile.
fn data_dir() -> PathBuf {
    if let Some(p) = env_path("XDG_DATA_HOME") {
        return p.join(DIR_NAME);
    }
    if let Some(p) = env_path("HOME") {
        return p.join(".local").join("share").join(DIR_NAME);
    }
    if let Some(p) = env_path("APPDATA") {
        return p.join(DIR_NAME);
    }
    PathBuf::from(".")
}

fn file_path() -> PathBuf {
    data_dir().join(FILE_NAME)
}

fn checksum(score: u32, max_level: u32) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ 0x517c_c1b7_2722_0a95;
    for b in score.to_le_bytes().iter().chain(max_level.to_le_bytes().iter()) {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn parse(text: &str) -> Progress {
    let mut p = Progress::default();
    let mut sig: Option<u64> = None;
    let mut legacy_score = false;

    for line in text.lines() {
        let line = line.trim();
        if let Some((key, value)) = line.split_once('=') {
            match key.trim() {
                "score" => {
                    if let Ok(n) = value.trim().parse::<u32>() {
                        p.high_score = n;
                    }
                }
                "max_level" => {
                    if let Ok(n) = value.trim().parse::<u32>() {
                        p.max_level = n.min(MAX_LEVEL_SANE);
                    }
                }
                "sig" => {
                    sig = u64::from_str_radix(value.trim(), 16).ok();
                }
                _ => {}
            }
        } else if let Ok(n) = line.parse::<u32>() {
            // formato storico: solo il record
            p.high_score = n;
            legacy_score = true;
        }
    }

    if sig == Some(checksum(p.high_score, p.max_level)) {
        p
    } else if legacy_score {
        Progress {
            high_score: p.high_score,
            max_level: 0,
        }
    } else {
        Progress::default()
    }
}

fn read_text() -> Option<String> {
    let mut text = String::new();
    File::open(file_path())
        .ok()?
        .take(MAX_FILE_BYTES)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// Legge i progressi salvati; valori di default se il file manca o e' illeggibile/corrotto.
pub fn load() -> Progress {
    read_text().map(|t| parse(&t)).unwrap_or_default()
}

/// Salva i progressi in modo atomico (file temporaneo + rinomina).
pub fn save(progress: &Progress) -> io::Result<()> {
    let path = file_path();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let sig = checksum(progress.high_score, progress.max_level);
    fs::write(
        &tmp,
        format!(
            "score={}\nmax_level={}\nsig={sig:016x}\n",
            progress.high_score, progress.max_level
        ),
    )?;
    fs::rename(&tmp, &path)
}
