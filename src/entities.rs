use macroquad::prelude::*;

use crate::patterns::{spread, tick, Shot, BULLET_LIME, BULLET_MAGENTA, BULLET_ORANGE, BULLET_RED};
use crate::sectors::Loadout;
use crate::ships::{draw_enemy, draw_player, draw_player_icon};

pub const FLASH_TIME: f32 = 0.08;
pub const MAX_WEAPON_LEVEL: u8 = 4;
pub const PLAYER_RADIUS: f32 = 10.0;

const PLAYER_SPEED: f32 = 340.0;
const INVULN_TIME: f32 = 1.4;
const OVERDRIVE_TIME: f32 = 6.0;
const MAX_LIVES: i32 = 5;
const MAX_BOMBS: u32 = 5;

pub fn circles_overlap(a_pos: Vec2, a_r: f32, b_pos: Vec2, b_r: f32) -> bool {
    let sum = a_r + b_r;
    a_pos.distance_squared(b_pos) <= sum * sum
}

pub fn flash_color(base: Color, flash: f32) -> Color {
    if flash > 0.0 {
        WHITE
    } else {
        base
    }
}

// ---------------------------------------------------------------------------
// Stelle di parallasse
// ---------------------------------------------------------------------------

pub struct Star {
    pub pos: Vec2,
    pub speed: f32,
    pub size: f32,
    pub color: Color,
    pub layer: u8,
}

impl Star {
    pub fn random(layer: u8) -> Self {
        let (speed, size, shade) = match layer {
            0 => (22.0, rand::gen_range(1.0, 1.8), rand::gen_range(0.28, 0.48)),
            1 => (55.0, rand::gen_range(1.6, 2.6), rand::gen_range(0.5, 0.75)),
            _ => (120.0, rand::gen_range(2.2, 3.4), rand::gen_range(0.78, 1.0)),
        };
        Self {
            pos: vec2(
                rand::gen_range(0.0, screen_width()),
                rand::gen_range(0.0, screen_height()),
            ),
            speed,
            size,
            color: Color::new(shade, shade, shade, 1.0),
            layer,
        }
    }

    pub fn set_tint(&mut self, tint: Color) {
        let base = self.color.r.max(self.color.g).max(self.color.b);
        self.color = Color::new(
            (base * tint.r * 1.15).clamp(0.0, 1.0),
            (base * tint.g * 1.15).clamp(0.0, 1.0),
            (base * tint.b * 1.15).clamp(0.0, 1.0),
            1.0,
        );
    }

    pub fn update(&mut self, dt: f32, scroll_mul: f32) {
        self.pos.y += self.speed * scroll_mul * dt;
        if self.pos.y > screen_height() {
            self.pos.y = 0.0;
            self.pos.x = rand::gen_range(0.0, screen_width());
        }
    }

    pub fn draw(&self) {
        draw_circle(self.pos.x, self.pos.y, self.size, self.color);
    }
}

// ---------------------------------------------------------------------------
// Giocatore
// ---------------------------------------------------------------------------

pub enum PlayerHit {
    Absorbed,
    Damaged,
    Destroyed,
}

pub struct Player {
    pub pos: Vec2,
    pub lives: i32,
    pub shield: u32,
    pub bombs: u32,
    pub weapon_level: u8,
    pub rapid: f32,
    invuln: f32,
    fire_cd: f32,
    missile_cd: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self::with_loadout(&Loadout {
            weapon: 1,
            shield: 0,
            bombs: 1,
        })
    }
}

impl Player {
    pub fn with_loadout(loadout: &Loadout) -> Self {
        Self {
            pos: vec2(screen_width() * 0.5, screen_height() * 0.84),
            lives: 3,
            shield: loadout.shield,
            bombs: loadout.bombs,
            weapon_level: loadout.weapon.clamp(1, MAX_WEAPON_LEVEL),
            rapid: 0.0,
            invuln: 0.5,
            fire_cd: 0.0,
            missile_cd: 0.0,
        }
    }

    pub fn is_invulnerable(&self) -> bool {
        self.invuln > 0.0
    }

    pub fn weapon_maxed(&self) -> bool {
        self.weapon_level >= MAX_WEAPON_LEVEL
    }

