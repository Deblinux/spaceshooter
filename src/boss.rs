//! Boss multi-fase con nucleo centrale/punto debole: Dreadnought, Mothership e Interceptor.

use macroquad::prelude::*;

use crate::entities::{circles_overlap, flash_color, Bullet, EnemyKind, FLASH_TIME};
use crate::patterns::{
    aimed_burst, angle_to, ring, spread, tick, Shot, SpiralEmitter, BULLET_LIME, BULLET_MAGENTA,
    BULLET_ORANGE,
};

const TURRET_RADIUS: f32 = 20.0;
const CORE_RADIUS: f32 = 16.0;
const LASER_CHARGE: f32 = 0.9;
const LASER_ACTIVE: f32 = 0.55;
const LASER_HALF_WIDTH: f32 = 16.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BossKind {
    /// Corazzata con due torrette laterali distruttibili e nucleo centrale.
    Dreadnought,
    /// Nave madre che rilascia droni e caccia con nucleo centrale pulsante.
    Mothership,
    /// Caccia velocissimo con scatti laterali, laser e nucleo esposto a fasi.
    Interceptor,
}

impl BossKind {
    pub fn name(self) -> &'static str {
        match self {
            BossKind::Dreadnought => "DREADNOUGHT",
            BossKind::Mothership => "MOTHERSHIP",
            BossKind::Interceptor => "INTERCEPTOR",
        }
    }
}

#[derive(Clone, Copy)]
pub struct BossSpec {
    pub kind: BossKind,
    pub tier: u32,
    pub major: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BossHit {
    Hull,
    Core,
    Turret,
    Shield,
}

#[derive(Default)]
pub struct BossOutput {
    pub bullets: Vec<Bullet>,
    pub spawns: Vec<(EnemyKind, Vec2)>,
    pub blasts: Vec<Vec2>,
    pub phase_changed: bool,
}

struct Turret {
    offset: Vec2,
    hp: i32,
    flash: f32,
    timer: f32,
}

struct Laser {
    x: f32,
    offset: f32,
    charge: f32,
    active: f32,
}

#[derive(Clone, Copy)]
enum Mode {
    Strafe,
    Windup { target_x: f32, left: f32 },
    Dash { target_x: f32 },
    Laser { left: f32 },
}

pub struct Boss {
    pub kind: BossKind,
    pub pos: Vec2,
    tier: u32,
    hull_hp: i32,
    total_max: i32,
    turrets: Vec<Turret>,
    phase: usize,
    flash: f32,
    core_flash: f32,
    shield_flash: f32,
    age: f32,
    sway: f32,
    home_y: f32,
    entering: bool,
    rate: f32,
    bullet_mul: f32,
    t_a: f32,
    t_b: f32,
    flip: bool,
    spiral: SpiralEmitter,
    mode: Mode,
    act_timer: f32,
    next_laser: bool,
    lasers: Vec<Laser>,
}

fn circle_rect_overlap(center: Vec2, half: Vec2, c: Vec2, r: f32) -> bool {
    let d = (c - center).abs() - half;
    let dx = d.x.max(0.0);
    let dy = d.y.max(0.0);
    dx * dx + dy * dy <= r * r
}

fn pick_dash_x(current: f32, width: f32) -> f32 {
    let lo = 70.0;
    let hi = (width - 70.0).max(lo + 1.0);
    for _ in 0..8 {
        let x = rand::gen_range(lo, hi);
        if (x - current).abs() > 220.0 {
            return x;
        }
    }
    if current < width * 0.5 {
        hi
    } else {
        lo
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a.clamp(0.0, 1.0))
}

fn scale_rgb(c: Color, k: f32) -> Color {
    Color::new(
        (c.r * k).clamp(0.0, 1.0),
        (c.g * k).clamp(0.0, 1.0),
        (c.b * k).clamp(0.0, 1.0),
        c.a,
    )
}

impl Boss {
    pub fn new(spec: BossSpec) -> Self {
        let (base_hp, home_y) = match spec.kind {
            BossKind::Dreadnought => (310.0, 130.0),
            BossKind::Mothership => (330.0, 125.0),
            BossKind::Interceptor => (265.0, 110.0),
        };
        let tier = spec.tier as f32;
        let major = if spec.major { 1.18 } else { 1.0 };
        let total = (base_hp * (1.0 + 0.08 * tier).min(2.2) * major) as i32;

        let (hull_hp, turrets) = if spec.kind == BossKind::Dreadnought {
            let turret_hp = total / 6;
            let turrets = [-1.0_f32, 1.0]
                .iter()
                .enumerate()
                .map(|(i, side)| Turret {
                    offset: vec2(side * 135.0, 10.0),
                    hp: turret_hp,
                    flash: 0.0,
                    timer: 1.5 + i as f32 * 0.4,
                })
                .collect();
            (total - 2 * turret_hp, turrets)
        } else {
            (total, Vec::new())
        };
        let total_max = hull_hp + turrets.iter().map(|t: &Turret| t.hp).sum::<i32>();

        let spiral = match spec.kind {
            BossKind::Mothership => SpiralEmitter::new(2, 0.3, 0.22),
            _ => SpiralEmitter::new(3, 0.22, 0.15),
        };

        Self {
            kind: spec.kind,
            pos: vec2(screen_width() * 0.5, -140.0),
            tier: spec.tier,
            hull_hp,
            total_max,
            turrets,
            phase: 0,
            flash: 0.0,
            core_flash: 0.0,
            shield_flash: 0.0,
            age: 0.0,
            sway: 0.0,
            home_y,
            entering: true,
            rate: (1.0 + 0.055 * tier).min(1.65) * if spec.major { 1.05 } else { 1.0 },
            bullet_mul: (1.0 + 0.02 * tier).min(1.28),
            t_a: 2.0,
            t_b: 1.5,
            flip: false,
            spiral,
            mode: Mode::Strafe,
            act_timer: 2.5,
            next_laser: false,
            lasers: Vec::new(),
        }
    }

