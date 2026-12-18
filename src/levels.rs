use crate::boss::{BossKind, BossSpec};
use crate::entities::EnemyKind;
use crate::sectors::{sector_of, ENDLESS_SECTOR};

/// Livelli della campagna. Oltre questo valore si continua in modalita'
/// Endless / Escalation: il generatore funziona per qualsiasi numero di livello.
pub const LEVEL_COUNT: u32 = 50;

/// Un boss ogni `BOSS_INTERVAL` livelli (5, 10, 15, ...). Quelli di fine settore
/// (10, 20, ...) sono "maggiori".
pub const BOSS_INTERVAL: u32 = 5;

// ---------------------------------------------------------------------------
// Stile del livello (varia il ritmo da un livello all'altro)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LevelStyle {
    /// Mix bilanciato.
    Balanced,
    /// Molti nemici, tanti sciami.
    Swarm,
    /// Meno nemici ma piu' veloci e mirati (intercettori, kamikaze).
    Rush,
    /// Incrociatori e scorte, fuoco piu' fitto.
    Siege,
}

impl LevelStyle {
    pub fn label(self) -> &'static str {
        match self {
            LevelStyle::Balanced => "EQUILIBRATO",
            LevelStyle::Swarm => "SCIAMI",
            LevelStyle::Rush => "ASSALTO",
            LevelStyle::Siege => "ASSEDIO",
        }
    }
}

/// Pesi degli stili [Balanced, Swarm, Rush, Siege] per settore.
fn style_weights(sector: usize) -> [u32; 4] {
    match sector {
        0 => [6, 2, 1, 1],
        1 => [3, 5, 2, 1],
        2 => [3, 1, 4, 3],
        3 => [2, 2, 4, 2],
        4 => [1, 2, 3, 4],
        _ => [2, 2, 2, 2],
    }
}

/// Stile del livello `number`: deterministico, diverso da quello del livello precedente.
pub fn style_of(number: u32) -> LevelStyle {
    const STYLES: [LevelStyle; 4] = [
        LevelStyle::Balanced,
        LevelStyle::Swarm,
        LevelStyle::Rush,
        LevelStyle::Siege,
    ];
    let mut prev = LevelStyle::Balanced;
    for n in 3..=number {
        let mut rng = Lcg::new(u64::from(n) * 104_729);
        let weights = style_weights(sector_of(n));
        let total: u32 = STYLES
            .iter()
            .zip(weights)
            .filter(|(s, _)| **s != prev)
            .map(|(_, w)| w)
            .sum();
        let mut roll = rng.below(total);
        let mut chosen = LevelStyle::Balanced;
        for (style, weight) in STYLES.iter().zip(weights) {
            if *style == prev {
                continue;
            }
            if roll < weight {
                chosen = *style;
                break;
            }
            roll -= weight;
        }
        prev = chosen;
    }
    prev
}

// ---------------------------------------------------------------------------
// Difficolta'
// ---------------------------------------------------------------------------

/// Parametri di difficolta' che crescono ad ogni livello con una curva morbida
/// (saturazione esponenziale), con tetto massimo per mantenere i livelli superabili.
#[derive(Clone, Copy)]
pub struct Difficulty {
    /// Moltiplicatore della velocita' di movimento dei nemici.
    pub speed_mul: f32,
    /// Moltiplicatore della frequenza di fuoco.
    pub fire_rate_mul: f32,
    /// Moltiplicatore della velocita' dei proiettili nemici.
    pub bullet_speed_mul: f32,
    /// 0..=4: complessita' dei pattern di fuoco (ventagli piu' larghi, nova...).
    pub pattern_tier: u32,
}

impl Difficulty {
    pub fn pattern_tier(number: u32) -> u32 {
        match number {
            0..=5 => 0,
            6..=13 => 1,
            14..=24 => 2,
            25..=39 => 3,
            _ => 4,
        }
    }

