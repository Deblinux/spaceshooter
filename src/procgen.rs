//! Generazione procedurale (su CPU) delle immagini di pianeti, nebulose, galassie
//! e asteroidi, oltre alle specifiche di sfondo per ciascun settore.

use macroquad::prelude::*;

// ---------------------------------------------------------------------------
// Rumore
// ---------------------------------------------------------------------------

fn hash(ix: i32, iy: i32, iz: i32, seed: u32) -> f32 {
    let mut h = (ix as u32).wrapping_mul(0x8da6_b343)
        ^ (iy as u32).wrapping_mul(0xd816_3841)
        ^ (iz as u32).wrapping_mul(0xcb1a_b31f)
        ^ seed.wrapping_mul(0x9e37_79b1);
    h ^= h >> 13;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 16;
    (h & 0x00ff_ffff) as f32 / 16_777_216.0
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    smooth(((x - e0) / (e1 - e0)).clamp(0.0, 1.0))
}

/// Value noise 3D in [0, 1].
fn noise3(p: Vec3, seed: u32) -> f32 {
    let (fx, fy, fz) = (p.x.floor(), p.y.floor(), p.z.floor());
    let (ix, iy, iz) = (fx as i32, fy as i32, fz as i32);
    let (tx, ty, tz) = (smooth(p.x - fx), smooth(p.y - fy), smooth(p.z - fz));
    let c = |dx: i32, dy: i32, dz: i32| hash(ix + dx, iy + dy, iz + dz, seed);
    let x00 = lerp(c(0, 0, 0), c(1, 0, 0), tx);
    let x10 = lerp(c(0, 1, 0), c(1, 1, 0), tx);
    let x01 = lerp(c(0, 0, 1), c(1, 0, 1), tx);
    let x11 = lerp(c(0, 1, 1), c(1, 1, 1), tx);
    lerp(lerp(x00, x10, ty), lerp(x01, x11, ty), tz)
}

/// Rumore frattale normalizzato in [0, 1].
fn fbm(p: Vec3, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut q = p;
    for i in 0..octaves {
        sum += amp * noise3(q, seed.wrapping_add(i * 101));
        norm += amp;
        amp *= 0.5;
        q = q * 2.03 + vec3(17.0, 9.0, 4.0);
    }
    sum / norm
}

// ---------------------------------------------------------------------------
// Utilita' immagine
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Px {
    rgb: Vec3,
    a: f32,
}

impl Px {
    const CLEAR: Px = Px {
        rgb: Vec3::ZERO,
        a: 0.0,
    };

    fn over(self, rgb: Vec3, a: f32) -> Px {
        let out_a = a + self.a * (1.0 - a);
        if out_a <= 0.0001 {
            return Px { rgb, a: 0.0 };
        }
        Px {
            rgb: (rgb * a + self.rgb * self.a * (1.0 - a)) / out_a,
            a: out_a,
        }
    }
}

fn to_image(size: u16, px: &[Px]) -> Image {
    let mut bytes = Vec::with_capacity(px.len() * 4);
    for p in px {
        let c = p.rgb.clamp(Vec3::ZERO, Vec3::ONE);
        bytes.push((c.x * 255.0) as u8);
        bytes.push((c.y * 255.0) as u8);
        bytes.push((c.z * 255.0) as u8);
        bytes.push((p.a.clamp(0.0, 1.0) * 255.0) as u8);
    }
    Image {
        bytes,
        width: size,
        height: size,
    }
}

fn mix3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------
// Pianeti
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlanetKind {
    Terran,
    Desert,
    Ice,
    Lava,
    Gas,
    RingedGas,
    Violet,
    Moon,
}

impl PlanetKind {
    pub fn has_rings(self) -> bool {
        self == PlanetKind::RingedGas
    }