    pub fn score(&self) -> u32 {
        5000 * (self.tier + 1)
    }

    pub fn is_dead(&self) -> bool {
        self.hull_hp <= 0
    }

    /// Lo scafo e' protetto finche' restano torrette attive.
    pub fn shielded(&self) -> bool {
        self.turrets.iter().any(|t| t.hp > 0)
    }

    /// Posizione relativa del nucleo centrale / punto debole.
    fn core_offset(&self) -> Vec2 {
        match self.kind {
            BossKind::Dreadnought => vec2(0.0, 6.0),
            BossKind::Mothership => vec2(0.0, -14.0),
            BossKind::Interceptor => vec2(0.0, -4.0),
        }
    }

    /// Il nucleo si apre e lampeggia ciclicamente: quando e' esposto infligge danno doppio.
    pub fn core_exposed(&self) -> bool {
        if self.shielded() {
            return false;
        }
        let cycle = (self.age + self.phase as f32 * 1.1) % 4.5;
        cycle < 2.2
    }

    pub fn hp_fraction(&self) -> f32 {
        let turrets: i32 = self.turrets.iter().map(|t| t.hp.max(0)).sum();
        ((self.hull_hp.max(0) + turrets) as f32 / self.total_max as f32).clamp(0.0, 1.0)
    }

    fn phase_for_fraction(&self) -> usize {
        let f = self.hp_fraction();
        if f > 0.6 {
            0
        } else if f > 0.3 {
            1
        } else {
            2
        }
    }

    pub fn label(&self) -> String {
        let mut text = format!("{} - FASE {}/3", self.kind.name(), self.phase + 1);
        if self.shielded() {
            text.push_str(" - SCUDO ATTIVO: DISTRUGGI LE TORRETTE");
        } else if self.core_exposed() {
            text.push_str(" - NUCLEO APERTO (PUNTO DEBOLE)");
        } else {
            text.push_str(" - NUCLEO CHIUSO");
        }
        text
    }

    fn half_size(&self) -> Vec2 {
        match self.kind {
            BossKind::Dreadnought => vec2(100.0, 38.0),
            BossKind::Mothership => vec2(100.0, 38.0),
            BossKind::Interceptor => vec2(32.0, 26.0),
        }
    }