    pub fn for_level(number: u32, style: LevelStyle) -> Self {
        let d = (number.max(1) - 1) as f32;
        let soft = |scale: f32| 1.0 - (-d / scale).exp();
        let extra = number.saturating_sub(LEVEL_COUNT) as f32;

        let mut speed = 1.0 + 0.75 * soft(36.0) + 0.003 * extra;
        let mut fire = 1.0 + 1.15 * soft(38.0) + 0.004 * extra;
        let bullet = 1.0 + 0.30 * soft(38.0) + 0.0015 * extra;
        match style {
            LevelStyle::Rush => {
                speed *= 1.1;
                fire *= 1.1;
            }
            LevelStyle::Siege => fire *= 1.15,
            LevelStyle::Swarm => speed *= 0.97,
            LevelStyle::Balanced => {}
        }
        Self {
            speed_mul: speed.min(2.15),
            fire_rate_mul: fire.min(2.7),
            bullet_speed_mul: bullet.min(1.45),
            pattern_tier: Self::pattern_tier(number),
        }
    }
}

// ---------------------------------------------------------------------------
// Struttura del livello
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct SpawnEvent {
    pub time: f32,
    pub kind: EnemyKind,
    /// Posizione orizzontale come frazione della larghezza (0.0 - 1.0).
    pub x_frac: f32,
}

pub struct LevelConfig {
    pub waves: usize,
    pub diff: Difficulty,
    pub style: LevelStyle,
    pub boss: Option<BossSpec>,
    pub events: Vec<SpawnEvent>,
}

pub fn threat_fraction(number: u32) -> f32 {
    (number as f32 / LEVEL_COUNT as f32).clamp(0.0, 1.0)
}

pub fn threat_label(number: u32) -> &'static str {
    if number > LEVEL_COUNT {
        return "ESCALATION";
    }
    match threat_fraction(number) {
        f if f < 0.2 => "BASSA",
        f if f < 0.4 => "MEDIA",
        f if f < 0.6 => "ALTA",
        f if f < 0.8 => "ESTREMA",
        _ => "INFERNALE",
    }
}

pub fn level_note(number: u32) -> Option<&'static str> {
    match number {
        2 => Some("NUOVO NEMICO: CACCIA ZIG-ZAG"),
        3 => Some("NUOVO NEMICO: KAMIKAZE"),
        4 => Some("NUOVO NEMICO: INCROCIATORE CORAZZATO"),
        5 => Some("ATTACCHI A TENAGLIA DAI LATI"),
        6 => Some("I CACCIA ORA SPARANO - NUOVI SCIAMI"),
        8 => Some("NUOVO NEMICO: INTERCETTORE VELOCE"),
        9 => Some("INCROCIATORI CON SCORTA"),
        11 => Some("NUOVO NEMICO: AVANGUARDIA D'ASSALTO"),
        14 => Some("FUOCO NEMICO PIU' FITTO"),
        16 => Some("NUOVO NEMICO: ARTIGLIERIA PESANTE"),
        25 => Some("FUOCO NEMICO A RAFFICA RADIALE"),
        40 => Some("TEMPESTA DI PROIETTILI"),
        51 => Some("ESCALATION: LA MINACCIA NON SI FERMA"),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Generatore pseudo-casuale deterministico
// ---------------------------------------------------------------------------

struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next_u32(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as u32
    }

    fn below(&mut self, n: u32) -> u32 {
        self.next_u32() % n.max(1)
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (self.next_u32() as f32 / 2_147_483_648.0) * (hi - lo)
    }

    fn chance(&mut self, p: f32) -> bool {
        self.range(0.0, 1.0) < p
    }
}

fn ping_pong(v: f32) -> f32 {
    let p = v.rem_euclid(2.0);
    if p > 1.0 {
        2.0 - p
    } else {
        p
    }
}

fn threat_cost(kind: EnemyKind) -> f32 {
    match kind {
        EnemyKind::Drone => 1.0,
        EnemyKind::Zigzag => 2.0,
        EnemyKind::Kamikaze => 1.8,
        EnemyKind::Raider => 1.6,
        EnemyKind::Cruiser => 5.0,
        EnemyKind::Vanguard => 3.2,
        EnemyKind::Artillery => 6.0,
    }
}

// ---------------------------------------------------------------------------
// Ondate
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum WaveType {
    Drones,
    Zigzags,
    Strike,
    Cruisers,
    Pincer,
    Swarm,
    Raid,
    Escort,
    Vanguards,
    Artillery,
}

const ALL_WAVES: [WaveType; 10] = [
    WaveType::Drones,
    WaveType::Zigzags,
    WaveType::Strike,
    WaveType::Cruisers,
    WaveType::Pincer,
    WaveType::Swarm,
    WaveType::Raid,
    WaveType::Escort,
    WaveType::Vanguards,
    WaveType::Artillery,
];