    pub fn upgrade_weapon(&mut self) -> bool {
        if self.weapon_level < MAX_WEAPON_LEVEL {
            self.weapon_level += 1;
            true
        } else {
            false
        }
    }

    pub fn charge_shield(&mut self) {
        self.shield = (self.shield + 1).min(3);
    }

    pub fn start_overdrive(&mut self) {
        self.rapid = OVERDRIVE_TIME;
    }

    pub fn add_bomb(&mut self) -> bool {
        if self.bombs < MAX_BOMBS {
            self.bombs += 1;
            true
        } else {
            false
        }
    }

    pub fn use_bomb(&mut self) -> bool {
        if self.bombs > 0 {
            self.bombs -= 1;
            true
        } else {
            false
        }
    }

    pub fn add_life(&mut self) -> bool {
        if self.lives < MAX_LIVES {
            self.lives += 1;
            true
        } else {
            false
        }
    }

    pub fn take_hit(&mut self) -> PlayerHit {
        if self.shield > 0 {
            self.shield -= 1;
            self.invuln = INVULN_TIME * 0.75;
            return PlayerHit::Absorbed;
        }
        if self.weapon_level > 1 {
            self.weapon_level -= 1;
        }
        self.lives -= 1;
        self.invuln = INVULN_TIME;
        if self.lives <= 0 {
            PlayerHit::Destroyed
        } else {
            PlayerHit::Damaged
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.invuln = (self.invuln - dt).max(0.0);
        self.rapid = (self.rapid - dt).max(0.0);
        self.fire_cd = (self.fire_cd - dt).max(0.0);
        self.missile_cd = (self.missile_cd - dt).max(0.0);

        let mut dir = Vec2::ZERO;
        if is_key_down(KeyCode::Left) || is_key_down(KeyCode::A) {
            dir.x -= 1.0;
        }
        if is_key_down(KeyCode::Right) || is_key_down(KeyCode::D) {
            dir.x += 1.0;
        }
        if is_key_down(KeyCode::Up) || is_key_down(KeyCode::W) {
            dir.y -= 1.0;
        }
        if is_key_down(KeyCode::Down) || is_key_down(KeyCode::S) {
            dir.y += 1.0;
        }
        if dir.length_squared() > 0.0 {
            self.pos += dir.normalize() * PLAYER_SPEED * dt;
        }

        let (w, h) = (screen_width(), screen_height());
        self.pos.x = self.pos.x.clamp(24.0, (w - 24.0).max(24.0));
        self.pos.y = self.pos.y.clamp(40.0, (h - 32.0).max(40.0));
    }

    /// Restituisce `Some(fired_missiles)` se ha sparato in questo frame.
    pub fn try_fire(&mut self, bullets: &mut Vec<PlayerBullet>) -> Option<bool> {
        let held = is_key_down(KeyCode::Space) || is_key_down(KeyCode::Z);
        if !held || self.fire_cd > 0.0 {
            return None;
        }

        let interval = if self.rapid > 0.0 { 0.095 } else { 0.16 };
        self.fire_cd = interval;

        let nose = self.pos + vec2(0.0, -24.0);
        match self.weapon_level {
            1 => {
                bullets.push(PlayerBullet::laser(nose, vec2(0.0, -640.0), 1));
            }
            2 => {
                for dx in [-14.0_f32, 14.0] {
                    bullets.push(PlayerBullet::laser(
                        self.pos + vec2(dx, -10.0),
                        vec2(0.0, -660.0),
                        1,
                    ));
                }
            }
            3 => {
                bullets.push(PlayerBullet::laser(nose, vec2(0.0, -680.0), 1));
                for (dx, vx) in [(-16.0_f32, -85.0_f32), (16.0, 85.0)] {
                    bullets.push(PlayerBullet::laser(
                        self.pos + vec2(dx, -8.0),
                        vec2(vx, -660.0),
                        1,
                    ));
                }
            }
            _ => {
                bullets.push(PlayerBullet::plasma(nose, vec2(0.0, -720.0), 2));
                for (dx, vx) in [(-18.0_f32, -95.0_f32), (18.0, 95.0)] {
                    bullets.push(PlayerBullet::laser(
                        self.pos + vec2(dx, -8.0),
                        vec2(vx, -680.0),
                        1,
                    ));
                }
            }
        }

        let mut fired_missiles = false;
        if self.weapon_level >= MAX_WEAPON_LEVEL && self.missile_cd <= 0.0 {
            self.missile_cd = if self.rapid > 0.0 { 0.42 } else { 0.65 };
            fired_missiles = true;
            for (side, angle) in [(-1.0_f32, -2.35_f32), (1.0, -0.78)] {
                bullets.push(PlayerBullet::missile(
                    self.pos + vec2(side * 20.0, 4.0),
                    vec2(angle.cos(), angle.sin()) * 420.0,
                    2,
                ));
            }
        }

        Some(fired_missiles)
    }

    pub fn draw(&self) {
        if self.invuln > 0.0 && ((self.invuln * 22.0) as i32) % 2 == 0 {
            return;
        }
        draw_player(self.pos, self.weapon_level, self.rapid > 0.0);
        if self.shield > 0 {
            let pulse = 0.5 + 0.5 * (get_time() as f32 * 6.0).sin();
            draw_circle_lines(
                self.pos.x,
                self.pos.y,
                28.0 + 2.0 * pulse,
                2.5,
                Color::new(0.35, 0.9, 1.0, 0.55 + 0.25 * pulse),
            );
        }
    }

    pub fn draw_icon(x: f32, y: f32) {
        draw_player_icon(x, y);
    }
}

// ---------------------------------------------------------------------------
// Proiettili
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlayerShotKind {
    Laser,
    Plasma,
    Missile,
}

pub struct PlayerBullet {
    pub kind: PlayerShotKind,
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub damage: i32,
}

impl PlayerBullet {
    fn laser(pos: Vec2, vel: Vec2, damage: i32) -> Self {
        Self {
            kind: PlayerShotKind::Laser,
            pos,
            vel,
            radius: 4.5,
            damage,
        }
    }