    fn atmosphere(self) -> (Vec3, f32) {
        match self {
            PlanetKind::Terran => (vec3(0.4, 0.7, 1.0), 0.9),
            PlanetKind::Desert => (vec3(1.0, 0.65, 0.35), 0.6),
            PlanetKind::Ice => (vec3(0.65, 0.88, 1.0), 0.8),
            PlanetKind::Lava => (vec3(1.0, 0.4, 0.15), 0.7),
            PlanetKind::Gas => (vec3(1.0, 0.8, 0.5), 0.5),
            PlanetKind::RingedGas => (vec3(0.95, 0.85, 0.6), 0.45),
            PlanetKind::Violet => (vec3(0.85, 0.45, 1.0), 0.85),
            PlanetKind::Moon => (vec3(0.7, 0.7, 0.8), 0.0),
        }
    }
}

fn crater_shade(nx: f32, ny: f32, seed: u32, count: u32) -> f32 {
    let mut shade = 0.0;
    for i in 0..count {
        let cx = hash(i as i32, 1, 0, seed) * 1.8 - 0.9;
        let cy = hash(i as i32, 2, 0, seed) * 1.8 - 0.9;
        let cr = 0.05 + hash(i as i32, 3, 0, seed) * 0.13;
        let d = ((nx - cx).powi(2) + (ny - cy).powi(2)).sqrt() / cr;
        if d < 1.0 {
            shade -= 0.28 * (1.0 - d * d);
        } else if d < 1.35 {
            shade += 0.22 * (1.0 - (d - 1.0) / 0.35);
        }
    }
    shade
}

