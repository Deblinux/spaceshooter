//! Sfondo procedurale multistrato a parallasse con texture generate via CPU.

use std::collections::HashMap;

use macroquad::prelude::*;

use crate::levels::LevelStyle;
use crate::procgen::{
    self, BodyKind, CelBody, NebulaPatch, PlanetKind, SectorPalette,
};

const DEEP_LAYER_SPEED: f32 = 10.0;
const NEBULA_TEX_SIZE: u16 = 128;
const GALAXY_TEX_SIZE: u16 = 160;
const PLANET_TEX_SIZE: u16 = 160;
const ASTEROID_TEX_SIZE: u16 = 80;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum TexKey {
    Nebula(u32),
    Galaxy(u32, u32, u32),
    Planet(PlanetKind, u32),
    Asteroid(u32),
}

pub struct Background {
    sector: usize,
    level_num: u32,
    palette: SectorPalette,
    nebulae: Vec<NebulaPatch>,
    bodies: Vec<CelBody>,
    textures: HashMap<TexKey, Texture2D>,
    scroll_mul: f32,
    surge: f32,
    tint_shift: f32,
}

impl Background {
    pub fn new() -> Self {
        let mut bg = Self {
            sector: usize::MAX,
            level_num: 1,
            palette: SectorPalette::default(),
            nebulae: Vec::new(),
            bodies: Vec::new(),
            textures: HashMap::new(),
            scroll_mul: 1.0,
            surge: 0.0,
            tint_shift: 0.0,
        };
        bg.rebuild_for_level(0, 1);
        bg
    }

    fn ensure_texture(&mut self, key: TexKey, galaxy_arms: f32, galaxy_twist: f32) {
        if self.textures.contains_key(&key) {
            return;
        }
        let img = match key {
            TexKey::Nebula(seed) => procgen::make_nebula(NEBULA_TEX_SIZE, seed),
            TexKey::Galaxy(seed, _, _) => {
                procgen::make_galaxy(GALAXY_TEX_SIZE, seed, galaxy_arms, galaxy_twist)
            }
            TexKey::Planet(kind, seed) => procgen::make_planet(kind, PLANET_TEX_SIZE, seed),
            TexKey::Asteroid(seed) => procgen::make_asteroid(ASTEROID_TEX_SIZE, seed),
        };
        let tex = Texture2D::from_image(&img);
        tex.set_filter(FilterMode::Linear);
        self.textures.insert(key, tex);
    }

    fn galaxy_key(b: &CelBody) -> TexKey {
        TexKey::Galaxy(b.seed, b.galaxy_arms.to_bits(), b.galaxy_twist.to_bits())
    }

    fn rebuild_for_level(&mut self, sector: usize, level_num: u32) {
        let level_num = level_num.max(1);
        self.sector = sector;
        self.level_num = level_num;

        let spec = procgen::sector_spec(sector, level_num);
        self.palette = spec.palette;
        self.nebulae = spec.nebulae;
        self.bodies = spec.bodies;

        let mut needed: Vec<(TexKey, f32, f32)> =
            Vec::with_capacity(self.nebulae.len() + self.bodies.len());
        for n in &self.nebulae {
            needed.push((TexKey::Nebula(n.seed), 2.0, 3.6));
        }
        for b in &self.bodies {
            match b.kind {
                BodyKind::Galaxy => needed.push((Self::galaxy_key(b), b.galaxy_arms, b.galaxy_twist)),
                BodyKind::Planet => {
                    needed.push((TexKey::Planet(b.planet_kind, b.seed), 2.0, 3.6));
                }
                BodyKind::Asteroid => needed.push((TexKey::Asteroid(b.seed), 2.0, 3.6)),
            }
        }
        for (key, arms, twist) in needed {
            self.ensure_texture(key, arms, twist);
        }
    }

    pub fn set_sector(&mut self, sector: usize) {
        if sector == self.sector {
            return;
        }
        self.rebuild_for_level(sector, self.level_num);
    }