    /// Applica un proiettile del giocatore; `None` se non colpisce nulla.
    pub fn hit_by(&mut self, pos: Vec2, radius: f32, damage: i32) -> Option<BossHit> {
        let boss_pos = self.pos;
        for t in &mut self.turrets {
            if t.hp > 0 && circles_overlap(pos, radius, boss_pos + t.offset, TURRET_RADIUS) {
                t.hp -= damage;
                t.flash = FLASH_TIME;
                return Some(BossHit::Turret);
            }
        }
        if circle_rect_overlap(self.pos, self.half_size(), pos, radius) {
            if self.shielded() {
                self.shield_flash = FLASH_TIME;
                return Some(BossHit::Shield);
            }
            let core_pos = self.pos + self.core_offset();
            if self.core_exposed() && circles_overlap(pos, radius, core_pos, CORE_RADIUS) {
                self.hull_hp -= damage * 2;
                self.core_flash = FLASH_TIME * 1.4;
                self.flash = FLASH_TIME;
                return Some(BossHit::Core);
            }
            self.hull_hp -= damage;
            self.flash = FLASH_TIME;
            return Some(BossHit::Hull);
        }
        None
    }

    /// Danno da bomba EMP.
    pub fn emp(&mut self, damage: i32) {
        let was_shielded = self.shielded();
        for t in &mut self.turrets {
            t.hp -= damage;
            t.flash = FLASH_TIME;
        }
        if was_shielded {
            self.shield_flash = FLASH_TIME;
        } else {
            let mul = if self.core_exposed() { 2 } else { 1 };
            self.hull_hp -= damage * mul;
            self.flash = FLASH_TIME;
            if self.core_exposed() {
                self.core_flash = FLASH_TIME * 1.5;
            }
        }
    }

    pub fn touches(&self, pos: Vec2, radius: f32) -> bool {
        circle_rect_overlap(self.pos, self.half_size(), pos, radius)
            || self
                .turrets
                .iter()
                .any(|t| circles_overlap(pos, radius, self.pos + t.offset, TURRET_RADIUS))
    }

    pub fn laser_hits(&self, pos: Vec2, radius: f32) -> bool {
        self.lasers.iter().any(|l| {
            l.charge <= 0.0
                && pos.y > self.pos.y
                && (pos.x - l.x).abs() <= LASER_HALF_WIDTH + radius * 0.8
        })
    }

    pub fn update(&mut self, dt: f32, target: Vec2, out: &mut BossOutput) {
        self.age += dt;
        self.flash = (self.flash - dt).max(0.0);
        self.core_flash = (self.core_flash - dt).max(0.0);
        self.shield_flash = (self.shield_flash - dt).max(0.0);
        for t in &mut self.turrets {
            t.flash = (t.flash - dt).max(0.0);
        }

        let pos = self.pos;
        for t in self.turrets.iter().filter(|t| t.hp <= 0) {
            out.blasts.push(pos + t.offset);
        }
        self.turrets.retain(|t| t.hp > 0);

        for l in &mut self.lasers {
            if l.charge > 0.0 {
                l.charge -= dt;
            } else {
                l.active -= dt;
            }
        }
        self.lasers.retain(|l| l.active > 0.0);

        let new_phase = self.phase_for_fraction();
        if new_phase > self.phase {
            self.phase = new_phase;
            self.t_a = 1.5;
            self.t_b = 2.0;
            self.flash = FLASH_TIME * 4.0;
            out.phase_changed = true;
        }

        if self.entering {
            self.pos.y += 90.0 * dt;
            if self.pos.y >= self.home_y {
                self.pos.y = self.home_y;
                self.entering = false;
            }
            return;
        }

        match self.kind {
            BossKind::Dreadnought => self.update_dreadnought(dt, target, out),
            BossKind::Mothership => self.update_mothership(dt, target, out),
            BossKind::Interceptor => self.update_interceptor(dt, target, out),
        }
    }