fn surface(kind: PlanetKind, p: Vec3, seed: u32) -> (Vec3, Vec3) {
    let none = Vec3::ZERO;
    match kind {
        PlanetKind::Terran => {
            let h = fbm(p * 2.4 + vec3(3.0, 1.0, 7.0), 5, seed);
            let mut c = if h < 0.5 {
                mix3(vec3(0.03, 0.12, 0.42), vec3(0.1, 0.42, 0.72), h / 0.5)
            } else {
                let t = (h - 0.5) / 0.5;
                let low = mix3(vec3(0.16, 0.45, 0.18), vec3(0.42, 0.4, 0.2), t * 1.4);
                mix3(low, vec3(0.8, 0.78, 0.75), smoothstep(0.7, 0.9, h))
            };
            let pole = smoothstep(0.78 - h * 0.25, 0.92 - h * 0.25, p.y.abs());
            c = mix3(c, vec3(0.95, 0.97, 1.0), pole);
            let cl = smoothstep(0.52, 0.78, fbm(p * 3.6 + vec3(11.0, 5.0, 2.0), 5, seed ^ 0x55));
            (mix3(c, vec3(1.0, 1.0, 1.0), cl * 0.85), none)
        }
        PlanetKind::Desert => {
            let n = fbm(vec3(p.x * 3.0, p.y * 7.0, p.z * 3.0) + vec3(2.0, 8.0, 1.0), 5, seed);
            let m = fbm(p * 5.0 + vec3(5.0, 5.0, 9.0), 4, seed ^ 0x77);
            let c = mix3(vec3(0.62, 0.34, 0.16), vec3(0.93, 0.72, 0.45), n);
            (mix3(c, vec3(0.4, 0.2, 0.1), smoothstep(0.55, 0.8, m) * 0.6), none)
        }
        PlanetKind::Ice => {
            let n = fbm(p * 3.0 + vec3(4.0, 2.0, 6.0), 5, seed);
            let ridge = 1.0 - (2.0 * fbm(p * 4.5 + vec3(9.0, 1.0, 3.0), 4, seed ^ 0x31) - 1.0).abs();
            let mut c = mix3(vec3(0.72, 0.86, 0.98), vec3(0.95, 0.98, 1.0), n);
            c = mix3(c, vec3(0.3, 0.55, 0.85), smoothstep(0.93, 0.985, ridge) * 0.8);
            (c, none)
        }
        PlanetKind::Lava => {
            let n = fbm(p * 2.8 + vec3(1.0, 6.0, 3.0), 5, seed);
            let ridge = 1.0 - (2.0 * fbm(p * 3.6 + vec3(7.0, 2.0, 5.0), 5, seed ^ 0x99) - 1.0).abs();
            let base = mix3(vec3(0.09, 0.06, 0.06), vec3(0.25, 0.14, 0.1), n);
            let glow = smoothstep(0.9, 0.975, ridge);
            (base, vec3(1.0, 0.42, 0.08) * glow * 1.2)
        }
        PlanetKind::Gas | PlanetKind::RingedGas => {
            let ringed = kind == PlanetKind::RingedGas;
            let warp = fbm(vec3(p.x * 2.0, p.y * 0.8, p.z * 2.0), 4, seed) * 2.4;
            let band = (p.y * 11.0 + warp * 1.3).sin() * 0.5 + 0.5;
            let fine = (p.y * 31.0 + warp * 2.2).sin() * 0.5 + 0.5;
            let (a, b, c) = if ringed {
                (vec3(0.93, 0.86, 0.66), vec3(0.78, 0.66, 0.45), vec3(0.97, 0.93, 0.8))
            } else {
                (vec3(0.9, 0.62, 0.35), vec3(0.55, 0.32, 0.2), vec3(0.96, 0.85, 0.65))
            };
            let mut col = mix3(mix3(a, b, band), c, fine * 0.35);
            if !ringed {
                let d = (((p.x - 0.35) / 0.28).powi(2) + ((p.y + 0.3) / 0.13).powi(2)).sqrt();
                col = mix3(col, vec3(0.75, 0.25, 0.15), (1.0 - d).clamp(0.0, 1.0) * 0.9);
            }
            (col, none)
        }
        PlanetKind::Violet => {
            let n = fbm(p * 2.6 + vec3(6.0, 3.0, 8.0), 5, seed);
            let ridge = 1.0 - (2.0 * fbm(p * 4.0 + vec3(2.0, 9.0, 4.0), 4, seed ^ 0xaa) - 1.0).abs();
            let base = mix3(vec3(0.28, 0.1, 0.5), vec3(0.85, 0.45, 0.85), n);
            let vein = smoothstep(0.92, 0.985, ridge);
            (base, vec3(0.2, 1.0, 0.85) * vein * 0.9)
        }
        PlanetKind::Moon => {
            let n = fbm(p * 4.0 + vec3(3.0, 3.0, 3.0), 5, seed);
            let g = 0.38 + 0.3 * n;
            (vec3(g, g, g * 1.04), none)
        }
    }
}