    /// Aggiorna il livello e rigenera i corpi celesti/galassie per renderli vari a ogni livello.
    pub fn configure_level(&mut self, level_num: u32, style: LevelStyle) {
        let level_num = level_num.max(1);
        let sector = self.sector;
        self.rebuild_for_level(sector, level_num);

        let step = (level_num.saturating_sub(1) % 10) as f32;
        let total_climb = ((level_num.saturating_sub(1) as f32) * 0.015).min(0.45);
        let style_mul = match style {
            LevelStyle::Rush => 1.18,
            LevelStyle::Swarm => 1.04,
            LevelStyle::Siege => 0.92,
            LevelStyle::Balanced => 1.0,
        };
        self.scroll_mul = (1.0 + step * 0.035 + total_climb) * style_mul;
        self.surge = 1.0;
        self.tint_shift = ((step - 4.5) / 4.5) * 0.045;

        for (i, b) in self.bodies.iter_mut().enumerate() {
            let phase_nudge = ((level_num as f32 * 0.7 + i as f32 * 1.3).sin()) * 14.0;
            b.pos.y += phase_nudge;
        }
    }

    pub fn star_tint(&self) -> Color {
        let base = self.palette.star_tint;
        let s = self.tint_shift;
        Color::new(
            (base.r + s).clamp(0.0, 1.0),
            (base.g + s * 0.5).clamp(0.0, 1.0),
            (base.b - s * 0.5).clamp(0.0, 1.0),
            base.a,
        )
    }

    pub fn scroll_multiplier(&self) -> f32 {
        self.scroll_mul * (1.0 + 0.55 * self.surge)
    }

    pub fn sky(&self) -> Color {
        let c = self.palette.sky;
        let s = self.tint_shift * 0.6;
        Color::new(
            (c.r + s).clamp(0.0, 1.0),
            (c.g + s * 0.5).clamp(0.0, 1.0),
            (c.b + s).clamp(0.0, 1.0),
            c.a,
        )
    }

    pub fn update(&mut self, dt: f32) {
        self.surge = (self.surge - dt * 1.4).max(0.0);
        let mul = self.scroll_multiplier();
        let (w, h) = (screen_width(), screen_height());
        for n in &mut self.nebulae {
            n.pos.y += DEEP_LAYER_SPEED * mul * dt;
            if n.pos.y - n.radius > h {
                n.pos.y = -n.radius;
                n.pos.x = ((n.pos.x * 1.37 + 173.0) % w.max(1.0)).abs();
            }
        }
        for b in &mut self.bodies {
            b.update(dt * mul, w, h);
        }
    }

    fn draw_centered_tex(&self, key: TexKey, center: Vec2, size: Vec2, rotation: f32, tint: Color) {
        let Some(tex) = self.textures.get(&key) else {
            return;
        };
        let top_left = center - size * 0.5;
        draw_texture_ex(
            tex,
            top_left.x,
            top_left.y,
            tint,
            DrawTextureParams {
                dest_size: Some(size),
                rotation,
                pivot: Some(center),
                ..Default::default()
            },
        );
    }

    fn draw_body(&self, b: &CelBody) {
        match b.kind {
            BodyKind::Galaxy => {
                let diam = b.radius * 2.2;
                self.draw_centered_tex(
                    Self::galaxy_key(b),
                    b.pos,
                    vec2(diam, diam * 0.65),
                    b.angle,
                    b.color,
                );
            }
            BodyKind::Planet => {
                let scale = if b.planet_kind.has_rings() {
                    2.5 / 0.22
                } else {
                    2.0 / 0.40
                };
                let diam = b.radius * scale;
                self.draw_centered_tex(
                    TexKey::Planet(b.planet_kind, b.seed),
                    b.pos,
                    vec2(diam, diam),
                    0.0,
                    b.color,
                );
            }
            BodyKind::Asteroid => {
                let diam = b.radius * 2.5;
                self.draw_centered_tex(
                    TexKey::Asteroid(b.seed),
                    b.pos,
                    vec2(diam, diam),
                    b.angle,
                    b.color,
                );
            }
        }
    }

    pub fn draw_deep(&self) {
        for n in &self.nebulae {
            let diam = n.radius * 2.0;
            self.draw_centered_tex(
                TexKey::Nebula(n.seed),
                n.pos,
                vec2(diam, diam),
                0.0,
                n.color,
            );
        }
        for b in &self.bodies {
            if b.kind == BodyKind::Galaxy {
                self.draw_body(b);
            }
        }
    }

    pub fn draw_planets(&self) {
        for b in &self.bodies {
            if b.kind != BodyKind::Galaxy {
                self.draw_body(b);
            }
        }
    }
}
