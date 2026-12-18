//! Meteoriti distruttibili con frantumazione a cascata (Grande -> Medio -> Piccolo).

use std::collections::HashMap;

use macroquad::prelude::*;

use crate::entities::{circles_overlap, flash_color, FLASH_TIME};
use crate::procgen;

const MAX_ACTIVE_METEORS: usize = 3;
const TEX_SIZE: u16 = 96;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum MeteorSize {
    Large,
    Medium,
    Small,
}

impl MeteorSize {
    pub fn radius(self) -> f32 {
        match self {
            MeteorSize::Large => 34.0,
            MeteorSize::Medium => 20.0,
            MeteorSize::Small => 11.0,
        }
    }

    pub fn max_hp(self) -> i32 {
        match self {
            MeteorSize::Large => 18,
            MeteorSize::Medium => 8,
            MeteorSize::Small => 3,
        }
    }

    pub fn score(self) -> u32 {
        match self {
            MeteorSize::Large => 250,
            MeteorSize::Medium => 120,
            MeteorSize::Small => 60,
        }
    }

    fn next_fragment(self) -> Option<MeteorSize> {
        match self {
            MeteorSize::Large => Some(MeteorSize::Medium),
            MeteorSize::Medium => Some(MeteorSize::Small),
            MeteorSize::Small => None,
        }
    }

    fn random(level_num: u32) -> Self {
        let roll = rand::gen_range(0.0_f32, 1.0);
        if level_num >= 2 && roll < 0.45 {
            MeteorSize::Large
        } else if roll < 0.85 {
            MeteorSize::Medium
        } else {
            MeteorSize::Small
        }
    }
}

pub struct Meteor {
    pub size: MeteorSize,
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub hp: i32,
    pub angle: f32,
    pub spin: f32,
    pub flash: f32,
    pub seed: u32,
}

impl Meteor {
    pub fn new(size: MeteorSize, pos: Vec2, vel: Vec2, spin: f32, seed: u32) -> Self {
        Self {
            size,
            pos,
            vel,
            radius: size.radius(),
            hp: size.max_hp(),
            angle: rand::gen_range(0.0, std::f32::consts::TAU),
            spin,
            flash: 0.0,
            seed,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.pos += self.vel * dt;
        self.angle += self.spin * dt;
        self.flash = (self.flash - dt).max(0.0);
    }

    pub fn touches(&self, pos: Vec2, radius: f32) -> bool {
        circles_overlap(self.pos, self.radius * 0.88, pos, radius)
    }
}

#[derive(Default)]
pub struct MeteorEvent {
    /// Posizioni in cui e' stato distrutto un meteorite (utile per particelle/suoni).
    pub destroyed_at: Vec<Vec2>,
    /// Punti totali guadagnati in questo aggiornamento.
    pub score_delta: u32,
}

pub struct MeteorField {
    pub meteors: Vec<Meteor>,
    textures: HashMap<u32, Texture2D>,
    spawn_timer: f32,
    next_seed: u32,
}

impl MeteorField {
    pub fn new() -> Self {
        Self {
            meteors: Vec::new(),
            textures: HashMap::new(),
            spawn_timer: 6.5,
            next_seed: 90_001,
        }
    }

    pub fn clear(&mut self) {
        self.meteors.clear();
        self.spawn_timer = 5.0;
    }

    fn alloc_seed(&mut self) -> u32 {
        let s = self.next_seed;
        self.next_seed = self.next_seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        s
    }

    fn ensure_texture(&mut self, seed: u32) {
        if self.textures.contains_key(&seed) {
            return;
        }
        let img = procgen::make_asteroid(TEX_SIZE, seed);
        let tex = Texture2D::from_image(&img);
        tex.set_filter(FilterMode::Linear);
        self.textures.insert(seed, tex);
    }