    fn plasma(pos: Vec2, vel: Vec2, damage: i32) -> Self {
        Self {
            kind: PlayerShotKind::Plasma,
            pos,
            vel,
            radius: 7.5,
            damage,
        }
    }

    fn missile(pos: Vec2, vel: Vec2, damage: i32) -> Self {
        Self {
            kind: PlayerShotKind::Missile,
            pos,
            vel,
            radius: 6.0,
            damage,
        }
    }

    pub fn steer_towards(&mut self, target: Vec2, dt: f32) {
        let desired = (target - self.pos).try_normalize().unwrap_or(Vec2::NEG_Y);
        let speed = self.vel.length().max(420.0);
        let current = self.vel.try_normalize().unwrap_or(Vec2::NEG_Y);
        let turn = 7.5 * dt;
        let next = current.lerp(desired, turn.min(1.0)).try_normalize().unwrap_or(desired);
        self.vel = next * speed;
    }

    pub fn update(&mut self, dt: f32) {
        if self.kind == PlayerShotKind::Missile {
            self.vel *= 1.0 + 1.1 * dt;
        }
        self.pos += self.vel * dt;
    }

    pub fn is_offscreen(&self) -> bool {
        let m = 40.0;
        self.pos.x < -m
            || self.pos.x > screen_width() + m
            || self.pos.y < -m
            || self.pos.y > screen_height() + m
    }