    fn update_dreadnought(&mut self, dt: f32, target: Vec2, out: &mut BossOutput) {
        let bm = self.bullet_mul;
        let w = screen_width();
        let amp = (w * 0.5 - 190.0).max(0.0);
        let speed = 0.45 + 0.18 * self.phase as f32;
        self.sway += speed * dt;
        self.pos.x = w * 0.5 + self.sway.sin() * amp;

        let pos = self.pos;
        let rate = self.rate;

        let turret_shot = Shot::new(240.0 * bm, 6.0, BULLET_ORANGE);
        for t in &mut self.turrets {
            if tick(&mut t.timer, dt, 1.8 / rate) {
                let origin = pos + t.offset;
                spread(&mut out.bullets, origin, angle_to(origin, target), 3, 0.55, turret_shot);
            }
        }

        let origin = pos + vec2(0.0, 30.0);
        let aim = angle_to(origin, target);
        let ring_shot = Shot::new(148.0 * bm, 7.0, BULLET_MAGENTA);
        match self.phase {
            0 => {
                if tick(&mut self.t_a, dt, 4.3 / rate) {
                    ring(&mut out.bullets, origin, 10, self.age, ring_shot);
                }
            }
            1 => {
                if tick(&mut self.t_a, dt, 1.75 / rate) {
                    spread(&mut out.bullets, origin, aim, 5, 0.95, Shot::new(250.0 * bm, 6.0, BULLET_ORANGE));
                }
                if tick(&mut self.t_b, dt, 3.6 / rate) {
                    ring(&mut out.bullets, origin, 12, self.age, ring_shot);
                }
            }
            _ => {
                self.spiral
                    .update(dt, origin, Shot::new(160.0 * bm, 6.0, BULLET_MAGENTA), &mut out.bullets);
                if tick(&mut self.t_a, dt, 2.35 / rate) {
                    spread(&mut out.bullets, origin, aim, 5, 1.15, Shot::new(260.0 * bm, 6.0, BULLET_ORANGE));
                }
            }
        }
    }

    fn update_mothership(&mut self, dt: f32, target: Vec2, out: &mut BossOutput) {
        let bm = self.bullet_mul;
        let w = screen_width();
        let amp = (w * 0.5 - 140.0).max(0.0);
        self.sway += 0.4 * dt;
        self.pos.x = w * 0.5 + self.sway.sin() * amp;
        self.pos.y = self.home_y + (self.age * 1.1).sin() * 10.0;

        let pos = self.pos;
        let rate = self.rate;
        let origin = pos + vec2(0.0, 40.0);
        let left_bay = pos + vec2(-80.0, 30.0);
        let right_bay = pos + vec2(80.0, 30.0);
        let aim = angle_to(origin, target);

        match self.phase {
            0 => {
                if tick(&mut self.t_a, dt, 5.2 / rate) {
                    out.spawns.push((EnemyKind::Drone, left_bay));
                    out.spawns.push((EnemyKind::Drone, right_bay));
                }
                if tick(&mut self.t_b, dt, 2.5 / rate) {
                    aimed_burst(&mut out.bullets, origin, target, 3, 45.0, Shot::new(285.0 * bm, 6.0, BULLET_LIME));
                }
            }
            1 => {
                if tick(&mut self.t_a, dt, 4.4 / rate) {
                    self.flip = !self.flip;
                    let (l, r) = if self.flip {
                        (EnemyKind::Zigzag, EnemyKind::Drone)
                    } else {
                        (EnemyKind::Drone, EnemyKind::Zigzag)
                    };
                    out.spawns.push((l, left_bay));
                    out.spawns.push((r, right_bay));
                }
                if tick(&mut self.t_b, dt, 2.0 / rate) {
                    spread(&mut out.bullets, origin, aim, 5, 0.95, Shot::new(235.0 * bm, 6.0, BULLET_ORANGE));
                }
            }
            _ => {
                if tick(&mut self.t_a, dt, 3.8 / rate) {
                    out.spawns.push((EnemyKind::Drone, left_bay));
                    out.spawns.push((EnemyKind::Drone, right_bay));
                }
                if tick(&mut self.t_b, dt, 3.2 / rate) {
                    ring(&mut out.bullets, origin, 14, self.age, Shot::new(148.0 * bm, 7.0, BULLET_MAGENTA));
                }
                self.spiral
                    .update(dt, origin, Shot::new(148.0 * bm, 6.0, BULLET_LIME), &mut out.bullets);
            }
        }
    }