fn unlock_level(w: WaveType) -> u32 {
    match w {
        WaveType::Drones => 1,
        WaveType::Zigzags => 2,
        WaveType::Strike => 3,
        WaveType::Cruisers => 4,
        WaveType::Pincer => 5,
        WaveType::Swarm => 6,
        WaveType::Raid => 8,
        WaveType::Escort => 9,
        WaveType::Vanguards => 11,
        WaveType::Artillery => 16,
    }
}

fn wave_weight(w: WaveType, number: u32, sector: usize, style: LevelStyle) -> f32 {
    if number < unlock_level(w) {
        return 0.0;
    }
    let n = number as f32;
    let base = match w {
        WaveType::Drones => (36.0 - 1.1 * n).max(4.0),
        WaveType::Zigzags => (22.0 - 0.35 * n).max(8.0),
        WaveType::Strike => 14.0,
        WaveType::Cruisers => (8.0 + 0.25 * n).min(20.0),
        WaveType::Pincer => 12.0,
        WaveType::Swarm => 12.0,
        WaveType::Raid => 13.0,
        WaveType::Escort => (10.0 + 0.25 * n).min(22.0),
        WaveType::Vanguards => (14.0 + 0.25 * n).min(24.0),
        WaveType::Artillery => (10.0 + 0.3 * n).min(22.0),
    };
    use WaveType::*;
    let by_sector = match (sector, w) {
        (0, Drones | Zigzags) => 1.3,
        (1, Swarm) => 2.2,
        (1, Pincer) => 1.6,
        (1, Strike) => 1.4,
        (2, Escort | Vanguards) => 2.0,
        (2, Raid) => 1.8,
        (2, Cruisers) => 1.5,
        (3, Strike | Vanguards | Artillery) => 1.8,
        (3, Raid) => 1.5,
        (3, Swarm) => 1.3,
        (4, Escort | Strike | Raid | Cruisers | Artillery) => 1.6,
        (s, Escort | Strike | Raid | Cruisers | Swarm | Vanguards | Artillery)
            if s >= ENDLESS_SECTOR =>
        {
            1.4
        }
        _ => 1.0,
    };
    let by_style = match (style, w) {
        (LevelStyle::Swarm, Swarm) => 3.0,
        (LevelStyle::Swarm, Pincer) => 2.0,
        (LevelStyle::Rush, Raid | Vanguards) => 2.8,
        (LevelStyle::Rush, Strike) => 2.5,
        (LevelStyle::Siege, Escort | Artillery) => 2.8,
        (LevelStyle::Siege, Cruisers) => 2.0,
        _ => 1.0,
    };
    base * by_sector * by_style
}

fn pick_wave(
    number: u32,
    sector: usize,
    style: LevelStyle,
    previous: Option<WaveType>,
    rng: &mut Lcg,
) -> WaveType {
    let weight = |w: WaveType| wave_weight(w, number, sector, style);
    let usable = |w: WaveType| Some(w) != previous;
    let mut total: f32 = ALL_WAVES.iter().filter(|w| usable(**w)).map(|w| weight(*w)).sum();
    let skip_previous = total > 0.0;
    if !skip_previous {
        total = ALL_WAVES.iter().map(|w| weight(*w)).sum();
    }
    let mut roll = rng.range(0.0, total);
    for w in ALL_WAVES {
        if skip_previous && !usable(w) {
            continue;
        }
        let wt = weight(w);
        if roll < wt {
            return w;
        }
        roll -= wt;
    }
    WaveType::Drones
}

struct Built {
    spawns: Vec<(f32, EnemyKind, f32)>,
    duration: f32,
    used: f32,
}

impl Built {
    fn new(spawns: Vec<(f32, EnemyKind, f32)>) -> Self {
        let duration = spawns.iter().map(|s| s.0).fold(0.0, f32::max);
        let used = spawns.iter().map(|s| threat_cost(s.1)).sum();
        Self {
            spawns,
            duration,
            used,
        }
    }
}