    pub fn draw(&self) {
        match self.kind {
            PlayerShotKind::Laser => {
                draw_rectangle(self.pos.x - 2.5, self.pos.y - 10.0, 5.0, 18.0, YELLOW);
                draw_rectangle(self.pos.x - 1.2, self.pos.y - 8.0, 2.4, 14.0, WHITE);
            }
            PlayerShotKind::Plasma => {
                draw_circle(self.pos.x, self.pos.y, 11.0, Color::new(0.25, 0.85, 1.0, 0.28));
                draw_circle(self.pos.x, self.pos.y, 7.0, SKYBLUE);
                draw_circle(self.pos.x, self.pos.y, 3.5, WHITE);
            }
            PlayerShotKind::Missile => {
                let dir = self.vel.try_normalize().unwrap_or(Vec2::NEG_Y);
                let tail = self.pos - dir * 14.0;
                draw_line(self.pos.x, self.pos.y, tail.x, tail.y, 5.0, ORANGE);
                draw_circle(self.pos.x, self.pos.y, 4.0, YELLOW);
            }
        }
    }
}

pub struct Bullet {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub color: Color,
}

impl Bullet {
    pub fn new(pos: Vec2, vel: Vec2, radius: f32, color: Color) -> Self {
        Self {
            pos,
            vel,
            radius,
            color,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.pos += self.vel * dt;
    }

    pub fn is_offscreen(&self) -> bool {
        let m = 30.0;
        self.pos.x < -m
            || self.pos.x > screen_width() + m
            || self.pos.y < -m
            || self.pos.y > screen_height() + m
    }

    pub fn draw(&self) {
        draw_circle(
            self.pos.x,
            self.pos.y,
            self.radius * 1.45,
            Color::new(self.color.r, self.color.g, self.color.b, 0.25),
        );
        draw_circle(self.pos.x, self.pos.y, self.radius, self.color);
        draw_circle(self.pos.x, self.pos.y, self.radius * 0.45, WHITE);
    }
}

// ---------------------------------------------------------------------------
// Nemici
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    Drone,
    Zigzag,
    Kamikaze,
    Raider,
    Cruiser,
    Vanguard,
    Artillery,
}

impl EnemyKind {
    pub fn radius(self) -> f32 {
        match self {
            EnemyKind::Drone => 14.0,
            EnemyKind::Zigzag => 16.0,
            EnemyKind::Kamikaze => 15.0,
            EnemyKind::Raider => 16.0,
            EnemyKind::Cruiser => 26.0,
            EnemyKind::Vanguard => 17.0,
            EnemyKind::Artillery => 22.0,
        }
    }

    pub fn max_hp(self) -> i32 {
        match self {
            EnemyKind::Drone => 2,
            EnemyKind::Zigzag => 4,
            EnemyKind::Kamikaze => 2,
            EnemyKind::Raider => 4,
            EnemyKind::Cruiser => 18,
            EnemyKind::Vanguard => 7,
            EnemyKind::Artillery => 14,
        }
    }

    pub fn score(self) -> u32 {
        match self {
            EnemyKind::Drone => 100,
            EnemyKind::Zigzag => 200,
            EnemyKind::Kamikaze => 180,
            EnemyKind::Raider => 240,
            EnemyKind::Cruiser => 850,
            EnemyKind::Vanguard => 360,
            EnemyKind::Artillery => 620,
        }
    }

    pub fn color(self) -> Color {
        match self {
            EnemyKind::Drone => Color::new(0.95, 0.25, 0.25, 1.0),
            EnemyKind::Zigzag => Color::new(1.0, 0.62, 0.18, 1.0),
            EnemyKind::Kamikaze => Color::new(1.0, 0.25, 0.45, 1.0),
            EnemyKind::Raider => Color::new(0.25, 0.9, 0.65, 1.0),
            EnemyKind::Cruiser => Color::new(0.68, 0.42, 0.95, 1.0),
            EnemyKind::Vanguard => Color::new(0.25, 0.75, 1.0, 1.0),
            EnemyKind::Artillery => Color::new(1.0, 0.35, 0.75, 1.0),
        }
    }
}

pub struct Enemy {
    pub kind: EnemyKind,
    pub pos: Vec2,
    pub hp: i32,
    pub flash: f32,
    age: f32,
    base_x: f32,
    speed_mul: f32,
    fire_timer: f32,
    heading: Vec2,
    dashing: bool,
}

impl Enemy {
    pub fn new(kind: EnemyKind, x: f32, speed_mul: f32) -> Self {
        let margin = kind.radius() + 12.0;
        let clamped_x = x.clamp(margin, (screen_width() - margin).max(margin));
        Self::at(kind, vec2(clamped_x, -kind.radius() - 16.0), speed_mul)
    }