    fn update_interceptor(&mut self, dt: f32, target: Vec2, out: &mut BossOutput) {
        let bm = self.bullet_mul;
        let w = screen_width();
        let rate = self.rate;
        let phase = self.phase;
        let x_min = 70.0;
        let x_max = (w - 70.0).max(x_min);
        let special_gap = [3.4, 2.8, 2.3][phase.min(2)] / rate;

        match self.mode {
            Mode::Strafe => {
                let goal = (target.x + (self.age * 1.7).sin() * 90.0).clamp(x_min, x_max);
                let max_step = (225.0 + 45.0 * phase as f32) * dt;
                self.pos.x += (goal - self.pos.x).clamp(-max_step, max_step);
                self.pos.y = self.home_y + (self.age * 2.3).sin() * 14.0;

                let origin = self.pos + vec2(0.0, 24.0);
                let interval = [1.65, 1.4, 1.15][phase.min(2)] / rate;
                if tick(&mut self.t_a, dt, interval) {
                    aimed_burst(&mut out.bullets, origin, target, 3, 52.0, Shot::new(290.0 * bm, 6.0, BULLET_MAGENTA));
                }

                self.act_timer -= dt;
                if self.act_timer <= 0.0 {
                    if self.next_laser {
                        self.start_laser();
                    } else {
                        self.mode = Mode::Windup {
                            target_x: pick_dash_x(self.pos.x, w),
                            left: 0.55,
                        };
                    }
                }
            }
            Mode::Windup { target_x, left } => {
                let left = left - dt;
                self.mode = if left <= 0.0 {
                    Mode::Dash { target_x }
                } else {
                    Mode::Windup { target_x, left }
                };
            }
            Mode::Dash { target_x } => {
                let dx = target_x - self.pos.x;
                let step = 1100.0 * dt;
                if dx.abs() <= step {
                    self.pos.x = target_x;
                    let origin = self.pos + vec2(0.0, 24.0);
                    let count = 5 + 2 * phase.min(2);
                    spread(
                        &mut out.bullets,
                        origin,
                        angle_to(origin, target),
                        count,
                        0.95,
                        Shot::new(260.0 * bm, 6.0, BULLET_ORANGE),
                    );
                    self.mode = Mode::Strafe;
                    self.act_timer = special_gap;
                    self.next_laser = phase >= 1;
                } else {
                    self.pos.x += dx.signum() * step;
                }
            }
            Mode::Laser { left } => {
                if self.lasers.iter().any(|l| l.charge > 0.0) {
                    let goal = target.x.clamp(x_min, x_max);
                    let max_step = 290.0 * dt;
                    self.pos.x += (goal - self.pos.x).clamp(-max_step, max_step);
                    let x = self.pos.x;
                    for l in &mut self.lasers {
                        if l.charge > 0.0 {
                            l.x = x + l.offset;
                        }
                    }
                }
                let left = left - dt;
                if left <= 0.0 {
                    self.mode = Mode::Strafe;
                    self.act_timer = special_gap;
                    self.next_laser = false;
                } else {
                    self.mode = Mode::Laser { left };
                }
            }
        }
    }

    fn start_laser(&mut self) {
        let offsets: &[f32] = if self.phase >= 2 { &[-150.0, 0.0, 150.0] } else { &[0.0] };
        for &offset in offsets {
            self.lasers.push(Laser {
                x: self.pos.x + offset,
                offset,
                charge: LASER_CHARGE,
                active: LASER_ACTIVE,
            });
        }
        self.mode = Mode::Laser {
            left: LASER_CHARGE + LASER_ACTIVE + 0.2,
        };
    }

    pub fn draw(&self) {
        for l in &self.lasers {
            self.draw_laser(l);
        }
        match self.kind {
            BossKind::Dreadnought => self.draw_dreadnought(),
            BossKind::Mothership => self.draw_mothership(),
            BossKind::Interceptor => self.draw_interceptor(),
        }
    }

    fn draw_thruster(&self, x: f32, y: f32, w: f32, h: f32, flame_col: Color, boost: f32) {
        let flicker = 0.78 + 0.28 * (self.age * 28.0 + x * 0.07).sin().abs();
        let len = h * flicker * (0.85 + 0.35 * boost);
        let nozzle_col = Color::new(0.14, 0.16, 0.22, 1.0);

        draw_rectangle(x - w * 0.55, y - 3.0, w * 1.1, 6.0, nozzle_col);
        draw_triangle(
            vec2(x - w * 0.45, y + 3.0),
            vec2(x + w * 0.45, y + 3.0),
            vec2(x, y + 3.0 + len),
            with_alpha(flame_col, 0.85),
        );
        draw_triangle(
            vec2(x - w * 0.22, y + 3.0),
            vec2(x + w * 0.22, y + 3.0),
            vec2(x, y + 3.0 + len * 0.55),
            with_alpha(WHITE, 0.9),
        );
    }