fn build_line(kind: EnemyKind, avail: f32, max: u32, interval: f32, rng: &mut Lcg) -> Built {
    let count = ((avail / threat_cost(kind)).floor() as u32).clamp(1, max);
    let formation = rng.below(3);
    let x0 = rng.range(0.15, 0.85);
    let dir = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let spawns = (0..count)
        .map(|i| {
            let fi = i as f32;
            match formation {
                0 => (fi * interval, kind, x0),
                1 => (fi * interval, kind, 0.08 + 0.84 * ping_pong(x0 + dir * 0.09 * fi)),
                _ => (fi * 0.08, kind, 0.08 + 0.84 * (fi + 0.5) / count as f32),
            }
        })
        .collect();
    Built::new(spawns)
}

fn build_wave(wt: WaveType, avail: f32, number: u32, d: f32, rng: &mut Lcg) -> Built {
    let fast = (1.0 - 0.009 * d).max(0.55);
    match wt {
        WaveType::Drones => build_line(EnemyKind::Drone, avail, 16, (1.15 * fast).max(0.45), rng),
        WaveType::Zigzags => {
            let max = (3 + number / 2).min(11);
            let interval = (1.55 * fast).max(0.65);
            build_line(EnemyKind::Zigzag, avail, max, interval, rng)
        }
        WaveType::Cruisers => {
            let max = (1 + number / 7).min(6);
            build_line(EnemyKind::Cruiser, avail, max, (2.8 * fast).max(1.4), rng)
        }
        WaveType::Vanguards => {
            build_line(EnemyKind::Vanguard, avail, 7, (1.1 * fast).max(0.55), rng)
        }
        WaveType::Artillery => {
            let max = (1 + number / 10).min(4);
            build_line(EnemyKind::Artillery, avail, max, (2.4 * fast).max(1.2), rng)
        }
        WaveType::Strike => {
            let max = (2 + number / 5).min(9);
            let count = ((avail / threat_cost(EnemyKind::Kamikaze)).floor() as u32).clamp(1, max);
            Built::new(
                (0..count)
                    .map(|i| {
                        let fi = i as f32;
                        (
                            fi * 0.12,
                            EnemyKind::Kamikaze,
                            0.08 + 0.84 * (fi + 0.5) / count as f32,
                        )
                    })
                    .collect(),
            )
        }
        WaveType::Pincer => {
            let kind = if number >= 14 {
                EnemyKind::Zigzag
            } else {
                EnemyKind::Drone
            };
            let count = ((avail / threat_cost(kind)).floor() as u32).clamp(4, 14);
            Built::new(
                (0..count)
                    .map(|i| {
                        let k = (i / 2) as f32;
                        let x = if i % 2 == 0 {
                            0.07 + 0.05 * k
                        } else {
                            0.93 - 0.05 * k
                        };
                        (k * 0.65, kind, x)
                    })
                    .collect(),
            )
        }
        WaveType::Swarm => {
            let (kind, max) = if number >= 14 {
                (EnemyKind::Zigzag, 10)
            } else {
                (EnemyKind::Drone, 16)
            };
            let count = ((avail / threat_cost(kind)).floor() as u32).clamp(5, max);
            let x0 = rng.range(0.25, 0.75);
            Built::new(
                (0..count)
                    .map(|i| {
                        let fi = i as f32;
                        (
                            fi * 0.2,
                            kind,
                            (x0 + (fi * 0.9).sin() * 0.16).clamp(0.06, 0.94),
                        )
                    })
                    .collect(),
            )
        }
        WaveType::Raid => {
            let max = (3 + number / 5).min(10);
            let count = ((avail / threat_cost(EnemyKind::Raider)).floor() as u32).clamp(2, max);
            let interval = (0.75 * fast).max(0.42);
            Built::new(
                (0..count)
                    .map(|i| {
                        let x = if i % 2 == 0 { 0.03 } else { 0.97 };
                        (i as f32 * interval, EnemyKind::Raider, x)
                    })
                    .collect(),
            )
        }
        WaveType::Escort => {
            let cruiser_cost = threat_cost(EnemyKind::Cruiser);
            let escort_kind = if number >= 12 {
                EnemyKind::Zigzag
            } else {
                EnemyKind::Drone
            };
            let escort_cost = threat_cost(escort_kind);
            let n_c = ((avail * 0.55 / cruiser_cost).floor() as u32).clamp(1, 3);
            let escorts = (((avail - n_c as f32 * cruiser_cost).max(0.0) / escort_cost).floor()
                as u32)
                .clamp(2, 8);
            let positions: Vec<f32> = match n_c {
                1 => vec![rng.range(0.3, 0.7)],
                2 => vec![0.3, 0.7],
                _ => vec![0.2, 0.5, 0.8],
            };
            let mut spawns: Vec<(f32, EnemyKind, f32)> =
                positions.iter().map(|&x| (0.0, EnemyKind::Cruiser, x)).collect();
            for j in 0..escorts {
                let c = (j % n_c) as usize;
                let side = if (j / n_c) % 2 == 0 { -1.0 } else { 1.0 };
                let ring = (j / (2 * n_c)) as f32;
                let x = (positions[c] + side * (0.11 + 0.06 * ring)).clamp(0.05, 0.95);
                spawns.push((0.65 + 0.25 * (j / n_c) as f32, escort_kind, x));
            }
            Built::new(spawns)
        }
    }
}