    pub fn at(kind: EnemyKind, pos: Vec2, speed_mul: f32) -> Self {
        Self {
            kind,
            pos,
            hp: kind.max_hp(),
            flash: 0.0,
            age: 0.0,
            base_x: pos.x,
            speed_mul,
            fire_timer: rand::gen_range(0.7, 1.8),
            heading: Vec2::Y,
            dashing: false,
        }
    }

    pub fn is_gone(&self) -> bool {
        let h = screen_height();
        let w = screen_width();
        self.pos.y > h + 90.0 || self.pos.x < -140.0 || self.pos.x > w + 140.0
    }

    pub fn update(
        &mut self,
        dt: f32,
        diff: &crate::levels::Difficulty,
        target: Vec2,
        out_bullets: &mut Vec<Bullet>,
    ) {
        self.age += dt;
        self.flash = (self.flash - dt).max(0.0);
        let sm = self.speed_mul * diff.speed_mul;
        let bm = diff.bullet_speed_mul;
        let fm = diff.fire_rate_mul;

        match self.kind {
            EnemyKind::Drone => {
                self.pos.y += 115.0 * sm * dt;
                self.heading = Vec2::Y;
                if diff.pattern_tier >= 1 && self.pos.y > 40.0 {
                    let interval = (2.5 / fm).max(0.85);
                    if tick(&mut self.fire_timer, dt, interval) {
                        let angle = (target - self.pos).y.atan2((target - self.pos).x);
                        spread(
                            out_bullets,
                            self.pos + vec2(0.0, 14.0),
                            angle,
                            1,
                            0.0,
                            Shot::new(220.0 * bm, 5.0, BULLET_RED),
                        );
                    }
                }
            }
            EnemyKind::Zigzag => {
                self.pos.y += 125.0 * sm * dt;
                let prev_x = self.pos.x;
                self.pos.x = self.base_x + (self.age * 3.4).sin() * 95.0;
                let vx = (self.pos.x - prev_x) / dt.max(0.0001);
                self.heading = vec2(vx, 125.0 * sm).try_normalize().unwrap_or(Vec2::Y);
                if diff.pattern_tier >= 1 && self.pos.y > 40.0 {
                    let interval = (2.1 / fm).max(0.75);
                    if tick(&mut self.fire_timer, dt, interval) {
                        let angle = (target - self.pos).y.atan2((target - self.pos).x);
                        let count = if diff.pattern_tier >= 3 { 3 } else { 2 };
                        spread(
                            out_bullets,
                            self.pos + vec2(0.0, 14.0),
                            angle,
                            count,
                            0.45,
                            Shot::new(240.0 * bm, 5.5, BULLET_ORANGE),
                        );
                    }
                }
            }
            EnemyKind::Kamikaze => {
                if !self.dashing && self.age >= 0.55 {
                    self.dashing = true;
                    let dir = (target - self.pos).try_normalize().unwrap_or(Vec2::Y);
                    self.heading = dir;
                }
                let speed = if self.dashing { 340.0 * sm } else { 110.0 * sm };
                self.pos += self.heading * speed * dt;
            }
            EnemyKind::Raider => {
                let dir = if self.base_x < screen_width() * 0.5 {
                    1.0
                } else {
                    -1.0
                };
                let vx = dir * 130.0 * sm * (self.age * 1.6).cos();
                let vy = 135.0 * sm;
                self.pos += vec2(vx, vy) * dt;
                self.heading = vec2(vx, vy).try_normalize().unwrap_or(Vec2::Y);
                let interval = (1.85 / fm).max(0.65);
                if self.pos.y > 50.0 && tick(&mut self.fire_timer, dt, interval) {
                    let angle = (target - self.pos).y.atan2((target - self.pos).x);
                    spread(
                        out_bullets,
                        self.pos + vec2(0.0, 14.0),
                        angle,
                        if diff.pattern_tier >= 2 { 3 } else { 1 },
                        0.35,
                        Shot::new(265.0 * bm, 5.5, BULLET_LIME),
                    );
                }
            }
            EnemyKind::Cruiser => {
                let target_y = 145.0;
                if self.pos.y < target_y {
                    self.pos.y += 75.0 * sm * dt;
                } else {
                    self.pos.y = target_y + (self.age * 1.1).sin() * 14.0;
                    self.pos.x = self.base_x + (self.age * 0.85).sin() * 65.0;
                }
                self.heading = Vec2::Y;
                let interval = (1.75 / fm).max(0.6);
                if self.pos.y > 40.0 && tick(&mut self.fire_timer, dt, interval) {
                    let origin = self.pos + vec2(0.0, 22.0);
                    let angle = (target - origin).y.atan2((target - origin).x);
                    let count = 3 + (diff.pattern_tier as usize).min(4);
                    spread(
                        out_bullets,
                        origin,
                        angle,
                        count,
                        0.85,
                        Shot::new(235.0 * bm, 6.0, BULLET_MAGENTA),
                    );
                }
            }
            EnemyKind::Vanguard => {
                let vy = 105.0 * sm;
                let vx = (self.age * 2.3).cos() * 145.0 * sm;
                self.pos += vec2(vx, vy) * dt;
                self.heading = vec2(vx, vy).try_normalize().unwrap_or(Vec2::Y);
                let interval = (1.55 / fm).max(0.55);
                if self.pos.y > 45.0 && tick(&mut self.fire_timer, dt, interval) {
                    let angle = (target - self.pos).y.atan2((target - self.pos).x);
                    spread(
                        out_bullets,
                        self.pos + vec2(0.0, 16.0),
                        angle,
                        2,
                        0.28,
                        Shot::new(260.0 * bm, 5.5, BULLET_MAGENTA),
                    );
                }
            }
            EnemyKind::Artillery => {
                let target_y = 125.0;
                if self.pos.y < target_y {
                    self.pos.y += 65.0 * sm * dt;
                } else {
                    self.pos.y = target_y + (self.age * 1.4).cos() * 10.0;
                    self.pos.x = self.base_x + (self.age * 0.65).cos() * 50.0;
                }
                self.heading = Vec2::Y;
                let interval = (2.2 / fm).max(0.8);
                if self.pos.y > 40.0 && tick(&mut self.fire_timer, dt, interval) {
                    let origin = self.pos + vec2(0.0, 18.0);
                    let count = 5 + (diff.pattern_tier as usize).min(3);
                    spread(
                        out_bullets,
                        origin,
                        std::f32::consts::FRAC_PI_2,
                        count,
                        1.1,
                        Shot::new(210.0 * bm, 6.0, BULLET_ORANGE),
                    );
                }
            }
        }
    }