    /// Fa comparire un singolo meteorite con dimensione e traiettoria casuali.
    pub fn spawn_random(&mut self, screen_w: f32, level_num: u32) {
        if self.meteors.len() >= MAX_ACTIVE_METEORS {
            return;
        }
        let size = MeteorSize::random(level_num);
        let r = size.radius();
        let margin = (r + 24.0).min(screen_w * 0.4);
        let x = rand::gen_range(margin, (screen_w - margin).max(margin + 1.0));
        let y = -r - 12.0;

        let speed_y = match size {
            MeteorSize::Large => rand::gen_range(75.0, 115.0),
            MeteorSize::Medium => rand::gen_range(105.0, 150.0),
            MeteorSize::Small => rand::gen_range(135.0, 185.0),
        };
        let speed_x = rand::gen_range(-42.0, 42.0);
        let spin = rand::gen_range(-1.6_f32, 1.6);
        let spin = if spin.abs() < 0.35 { 0.75 } else { spin };
        let seed = self.alloc_seed();

        self.ensure_texture(seed);
        self.meteors
            .push(Meteor::new(size, vec2(x, y), vec2(speed_x, speed_y), spin, seed));
    }

    /// Aggiorna timer di spawn (occasionale), movimenti e pulizia fuori schermo.
    pub fn update(&mut self, dt: f32, screen_w: f32, screen_h: f32, level_num: u32, allow_spawn: bool) {
        if allow_spawn {
            self.spawn_timer -= dt;
            if self.spawn_timer <= 0.0 {
                self.spawn_random(screen_w, level_num);
                // Intervallo ampio e variabile così non arrivano a raffica.
                self.spawn_timer = rand::gen_range(7.5, 13.0);
            }
        }

        for m in &mut self.meteors {
            m.update(dt);
            // Lieve rimbalzo laterale per mantenere i frammenti nell'area giocabile.
            if m.pos.x - m.radius < 12.0 && m.vel.x < 0.0 {
                m.vel.x = m.vel.x.abs();
            } else if m.pos.x + m.radius > screen_w - 12.0 && m.vel.x > 0.0 {
                m.vel.x = -m.vel.x.abs();
            }
        }

        self.meteors.retain(|m| m.pos.y - m.radius <= screen_h + 60.0);
    }

    fn fracture_meteor(&mut self, m: &Meteor, out: &mut MeteorEvent) {
        out.destroyed_at.push(m.pos);
        out.score_delta += m.size.score();

        let Some(next_size) = m.size.next_fragment() else {
            return;
        };

        // Genera 2 frammenti che si aprono a ventaglio verso il basso/lati.
        let base_speed = (m.vel.length() * 1.15).max(120.0);
        let spread_angle = 0.42_f32;
        let down = std::f32::consts::FRAC_PI_2;

        for (i, dir) in [-1.0_f32, 1.0].iter().enumerate() {
            let ang = down + dir * spread_angle + rand::gen_range(-0.1, 0.1);
            let vel = vec2(ang.cos(), ang.sin()) * (base_speed + i as f32 * 14.0);
            let offset = vec2(dir * (next_size.radius() + 4.0), rand::gen_range(-4.0, 4.0));
            let spin = dir * rand::gen_range(1.1, 2.3);
            let seed = self.alloc_seed();
            self.ensure_texture(seed);
            self.meteors
                .push(Meteor::new(next_size, m.pos + offset, vel, spin, seed));
        }
    }

    /// Applica un colpo (es. proiettile del giocatore); restituisce `true` se ha colpito un meteorite.
    pub fn hit_by(&mut self, pos: Vec2, radius: f32, damage: i32, out: &mut MeteorEvent) -> bool {
        let mut hit_idx = None;
        for (i, m) in self.meteors.iter_mut().enumerate() {
            if circles_overlap(pos, radius, m.pos, m.radius * 0.92) {
                m.hp -= damage;
                m.flash = FLASH_TIME;
                hit_idx = Some(i);
                break;
            }
        }

        let Some(idx) = hit_idx else {
            return false;
        };

        if self.meteors[idx].hp <= 0 {
            let dead = self.meteors.remove(idx);
            self.fracture_meteor(&dead, out);
        }
        true
    }

    pub fn draw(&self) {
        for m in &self.meteors {
            let diam = m.radius * 2.5;
            let size_vec = vec2(diam, diam);
            let top_left = m.pos - size_vec * 0.5;
            let tint = flash_color(WHITE, m.flash);

            if let Some(tex) = self.textures.get(&m.seed) {
                draw_texture_ex(
                    tex,
                    top_left.x,
                    top_left.y,
                    tint,
                    DrawTextureParams {
                        dest_size: Some(size_vec),
                        rotation: m.angle,
                        pivot: Some(m.pos),
                        ..Default::default()
                    },
                );
            } else {
                draw_circle(m.pos.x, m.pos.y, m.radius, tint);
            }
        }
    }
}
