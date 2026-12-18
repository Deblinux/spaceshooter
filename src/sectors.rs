//! Settori della campagna: nome, dotazione iniziale e bonus.
//!
//! I 50 livelli sono divisi in 5 settori da 10; oltre il 50 inizia la modalita'
//! Endless / Escalation, trattata come un sesto settore senza fine.

use crate::levels::LEVEL_COUNT;

pub const LEVELS_PER_SECTOR: u32 = 10;
/// Indice del "settore" Endless / Escalation (oltre l'ultimo livello della campagna).
pub const ENDLESS_SECTOR: usize = 5;

/// Dotazione con cui si parte da un settore.
#[derive(Clone, Copy)]
pub struct Loadout {
    pub weapon: u8,
    pub shield: u32,
    pub bombs: u32,
}

pub struct Sector {
    pub name: &'static str,
    pub tagline: &'static str,
    pub loadout: Loadout,
}

pub const SECTORS: [Sector; 6] = [
    Sector {
        name: "ORBITE INTERNE",
        tagline: "Pattuglie leggere e primi scontri",
        loadout: Loadout { weapon: 1, shield: 0, bombs: 1 },
    },
    Sector {
        name: "FASCIA DEGLI ASTEROIDI E NEBULOSE",
        tagline: "Sciami e imboscate tra le rocce",
        loadout: Loadout { weapon: 2, shield: 1, bombs: 1 },
    },
    Sector {
        name: "ROTTA GALATTICA",
        tagline: "Convogli scortati e intercettori",
        loadout: Loadout { weapon: 3, shield: 1, bombs: 2 },
    },
    Sector {
        name: "SPAZIO PROFONDO",
        tagline: "Buio, velocita' e attacchi kamikaze",
        loadout: Loadout { weapon: 3, shield: 2, bombs: 2 },
    },
    Sector {
        name: "NUCLEO OSTILE",
        tagline: "Il cuore della flotta nemica",
        loadout: Loadout { weapon: 4, shield: 3, bombs: 3 },
    },
    Sector {
        name: "OLTRE IL 50: ESCALATION",
        tagline: "Ogni livello e' piu' duro del precedente",
        loadout: Loadout { weapon: 4, shield: 3, bombs: 3 },
    },
];

/// Settore (0-based) a cui appartiene un livello; oltre il 50 e' `ENDLESS_SECTOR`.
pub fn sector_of(level: u32) -> usize {
    (((level.max(1) - 1) / LEVELS_PER_SECTOR) as usize).min(ENDLESS_SECTOR)
}

/// Primo livello del settore.
pub fn first_level(sector: usize) -> u32 {
    sector.min(ENDLESS_SECTOR) as u32 * LEVELS_PER_SECTOR + 1
}

/// Numero di livello all'interno del settore (1..=10; in Escalation parte da 1 dopo il 50).
pub fn level_in_sector(level: u32) -> u32 {
    (level.max(1) - 1) % LEVELS_PER_SECTOR + 1
}

/// Quanti settori sono sbloccati avendo raggiunto `max_level`.
/// Raggiungere il primo livello di un settore lo sblocca.
pub fn unlocked_sectors(max_level: u32) -> usize {
    sector_of(max_level.max(1)) + 1
}

/// Bonus di punteggio dei settori avanzati (compensa la maggiore difficolta').
pub fn score_multiplier(level: u32) -> f32 {
    let sector = sector_of(level);
    let endless = level.saturating_sub(LEVEL_COUNT) as f32;
    1.0 + 0.08 * sector as f32 + 0.01 * endless.min(40.0)
}

/// Moltiplicatore della probabilita' di drop dei power-up nei settori avanzati.
pub fn drop_multiplier(level: u32) -> f32 {
    1.0 + 0.1 * sector_of(level) as f32
}