pub fn make_planet(kind: PlanetKind, size: u16, seed: u32) -> Image {
    let s = size as f32;
    let ringed = kind.has_rings();
    let radius = if ringed { s * 0.22 } else { s * 0.40 };
    let (atm_col, atm_k) = kind.atmosphere();
    let light = vec3(-0.55, -0.6, 0.58).normalize();
    let tilt = if ringed { -0.35_f32 } else { 0.25 };
    let (st, ct) = (tilt.sin(), tilt.cos());
    let ring_flat = 0.3;

    let mut out = vec![Px::CLEAR; size as usize * size as usize];
    for py in 0..size as usize {
        for px in 0..size as usize {
            let dx = px as f32 + 0.5 - s * 0.5;
            let dy = py as f32 + 0.5 - s * 0.5;
            let d = (dx * dx + dy * dy).sqrt();
            let mut pix = Px::CLEAR;

            let (rx, ry) = (dx * ct + dy * st, -dx * st + dy * ct);
            let mut ring: Option<(Vec3, f32, bool)> = None;
            if ringed {
                let rr = (rx * rx + (ry / ring_flat).powi(2)).sqrt() / radius;
                if (1.35..2.2).contains(&rr) {
                    let dens = smoothstep(0.3, 0.6, noise3(vec3(rr * 38.0, 0.0, 0.0), seed))
                        * (1.0 - smoothstep(1.78, 1.8, rr) * (1.0 - smoothstep(1.86, 1.88, rr)));
                    let edge = smoothstep(1.35, 1.42, rr) * (1.0 - smoothstep(2.12, 2.2, rr));
                    let a = dens * edge * 0.9;
                    let col = mix3(vec3(0.62, 0.54, 0.4), vec3(0.95, 0.88, 0.7), dens);
                    ring = Some((col, a, ry > 0.0));
                }
            }

            if atm_k > 0.0 && d >= radius && d < radius * 1.12 {
                let t = 1.0 - (d - radius) / (radius * 0.12);
                let lit = (dx * light.x + dy * light.y) / d.max(0.001);
                let side = (0.35 - lit * 0.65).clamp(0.05, 1.0);
                pix = pix.over(atm_col, t * t * 0.55 * atm_k * side);
            }

            if let Some((col, a, false)) = ring {
                pix = pix.over(col * 0.75, a);
            }

            let cover = (radius - d + 0.5).clamp(0.0, 1.0);
            if cover > 0.0 {
                let nx = dx / radius;
                let ny = dy / radius;
                let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
                let normal = vec3(nx, ny, nz);
                let p = vec3(nx * ct + ny * st, -nx * st + ny * ct, nz);
                let (base, emissive) = surface(kind, p, seed);

                let ndl = normal.dot(light);
                let lit = smoothstep(-0.12, 0.55, ndl);
                let mut shade = 0.06 + 1.0 * lit;
                if kind == PlanetKind::Moon || kind == PlanetKind::Desert {
                    shade += crater_shade(nx, ny, seed, if kind == PlanetKind::Moon { 26 } else { 10 }) * lit;
                }
                let mut col = base * shade.max(0.03) + emissive;

                if atm_k > 0.0 {
                    let rim = (1.0 - nz).powf(2.6) * atm_k * (0.25 + 0.75 * lit);
                    col += atm_col * rim * 0.9;
                }
                pix = pix.over(col, cover);
            }

            if let Some((col, a, true)) = ring {
                pix = pix.over(col, a);
            }

            if pix.a < 0.01 {
                pix.rgb = atm_col * 0.6;
            }
            out[py * size as usize + px] = pix;
        }
    }
    to_image(size, &out)
}

// ---------------------------------------------------------------------------
// Nebulose, galassie e asteroidi
// ---------------------------------------------------------------------------

pub fn make_nebula(size: u16, seed: u32) -> Image {
    let s = size as f32;
    let mut out = vec![Px::CLEAR; size as usize * size as usize];
    for py in 0..size as usize {
        for px in 0..size as usize {
            let u = (px as f32 + 0.5) / s * 2.0 - 1.0;
            let v = (py as f32 + 0.5) / s * 2.0 - 1.0;
            let r2 = u * u + v * v;
            if r2 >= 1.0 {
                out[py * size as usize + px] = Px {
                    rgb: Vec3::ONE,
                    a: 0.0,
                };
                continue;
            }
            let q = vec3(
                fbm(vec3(u * 1.6, v * 1.6, 0.0), 4, seed),
                fbm(vec3(u * 1.6 + 5.2, v * 1.6 + 1.3, 0.0), 4, seed ^ 0x13),
                0.0,
            );
            let n = fbm(vec3(u * 2.6 + q.x * 2.2, v * 2.6 + q.y * 2.2, 1.7), 5, seed ^ 0x2f);
            let density = smoothstep(0.3, 0.68, n);
            let falloff = (1.0 - r2).powf(1.4);
            let a = (density * falloff * 1.1).min(0.95);
            let shade = 0.6 + 0.4 * smoothstep(0.5, 0.85, n);
            let tone = fbm(vec3(u * 3.5, v * 3.5, 9.0), 3, seed ^ 0x91);
            out[py * size as usize + px] = Px {
                rgb: vec3(shade, shade * (0.88 + 0.12 * tone), shade * (0.9 + 0.1 * (1.0 - tone))),
                a,
            };
        }
    }
    to_image(size, &out)
}