    pub fn draw(&self) {
        let charge = (1.0 - (self.fire_timer / 1.5).clamp(0.0, 1.0)).powi(2);
        draw_enemy(
            self.kind,
            self.pos,
            self.flash,
            self.age,
            charge,
            self.hp,
            self.heading,
        );
    }
}

// ---------------------------------------------------------------------------
// Particelle
// ---------------------------------------------------------------------------

pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    max_life: f32,
    size: f32,
    color: Color,
}

impl Particle {
    pub fn new(pos: Vec2, vel: Vec2, life: f32, size: f32, color: Color) -> Self {
        Self {
            pos,
            vel,
            life,
            max_life: life.max(0.001),
            size,
            color,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.life -= dt;
        self.pos += self.vel * dt;
        self.vel *= (1.0 - 2.2 * dt).max(0.0);
    }

    pub fn draw(&self) {
        if self.life <= 0.0 {
            return;
        }
        let t = (self.life / self.max_life).clamp(0.0, 1.0);
        draw_circle(
            self.pos.x,
            self.pos.y,
            self.size * t,
            Color::new(self.color.r, self.color.g, self.color.b, t),
        );
    }
}

pub fn spawn_explosion(
    particles: &mut Vec<Particle>,
    origin: Vec2,
    color: Color,
    count: usize,
    max_speed: f32,
) {
    for _ in 0..count {
        let angle = rand::gen_range(0.0, std::f32::consts::TAU);
        let speed = rand::gen_range(max_speed * 0.2, max_speed);
        let vel = vec2(angle.cos(), angle.sin()) * speed;
        let life = rand::gen_range(0.22, 0.65);
        let size = rand::gen_range(2.2, 5.5);
        particles.push(Particle::new(origin, vel, life, size, color));
    }
}