// ---------------------------------------------------------------------------
// Boss e budget
// ---------------------------------------------------------------------------

fn boss_for_level(number: u32) -> Option<BossSpec> {
    if number % BOSS_INTERVAL != 0 {
        return None;
    }
    let idx = number / BOSS_INTERVAL - 1;
    let kind = match idx % 3 {
        0 => BossKind::Dreadnought,
        1 => BossKind::Mothership,
        _ => BossKind::Interceptor,
    };
    Some(BossSpec {
        kind,
        tier: idx,
        major: number % (2 * BOSS_INTERVAL) == 0,
    })
}

/// Budget di minaccia totale del livello: ampliato per dare ai livelli una durata
/// piu' corposa e appagante (circa 45-75 secondi a livello).
pub fn level_budget(number: u32) -> f32 {
    let n = number.max(1) as f32;
    let endless = number.saturating_sub(LEVEL_COUNT) as f32;
    36.0 + 8.5 * n.powf(0.85) + 0.8 * endless
}

pub fn build_level(number: u32) -> LevelConfig {
    let number = number.max(1);
    let d = (number - 1) as f32;
    let sector = sector_of(number);
    let style = style_of(number);
    let mut rng = Lcg::new(u64::from(number) * 7919);

    let boss = boss_for_level(number);
    let (waves, mut budget) = if boss.is_some() {
        (6 + (number / 7) as usize, level_budget(number) * 0.72)
    } else {
        ((6 + (number / 4) as usize).min(16), level_budget(number))
    };
    budget *= match style {
        LevelStyle::Swarm => 1.10,
        LevelStyle::Rush => 0.88,
        _ => 1.0,
    };
    let wave_budget = budget / waves as f32;
    let gap = (5.4 - 0.03 * d).max(2.4)
        * match style {
            LevelStyle::Rush => 0.88,
            LevelStyle::Siege => 1.12,
            _ => 1.0,
        };

    let forced = match number {
        2 => Some(WaveType::Zigzags),
        3 => Some(WaveType::Strike),
        4 => Some(WaveType::Cruisers),
        5 => Some(WaveType::Pincer),
        6 => Some(WaveType::Swarm),
        8 => Some(WaveType::Raid),
        9 => Some(WaveType::Escort),
        11 => Some(WaveType::Vanguards),
        16 => Some(WaveType::Artillery),
        _ => None,
    };

    let mut events = Vec::new();
    let mut t = 2.0_f32;
    let mut previous: Option<WaveType> = None;
    let mut carry = 0.0_f32;

    for w in 0..waves {
        let wt = match forced {
            Some(f) if w == 1 => f,
            _ => pick_wave(number, sector, style, previous, &mut rng),
        };
        previous = Some(wt);

        let avail = wave_budget + carry;
        let built = build_wave(wt, avail, number, d, &mut rng);
        carry = (avail - built.used).clamp(-8.0, 24.0);

        for (offset, kind, x_frac) in built.spawns {
            events.push(SpawnEvent {
                time: t + offset,
                kind,
                x_frac,
            });
        }
        // Spazio extra minimo per ondata cosi' il ritmo non e' mai troppo affrettato.
        t += built.duration.max(2.2) + gap;
    }

    events.sort_by(|a, b| a.time.total_cmp(&b.time));

    LevelConfig {
        waves,
        diff: Difficulty::for_level(number, style),
        style,
        boss,
        events,
    }
}