pub fn make_galaxy(size: u16, seed: u32, arms: f32, twist: f32) -> Image {
    let s = size as f32;
    let mut out = vec![Px::CLEAR; size as usize * size as usize];
    for py in 0..size as usize {
        for px in 0..size as usize {
            let u = (px as f32 + 0.5) / s * 2.0 - 1.0;
            let v = (py as f32 + 0.5) / s * 2.0 - 1.0;
            let r = (u * u + v * v).sqrt();
            let idx = py * size as usize + px;
            if r >= 1.0 {
                out[idx] = Px {
                    rgb: vec3(0.8, 0.9, 1.0),
                    a: 0.0,
                };
                continue;
            }
            let theta = v.atan2(u);
            let phase = theta * arms - (r.max(0.02)).ln() * twist;
            let arm = (0.5 + 0.5 * phase.cos()).powf(2.5);
            let clumps = fbm(vec3(u * 7.0, v * 7.0, 3.0), 4, seed);
            let dust = smoothstep(0.55, 0.75, fbm(vec3(u * 9.0 + 4.0, v * 9.0, 8.0), 3, seed ^ 0x5)) * 0.5;
            let disk = (-r * 3.0).exp();
            let core = (-r * r * 55.0).exp() * 1.3;
            let mut dens = arm * disk * (0.5 + 0.9 * clumps) * (1.0 - dust) * 1.6 + core + disk * 0.12;
            let star = hash(px as i32, py as i32, 0, seed);
            if star > 0.9965 {
                dens += 0.9 * arm.max(0.2);
            }
            let fade = 1.0 - smoothstep(0.82, 1.0, r);
            let a = (dens * fade).clamp(0.0, 1.0);
            let col = mix3(vec3(1.0, 0.93, 0.78), vec3(0.62, 0.78, 1.0), (r * 1.8).clamp(0.0, 1.0));
            out[idx] = Px { rgb: col, a };
        }
    }
    to_image(size, &out)
}

pub fn make_asteroid(size: u16, seed: u32) -> Image {
    let s = size as f32;
    let radius = s * 0.40;
    let light = vec3(-0.55, -0.6, 0.58).normalize();
    let mut out = vec![Px::CLEAR; size as usize * size as usize];
    for py in 0..size as usize {
        for px in 0..size as usize {
            let dx = px as f32 + 0.5 - s * 0.5;
            let dy = py as f32 + 0.5 - s * 0.5;
            let d = (dx * dx + dy * dy).sqrt();
            let angle = dy.atan2(dx);
            let shape = radius
                * (0.72
                    + 0.28
                        * fbm(
                            vec3(angle.cos() * 1.4 + 3.0, angle.sin() * 1.4 + 3.0, seed as f32 * 0.37),
                            4,
                            seed,
                        ));
            let cover = (shape - d + 0.5).clamp(0.0, 1.0);
            let idx = py * size as usize + px;
            if cover <= 0.0 {
                out[idx] = Px {
                    rgb: vec3(0.4, 0.37, 0.35),
                    a: 0.0,
                };
                continue;
            }
            let nx = dx / shape;
            let ny = dy / shape;
            let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
            let bump = fbm(vec3(nx * 3.0 + 5.0, ny * 3.0 + 2.0, seed as f32 * 0.1), 4, seed ^ 0x44);
            let normal = vec3(nx + (bump - 0.5) * 0.5, ny + (bump - 0.5) * 0.5, nz).normalize();
            let lit = smoothstep(-0.1, 0.6, normal.dot(light));
            let base = mix3(vec3(0.32, 0.29, 0.27), vec3(0.62, 0.56, 0.5), bump);
            let shade = 0.1 + lit + crater_shade(nx, ny, seed, 7) * lit;
            out[idx] = Px {
                rgb: base * shade.max(0.05),
                a: cover,
            };
        }
    }
    to_image(size, &out)
}

