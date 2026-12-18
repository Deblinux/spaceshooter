//! Capsule power-up rilasciate dai nemici.

use macroquad::prelude::*;

use crate::entities::EnemyKind;

pub const POWERUP_RADIUS: f32 = 15.0;
const FALL_SPEED: f32 = 70.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PowerKind {
    /// W: potenzia l'arma principale (4 livelli).
    Weapon,
    /// S: scudo assorbi-colpi.
    Shield,
    /// R: overdrive, cadenza di fuoco aumentata per qualche secondo.
    Rapid,
    /// B: bomba EMP.
    Bomb,
}

impl PowerKind {
    pub fn letter(self) -> &'static str {
        match self {
            PowerKind::Weapon => "W",
            PowerKind::Shield => "S",
            PowerKind::Rapid => "R",
            PowerKind::Bomb => "B",
        }
    }

    pub fn color(self) -> Color {
        match self {
            PowerKind::Weapon => Color::new(1.0, 0.4, 0.3, 1.0),
            PowerKind::Shield => Color::new(0.3, 0.8, 1.0, 1.0),
            PowerKind::Rapid => Color::new(1.0, 0.8, 0.2, 1.0),
            PowerKind::Bomb => Color::new(0.75, 0.5, 1.0, 1.0),
        }
    }

    /// Tipo casuale pesato: la capsula W diventa rara se l'arma e' gia' al massimo
    /// e piu' probabile quanto piu' l'arma e' bassa (aiuta a rientrare in partita).
    pub fn random(weapon_level: u8) -> Self {
        let weapon_weight: i32 = if weapon_level >= 4 {
            3
        } else {
            30 + 8 * (4 - weapon_level.clamp(1, 3) as i32)
        };
        let roll = rand::gen_range(0, weapon_weight + 25 + 25 + 20);
        if roll < weapon_weight {
            PowerKind::Weapon
        } else if roll < weapon_weight + 25 {
            PowerKind::Shield
        } else if roll < weapon_weight + 50 {
            PowerKind::Rapid
        } else {
            PowerKind::Bomb
        }
    }
}

/// Probabilita' di drop alla distruzione di un nemico (i corazzati rilasciano di piu').
pub fn drop_chance(kind: EnemyKind) -> f32 {
    match kind {
        EnemyKind::Drone => 0.04,
        EnemyKind::Zigzag => 0.09,
        EnemyKind::Kamikaze => 0.07,
        EnemyKind::Raider => 0.06,
        EnemyKind::Cruiser => 0.35,
        EnemyKind::Vanguard => 0.22,
        EnemyKind::Artillery => 0.45,
    }
}

pub struct PowerUp {
    pub kind: PowerKind,
    pub pos: Vec2,
    age: f32,
}

impl PowerUp {
    pub fn new(kind: PowerKind, pos: Vec2) -> Self {
        let margin = POWERUP_RADIUS + 6.0;
        let max_x = (screen_width() - margin).max(margin);
        Self {
            kind,
            pos: vec2(pos.x.clamp(margin, max_x), pos.y),
            age: 0.0,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.age += dt;
        let margin = POWERUP_RADIUS + 6.0;
        self.pos.y += FALL_SPEED * dt;
        self.pos.x += (self.age * 2.0).sin() * 28.0 * dt;
        self.pos.x = self.pos.x.clamp(margin, (screen_width() - margin).max(margin));
    }

    pub fn is_offscreen(&self) -> bool {
        self.pos.y > screen_height() + 30.0
    }

    pub fn draw(&self) {
        let (x, y) = (self.pos.x, self.pos.y);
        let color = self.kind.color();
        let pulse = 0.5 + 0.5 * (self.age * 6.0).sin();

        // Alone pulsante
        draw_circle(x, y, 20.0 + 2.0 * pulse, Color::new(color.r, color.g, color.b, 0.12));

        // Capsula: bordo bianco + corpo colorato
        draw_circle(x - 12.0, y, 13.0, WHITE);
        draw_circle(x + 12.0, y, 13.0, WHITE);
        draw_rectangle(x - 12.0, y - 13.0, 24.0, 26.0, WHITE);
        draw_circle(x - 12.0, y, 11.0, color);
        draw_circle(x + 12.0, y, 11.0, color);
        draw_rectangle(x - 12.0, y - 11.0, 24.0, 22.0, color);

        let dim = measure_text(self.kind.letter(), None, 24, 1.0);
        draw_text(
            self.kind.letter(),
            x - dim.width * 0.5,
            y + dim.height * 0.5,
            24.0,
            Color::new(0.05, 0.05, 0.1, 1.0),
        );
    }
}