    fn draw_core(&self, offset: Vec2, base_r: f32) {
        let cp = self.pos + offset;
        let pulse = 0.5 + 0.5 * (self.age * 10.0).sin();
        let exposed = self.core_exposed();
        let glow_color = if exposed {
            Color::new(1.0, 0.35, 0.15, 0.35 + 0.25 * pulse)
        } else {
            Color::new(0.4, 0.5, 0.7, 0.15)
        };
        let core_color = if self.core_flash > 0.0 {
            WHITE
        } else if exposed {
            flash_color(Color::new(1.0, 0.85, 0.25, 1.0), self.flash)
        } else {
            Color::new(0.35, 0.38, 0.48, 1.0)
        };
        let r = if exposed {
            base_r * (1.0 + 0.12 * pulse)
        } else {
            base_r * 0.78
        };

        // Ghiera di contenimento intorno al nucleo.
        draw_circle(cp.x, cp.y, r + 5.5, Color::new(0.11, 0.13, 0.19, 1.0));
        draw_circle_lines(cp.x, cp.y, r + 5.5, 2.0, Color::new(0.55, 0.62, 0.75, 0.55));

        draw_circle(cp.x, cp.y, r * 1.55, glow_color);
        draw_circle(cp.x, cp.y, r, core_color);
        if exposed {
            draw_circle_lines(cp.x, cp.y, r + 3.0, 2.0, Color::new(1.0, 0.95, 0.5, 0.9));
            draw_circle(cp.x, cp.y, r * 0.42, WHITE);
        }
    }

    fn draw_laser(&self, l: &Laser) {
        let top = self.pos.y + 20.0;
        let h = (screen_height() - top).max(0.0);
        if l.charge > 0.0 {
            let pulse = 0.5 + 0.5 * (self.age * 30.0).sin();
            draw_rectangle(
                l.x - LASER_HALF_WIDTH,
                top,
                LASER_HALF_WIDTH * 2.0,
                h,
                Color::new(1.0, 0.2, 0.3, 0.1),
            );
            draw_line(l.x, top, l.x, top + h, 2.0, Color::new(1.0, 0.3, 0.4, 0.4 + 0.5 * pulse));
        } else {
            draw_rectangle(
                l.x - LASER_HALF_WIDTH,
                top,
                LASER_HALF_WIDTH * 2.0,
                h,
                Color::new(1.0, 0.15, 0.35, 0.9),
            );
            draw_rectangle(l.x - LASER_HALF_WIDTH * 0.4, top, LASER_HALF_WIDTH * 0.8, h, WHITE);
        }
    }

    fn draw_shield_outline(&self) {
        if !self.shielded() {
            return;
        }
        let half = self.half_size();
        let alpha = if self.shield_flash > 0.0 { 1.0 } else { 0.45 };
        draw_rectangle_lines(
            self.pos.x - half.x - 4.0,
            self.pos.y - half.y - 4.0,
            (half.x + 4.0) * 2.0,
            (half.y + 4.0) * 2.0,
            3.0,
            Color::new(0.4, 0.9, 1.0, alpha),
        );
    }