// ---------------------------------------------------------------------------
// Elementi di sfondo per settore e livello (compatibili con Background)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    Planet,
    Galaxy,
    Asteroid,
}

#[derive(Clone, Copy)]
pub struct SectorPalette {
    pub sky: Color,
    pub star_tint: Color,
}

impl Default for SectorPalette {
    fn default() -> Self {
        Self {
            sky: Color::new(0.01, 0.015, 0.06, 1.0),
            star_tint: WHITE,
        }
    }
}

pub struct NebulaPatch {
    pub pos: Vec2,
    pub radius: f32,
    pub color: Color,
    pub seed: u32,
}

pub struct CelBody {
    pub kind: BodyKind,
    pub planet_kind: PlanetKind,
    pub seed: u32,
    pub pos: Vec2,
    pub speed: f32,
    pub radius: f32,
    pub color: Color,
    pub angle: f32,
    pub spin: f32,
    pub galaxy_arms: f32,
    pub galaxy_twist: f32,
}

impl CelBody {
    pub fn update(&mut self, dt: f32, w: f32, h: f32) {
        self.pos.y += self.speed * dt;
        self.angle += self.spin * dt;
        if self.pos.y - self.radius > h {
            self.pos.y = -self.radius;
            self.pos.x = ((self.pos.x * 1.43 + 211.0) % w.max(1.0)).abs();
        }
    }
}

pub struct SectorSpec {
    pub palette: SectorPalette,
    pub nebulae: Vec<NebulaPatch>,
    pub bodies: Vec<CelBody>,
}

fn planet_for_level(base: PlanetKind, sector: usize, level_num: u32) -> PlanetKind {
    const POOL: [PlanetKind; 7] = [
        PlanetKind::Terran,
        PlanetKind::Desert,
        PlanetKind::Ice,
        PlanetKind::Lava,
        PlanetKind::Gas,
        PlanetKind::RingedGas,
        PlanetKind::Violet,
    ];
    let step = level_num.saturating_sub(1) as usize;
    if step == 0 {
        return base;
    }
    let start = POOL.iter().position(|&k| k == base).unwrap_or(0);
    POOL[(start + step * 2 + sector) % POOL.len()]
}

fn galaxy_params(sector: usize, level_num: u32) -> (f32, f32) {
    let step = level_num.saturating_sub(1);
    let arms = [2.0_f32, 3.0, 4.0][((step as usize) + sector) % 3];
    let twist = 2.6 + (((step.wrapping_mul(17) ^ (sector as u32).wrapping_mul(31)) % 19) as f32) * 0.14;
    (arms, twist)
}

