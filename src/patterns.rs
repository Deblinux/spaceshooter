//! Generatori riutilizzabili di pattern di proiettili nemici.

use macroquad::prelude::*;

use crate::entities::Bullet;

// Colori ad alto contrasto sullo sfondo scuro, distinti dai colpi del giocatore (gialli).
pub const BULLET_ORANGE: Color = Color::new(1.0, 0.45, 0.1, 1.0);
pub const BULLET_MAGENTA: Color = Color::new(1.0, 0.2, 0.8, 1.0);
pub const BULLET_LIME: Color = Color::new(0.55, 1.0, 0.25, 1.0);
pub const BULLET_RED: Color = Color::new(1.0, 0.25, 0.35, 1.0);

/// Parametri di un singolo proiettile.
#[derive(Clone, Copy)]
pub struct Shot {
    pub speed: f32,
    pub radius: f32,
    pub color: Color,
}

impl Shot {
    pub const fn new(speed: f32, radius: f32, color: Color) -> Self {
        Self { speed, radius, color }
    }
}

/// Decrementa un timer; restituisce `true` (e lo riarma) quando scade.
pub fn tick(timer: &mut f32, dt: f32, interval: f32) -> bool {
    *timer -= dt;
    if *timer <= 0.0 {
        *timer = interval;
        true
    } else {
        false
    }
}

/// Angolo (radianti) della direzione da `from` verso `to`.
pub fn angle_to(from: Vec2, to: Vec2) -> f32 {
    let d = to - from;
    d.y.atan2(d.x)
}

fn fire(out: &mut Vec<Bullet>, origin: Vec2, angle: f32, shot: Shot) {
    out.push(Bullet::new(
        origin,
        vec2(angle.cos(), angle.sin()) * shot.speed,
        shot.radius,
        shot.color,
    ));
}

/// Ventaglio: `count` proiettili distribuiti su un arco di `arc` radianti
/// centrato su `center_angle`.
pub fn spread(out: &mut Vec<Bullet>, origin: Vec2, center_angle: f32, count: usize, arc: f32, shot: Shot) {
    if count <= 1 {
        fire(out, origin, center_angle, shot);
        return;
    }
    let step = arc / (count - 1) as f32;
    let start = center_angle - arc * 0.5;
    for i in 0..count {
        fire(out, origin, start + step * i as f32, shot);
    }
}

/// Anello radiale (nova): `count` proiettili equidistanti a 360 gradi.
pub fn ring(out: &mut Vec<Bullet>, origin: Vec2, count: usize, start_angle: f32, shot: Shot) {
    let step = std::f32::consts::TAU / count.max(1) as f32;
    for i in 0..count {
        fire(out, origin, start_angle + step * i as f32, shot);
    }
}

/// Raffica mirata: `count` proiettili nella stessa direzione (verso `target`)
/// con velocita' crescente, cosi' formano una fila.
pub fn aimed_burst(
    out: &mut Vec<Bullet>,
    origin: Vec2,
    target: Vec2,
    count: usize,
    speed_step: f32,
    shot: Shot,
) {
    let angle = angle_to(origin, target);
    for i in 0..count {
        let s = Shot {
            speed: shot.speed + speed_step * i as f32,
            ..shot
        };
        fire(out, origin, angle, s);
    }
}

/// Emettitore a spirale rotante: ad ogni scatto spara `arms` bracci e ruota di `spin` radianti.
pub struct SpiralEmitter {
    angle: f32,
    spin: f32,
    arms: usize,
    interval: f32,
    timer: f32,
}

impl SpiralEmitter {
    pub fn new(arms: usize, spin: f32, interval: f32) -> Self {
        Self {
            angle: 0.0,
            spin,
            arms,
            interval,
            timer: interval,
        }
    }

    pub fn update(&mut self, dt: f32, origin: Vec2, shot: Shot, out: &mut Vec<Bullet>) {
        if tick(&mut self.timer, dt, self.interval) {
            ring(out, origin, self.arms, self.angle, shot);
            self.angle += self.spin;
        }
    }
}