    fn draw_dreadnought(&self) {
        let (x, y) = (self.pos.x, self.pos.y);
        let base_hull = Color::new(0.42, 0.48, 0.62, 1.0);
        let hull = flash_color(base_hull, self.flash);
        let hull_hi = flash_color(scale_rgb(base_hull, 1.24), self.flash);
        let hull_lo = flash_color(scale_rgb(base_hull, 0.72), self.flash);
        let dark = Color::new(0.13, 0.15, 0.22, 1.0);
        let trim = Color::new(0.95, 0.58, 0.2, 0.9);
        let boost = 0.25 * self.phase as f32;

        // Propulsori posteriori.
        for dx in [-62.0, -24.0, 24.0, 62.0] {
            self.draw_thruster(x + dx, y - 36.0, 14.0, 16.0, Color::new(1.0, 0.55, 0.18, 1.0), boost);
        }

        // Struttura alare e piloni laterali stratificati.
        draw_rectangle(x - 154.0, y - 8.0, 308.0, 22.0, dark);
        draw_triangle(
            vec2(x - 156.0, y - 8.0),
            vec2(x - 104.0, y - 22.0),
            vec2(x - 104.0, y + 18.0),
            hull_lo,
        );
        draw_triangle(
            vec2(x + 156.0, y - 8.0),
            vec2(x + 104.0, y - 22.0),
            vec2(x + 104.0, y + 18.0),
            hull_lo,
        );
        draw_rectangle(x - 142.0, y - 2.0, 284.0, 10.0, hull_hi);

        // Scafo centrale corazzato e prua a cuneo.
        draw_rectangle(x - 104.0, y - 36.0, 208.0, 72.0, hull);
        draw_rectangle(x - 84.0, y - 30.0, 168.0, 56.0, hull_hi);
        draw_triangle(
            vec2(x - 104.0, y + 36.0),
            vec2(x + 104.0, y + 36.0),
            vec2(x, y + 82.0),
            hull,
        );
        draw_triangle(
            vec2(x - 56.0, y + 36.0),
            vec2(x + 56.0, y + 36.0),
            vec2(x, y + 68.0),
            hull_lo,
        );

        // Pannellature superiori, nervature e luci di posizione.
        draw_rectangle(x - 68.0, y - 26.0, 136.0, 14.0, dark);
        draw_line(x, y - 34.0, x, y + 76.0, 2.0, dark);
        draw_line(x - 84.0, y - 10.0, x - 32.0, y - 10.0, 1.5, trim);
        draw_line(x + 32.0, y - 10.0, x + 84.0, y - 10.0, 1.5, trim);

        for i in 0..4 {
            let blink = ((self.age * 5.0) as i32 + i).rem_euclid(4) == 0;
            let c = if blink { trim } else { dark };
            let lx = -126.0 + i as f32 * 24.0;
            draw_circle(x + lx, y + 3.0, 2.5, c);
            draw_circle(x - lx, y + 3.0, 2.5, c);
        }

        self.draw_core(self.core_offset(), 13.0);

        // Torrette laterali distruttibili.
        for t in &self.turrets {
            let (tx, ty) = (x + t.offset.x, y + t.offset.y);
            let t_col = flash_color(Color::new(0.92, 0.55, 0.22, 1.0), t.flash);
            draw_circle(tx, ty, TURRET_RADIUS + 4.0, dark);
            draw_circle(tx, ty, TURRET_RADIUS + 1.0, hull_lo);
            draw_circle(tx, ty, TURRET_RADIUS - 2.0, t_col);
            draw_rectangle(tx - 4.0, ty + 2.0, 8.0, 26.0, dark);
            draw_rectangle(tx - 1.5, ty + 4.0, 3.0, 22.0, hull_hi);
            draw_circle(tx, ty, 5.5, dark);
        }
        self.draw_shield_outline();
    }

    fn draw_mothership(&self) {
        let (x, y) = (self.pos.x, self.pos.y);
        let base = Color::new(0.28, 0.68, 0.54, 1.0);
        let body = flash_color(base, self.flash);
        let body_hi = flash_color(scale_rgb(base, 1.25), self.flash);
        let body_lo = flash_color(scale_rgb(base, 0.68), self.flash);
        let dark = Color::new(0.08, 0.19, 0.17, 1.0);
        let bay_glow = Color::new(1.0, 0.74, 0.22, 1.0);

        // Propulsori posteriori a ventaglio.
        for dx in [-66.0, -28.0, 28.0, 66.0] {
            self.draw_thruster(x + dx, y - 34.0, 14.0, 14.0, Color::new(0.35, 0.95, 0.78, 1.0), 0.1);
        }

        // Carena a disco/biocarena con sporgenze laterali e chiglia inferiore.
        draw_ellipse(x, y + 6.0, 118.0, 32.0, 0.0, body_lo);
        draw_ellipse(x, y - 2.0, 112.0, 38.0, 0.0, body);
        draw_ellipse(x, y - 8.0, 86.0, 22.0, 0.0, body_hi);
        draw_ellipse(x, y + 14.0, 68.0, 14.0, 0.0, dark);

        // Vani di lancio droni/caccia (coerenti con left_bay / right_bay).
        for bx in [-80.0_f32, 80.0] {
            draw_rectangle(x + bx - 14.0, y + 13.0, 28.0, 17.0, dark);
            draw_rectangle_lines(x + bx - 14.0, y + 13.0, 28.0, 17.0, 1.5, bay_glow);
            draw_rectangle(x + bx - 9.0, y + 17.0, 18.0, 9.0, bay_glow);
        }

        // Linea di giunzione e luci di navigazione lungo lo scafo.
        draw_line(x - 98.0, y + 2.0, x + 98.0, y + 2.0, 2.0, dark);
        for i in -3..=3 {
            let on = ((self.age * 4.5) as i32 + i).rem_euclid(2) == 0;
            let c = if on { Color::new(1.0, 1.0, 0.55, 1.0) } else { dark };
            draw_circle(x + i as f32 * 26.0, y + 2.0, 3.8, c);
        }

        self.draw_core(self.core_offset(), 15.0);
    }