pub fn sector_spec(sector: usize, level_num: u32) -> SectorSpec {
    let s = sector as u32;
    let lvl = level_num.max(1);
    let mix = s.wrapping_mul(100_003).wrapping_add(lvl.wrapping_mul(7_919));

    let (sky, star_tint, neb_col, p1, _p2, base_planet) = match sector {
        0 => (
            Color::new(0.01, 0.02, 0.07, 1.0),
            Color::new(0.85, 0.95, 1.0, 1.0),
            Color::new(0.22, 0.55, 1.0, 0.24),
            Color::new(0.85, 0.92, 1.0, 0.65),
            Color::new(0.55, 0.78, 1.0, 1.0),
            PlanetKind::Terran,
        ),
        1 => (
            Color::new(0.03, 0.015, 0.06, 1.0),
            Color::new(1.0, 0.85, 1.0, 1.0),
            Color::new(0.75, 0.35, 0.95, 0.26),
            Color::new(0.95, 0.82, 1.0, 0.65),
            Color::new(0.85, 0.55, 0.95, 1.0),
            PlanetKind::RingedGas,
        ),
        2 => (
            Color::new(0.01, 0.035, 0.05, 1.0),
            Color::new(0.8, 1.0, 0.95, 1.0),
            Color::new(0.2, 0.82, 0.72, 0.24),
            Color::new(0.8, 1.0, 0.95, 0.65),
            Color::new(0.95, 0.82, 0.55, 1.0),
            PlanetKind::Ice,
        ),
        3 => (
            Color::new(0.01, 0.01, 0.04, 1.0),
            Color::new(0.82, 0.86, 1.0, 1.0),
            Color::new(0.4, 0.48, 0.95, 0.22),
            Color::new(0.85, 0.88, 1.0, 0.65),
            Color::new(0.65, 0.85, 1.0, 1.0),
            PlanetKind::Violet,
        ),
        4 => (
            Color::new(0.05, 0.01, 0.02, 1.0),
            Color::new(1.0, 0.8, 0.75, 1.0),
            Color::new(1.0, 0.35, 0.2, 0.25),
            Color::new(1.0, 0.85, 0.75, 0.65),
            Color::new(1.0, 0.55, 0.2, 1.0),
            PlanetKind::Lava,
        ),
        _ => (
            Color::new(0.03, 0.01, 0.05, 1.0),
            Color::new(1.0, 0.78, 0.98, 1.0),
            Color::new(0.9, 0.3, 0.75, 0.26),
            Color::new(1.0, 0.85, 0.98, 0.65),
            Color::new(0.4, 0.95, 0.9, 1.0),
            PlanetKind::Gas,
        ),
    };

    let planet_kind = planet_for_level(base_planet, sector, lvl);
    let secondary_planet = planet_for_level(base_planet, sector + 2, lvl + 1);
    let (arms, twist) = galaxy_params(sector, lvl);

    let nebulae = vec![
        NebulaPatch {
            pos: vec2(170.0, 220.0),
            radius: 210.0,
            color: neb_col,
            seed: 1000 + mix.wrapping_mul(37),
        },
        NebulaPatch {
            pos: vec2(520.0, 560.0),
            radius: 250.0,
            color: Color::new(neb_col.r, neb_col.g, neb_col.b, neb_col.a * 0.85),
            seed: 2000 + mix.wrapping_mul(73),
        },
    ];

    let mut bodies = vec![
        CelBody {
            kind: BodyKind::Galaxy,
            planet_kind,
            seed: 3000 + mix.wrapping_mul(101),
            pos: vec2(540.0, 190.0),
            speed: 14.0,
            radius: 135.0,
            color: p1,
            angle: -0.35 + (lvl as f32 * 0.27),
            spin: 0.02,
            galaxy_arms: arms,
            galaxy_twist: twist,
        },
        CelBody {
            kind: BodyKind::Planet,
            planet_kind: secondary_planet,
            seed: 4000 + mix.wrapping_mul(131),
            pos: vec2(150.0, 440.0),
            speed: 28.0,
            radius: 62.0,
            color: WHITE,
            angle: 0.0,
            spin: 0.0,
            galaxy_arms: 2.0,
            galaxy_twist: 3.6,
        },
    ];

    if sector == 1 || lvl % 2 == 0 {
        for i in 0..4 {
            bodies.push(CelBody {
                kind: BodyKind::Asteroid,
                planet_kind: PlanetKind::Moon,
                seed: 5000 + mix.wrapping_mul(59) + i as u32 * 97,
                pos: vec2(110.0 + i as f32 * 160.0, 120.0 + i as f32 * 150.0),
                speed: 42.0 + i as f32 * 7.0,
                radius: 20.0 + (i % 2) as f32 * 8.0,
                color: WHITE,
                angle: i as f32 * 0.8 + lvl as f32 * 0.3,
                spin: if i % 2 == 0 { 0.6 } else { -0.5 },
                galaxy_arms: 2.0,
                galaxy_twist: 3.6,
            });
        }
    }

    SectorSpec {
        palette: SectorPalette { sky, star_tint },
        nebulae,
        bodies,
    }
}