    fn draw_interceptor(&self) {
        let (x, y) = (self.pos.x, self.pos.y);
        let warn = matches!(self.mode, Mode::Windup { .. }) && (self.age * 20.0) as i32 % 2 == 0;
        let base = Color::new(0.9, 0.24, 0.48, 1.0);
        let body = if warn {
            WHITE
        } else {
            flash_color(base, self.flash)
        };
        let wing_dark = if warn {
            Color::new(0.85, 0.85, 0.9, 1.0)
        } else {
            flash_color(scale_rgb(base, 0.72), self.flash)
        };
        let dark = Color::new(0.18, 0.05, 0.11, 1.0);
        let dashing = matches!(self.mode, Mode::Dash { .. });

        // Mirino / traiettoria durante il caricamento dello scatto.
        if let Mode::Windup { target_x, .. } = self.mode {
            draw_line(x, y, target_x, y, 2.0, Color::new(1.0, 0.3, 0.3, 0.55));
            draw_circle_lines(target_x, y, 26.0, 3.0, Color::new(1.0, 0.3, 0.3, 0.9));
        }

        // Doppio propulsore posteriore.
        let boost = if dashing { 1.4 } else { 0.3 };
        self.draw_thruster(x - 14.0, y - 26.0, 10.0, 15.0, Color::new(1.0, 0.35, 0.55, 1.0), boost);
        self.draw_thruster(x + 14.0, y - 26.0, 10.0, 15.0, Color::new(1.0, 0.35, 0.55, 1.0), boost);

        // Ali a freccia esterne e interne.
        draw_triangle(
            vec2(x - 58.0, y - 26.0),
            vec2(x - 12.0, y - 2.0),
            vec2(x - 12.0, y - 32.0),
            wing_dark,
        );
        draw_triangle(
            vec2(x + 58.0, y - 26.0),
            vec2(x + 12.0, y - 2.0),
            vec2(x + 12.0, y - 32.0),
            wing_dark,
        );
        draw_triangle(
            vec2(x - 42.0, y - 22.0),
            vec2(x - 8.0, y + 6.0),
            vec2(x - 8.0, y - 28.0),
            body,
        );
        draw_triangle(
            vec2(x + 42.0, y - 22.0),
            vec2(x + 8.0, y + 6.0),
            vec2(x + 8.0, y - 28.0),
            body,
        );

        // Fusoliera centrale affilata e abitacolo/presa d'aria scura.
        draw_triangle(
            vec2(x - 28.0, y - 28.0),
            vec2(x + 28.0, y - 28.0),
            vec2(x, y + 40.0),
            body,
        );
        draw_triangle(
            vec2(x - 12.0, y - 26.0),
            vec2(x + 12.0, y - 26.0),
            vec2(x, y + 10.0),
            dark,
        );
        draw_line(x, y - 22.0, x, y + 34.0, 2.0, Color::new(1.0, 0.75, 0.85, 0.65));

        self.draw_core(self.core_offset(), 9.0);
    }

    pub fn draw_bar(&self) {
        let w = screen_width() * 0.6;
        let x = (screen_width() - w) * 0.5;
        let (y, h) = (48.0, 16.0);
        let frac = self.hp_fraction();
        let color = if frac > 0.6 {
            Color::new(0.3, 0.85, 0.35, 1.0)
        } else if frac > 0.3 {
            Color::new(1.0, 0.65, 0.15, 1.0)
        } else {
            Color::new(0.95, 0.2, 0.2, 1.0)
        };

        draw_rectangle(x, y, w, h, Color::new(0.1, 0.1, 0.16, 0.9));
        draw_rectangle(x, y, w * frac, h, color);
        for mark in [0.6, 0.3] {
            draw_line(x + w * mark, y, x + w * mark, y + h, 2.0, Color::new(1.0, 1.0, 1.0, 0.8));
        }
        let outline = if self.shielded() {
            Color::new(0.4, 0.9, 1.0, 1.0)
        } else {
            LIGHTGRAY
        };
        draw_rectangle_lines(x, y, w, h, 2.0, outline);
    }
}
