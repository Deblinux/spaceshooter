//! Grafica 2D delle navicelle, disegnata interamente via codice.
//! I nemici avanzano verso il basso: muso verso il basso, motori in alto.

use macroquad::prelude::*;

use crate::entities::{flash_color, EnemyKind};

const ENEMY_DRAW_SCALE: f32 = 1.3;

/// Fiamma di un propulsore: `dir` = +1 verso il basso, -1 verso l'alto.
fn engine_flame(x: f32, y: f32, width: f32, len: f32, dir: f32, tint: Color) {
    flame(x, y, width, len, dir, tint, Color::new(1.0, 0.95, 0.75, 0.9));
}

/// Fiamma a tre strati: alone, corpo colorato e nucleo caldo.
fn flame(x: f32, y: f32, width: f32, len: f32, dir: f32, tint: Color, core: Color) {
    draw_circle(x, y + dir * len * 0.2, width * 1.8, Color::new(tint.r, tint.g, tint.b, 0.2));
    draw_triangle(
        vec2(x - width, y),
        vec2(x + width, y),
        vec2(x, y + dir * len),
        Color::new(tint.r, tint.g, tint.b, 0.65),
    );
    draw_triangle(
        vec2(x - width * 0.5, y),
        vec2(x + width * 0.5, y),
        vec2(x, y + dir * len * 0.62),
        core,
    );
}

/// Cabina luminosa con alone.
fn cockpit(x: f32, y: f32, r: f32, color: Color, flash: f32) {
    draw_circle(x, y, r * 1.8, Color::new(color.r, color.g, color.b, 0.22));
    draw_circle(x, y, r, flash_color(color, flash));
    draw_circle(x - r * 0.3, y - r * 0.3, r * 0.35, Color::new(1.0, 1.0, 1.0, 0.85));
}

/// Disegna un nemico. `charge` (0..1) indica quanto manca al prossimo sparo
/// (le torrette si illuminano); `age` anima luci e fiamme.
pub fn draw_enemy(
    kind: EnemyKind,
    pos: Vec2,
    flash: f32,
    age: f32,
    charge: f32,
    hp: i32,
    heading: Vec2,
) {
    // La grafica e' un po' piu' grande della hitbox: piu' dettaglio visibile.
    let r = kind.radius() * ENEMY_DRAW_SCALE;
    match kind {
        EnemyKind::Drone => draw_drone(pos, r, flash, age),
        EnemyKind::Zigzag => draw_fighter(pos, r, flash, age, charge),
        EnemyKind::Kamikaze => draw_kamikaze(pos, r, flash, age, heading),
        EnemyKind::Raider => draw_raider(pos, r, flash, age, heading),
        EnemyKind::Cruiser => draw_cruiser(pos, r, flash, age, charge, hp),
        EnemyKind::Vanguard => draw_vanguard(pos, r, flash, age, charge, heading),
        EnemyKind::Artillery => draw_artillery(pos, r, flash, age, charge, hp),
    }
}

fn blink(age: f32, phase: f32) -> bool {
    (age * 6.0 + phase).sin() > 0.2
}

fn draw_drone(p: Vec2, r: f32, flash: f32, age: f32) {
    let (x, y) = (p.x, p.y);
    let hull = |c: Color| flash_color(c, flash);
    let red = hull(Color::new(0.85, 0.2, 0.22, 1.0));
    let red_hi = hull(Color::new(1.0, 0.5, 0.42, 1.0));
    let dark = hull(Color::new(0.33, 0.06, 0.12, 1.0));
    let flick = 0.8 + 0.2 * (age * 40.0).sin();

    for s in [-1.0_f32, 1.0] {
        engine_flame(
            x + s * r * 0.38,
            y - r * 0.85,
            r * 0.16,
            r * 0.8 * flick,
            -1.0,
            Color::new(1.0, 0.4, 0.2, 1.0),
        );
    }
    for s in [-1.0_f32, 1.0] {
        // ali a freccia: pannello scuro + pannello colorato
        draw_triangle(
            vec2(x + s * r * 1.3, y - r * 0.6),
            vec2(x + s * r * 0.25, y - r * 0.95),
            vec2(x + s * r * 0.25, y + r * 0.25),
            dark,
        );
        draw_triangle(
            vec2(x + s * r * 1.05, y - r * 0.5),
            vec2(x + s * r * 0.3, y - r * 0.75),
            vec2(x + s * r * 0.3, y + r * 0.05),
            red,
        );
        let light = if blink(age, s) {
            WHITE
        } else {
            Color::new(0.5, 0.05, 0.05, 1.0)
        };
        draw_circle(x + s * r * 1.28, y - r * 0.58, r * 0.09, light);
    }
    // fuselage bicolore
    let nose = vec2(x, y + r * 1.2);
    let top = vec2(x, y - r * 0.95);
    draw_triangle(nose, vec2(x - r * 0.5, y - r * 0.15), top, red_hi);
    draw_triangle(nose, vec2(x + r * 0.5, y - r * 0.15), top, red);
    draw_line(x, y + r * 1.2, x, y - r * 0.95, 1.5, dark);
    cockpit(x, y + r * 0.15, r * 0.2, Color::new(0.45, 0.95, 1.0, 1.0), flash);
}

fn draw_fighter(p: Vec2, r: f32, flash: f32, age: f32, charge: f32) {
    let (x, y) = (p.x, p.y);
    let hull = |c: Color| flash_color(c, flash);
    let orange = hull(Color::new(1.0, 0.58, 0.15, 1.0));
    let orange_hi = hull(Color::new(1.0, 0.82, 0.4, 1.0));
    let dark = hull(Color::new(0.4, 0.17, 0.08, 1.0));
    let flick = 0.8 + 0.2 * (age * 37.0).sin();

    for s in [-1.0_f32, 1.0] {
        engine_flame(
            x + s * r * 0.55,
            y - r * 0.9,
            r * 0.17,
            r * 0.9 * flick,
            -1.0,
            Color::new(1.0, 0.5, 0.15, 1.0),
        );
    }
    for s in [-1.0_f32, 1.0] {
        // ala a freccia con bordo d'attacco chiaro
        draw_triangle(
            vec2(x + s * r * 1.65, y - r * 0.95),
            vec2(x + s * r * 0.3, y + r * 0.4),
            vec2(x + s * r * 0.3, y - r * 0.55),
            dark,
        );
        draw_triangle(
            vec2(x + s * r * 1.45, y - r * 0.8),
            vec2(x + s * r * 0.35, y + r * 0.3),
            vec2(x + s * r * 0.35, y - r * 0.4),
            orange,
        );
        draw_line(
            x + s * r * 1.65,
            y - r * 0.95,
            x + s * r * 0.3,
            y + r * 0.4,
            2.0,
            orange_hi,
        );
        // pilone con cannone e luce di estremita'
        draw_rectangle(x + s * r * 1.45 - 2.0, y - r * 0.9, 4.0, r * 0.9, dark);
        let glow = (0.3 + 0.7 * charge).clamp(0.0, 1.0);
        draw_circle(
            x + s * r * 1.45,
            y + r * 0.05,
            2.5 + 2.0 * charge,
            Color::new(1.0, 0.4 + 0.5 * glow, 0.2, 0.5 + 0.5 * glow),
        );
        let light = if blink(age, s + 1.0) { WHITE } else { dark };
        draw_circle(x + s * r * 1.63, y - r * 0.92, r * 0.08, light);
    }
    // fuselage allungato bicolore
    let nose = vec2(x, y + r * 1.15);
    draw_triangle(nose, vec2(x - r * 0.42, y - r * 0.1), vec2(x, y - r * 0.9), orange_hi);
    draw_triangle(nose, vec2(x + r * 0.42, y - r * 0.1), vec2(x, y - r * 0.9), orange);
    draw_rectangle(x - r * 0.3, y - r * 0.95, r * 0.6, r * 0.25, dark);
    draw_line(x, y + r * 1.15, x, y - r * 0.7, 1.5, dark);
    cockpit(x, y + r * 0.1, r * 0.22, Color::new(1.0, 0.9, 0.35, 1.0), flash);
}

/// Punto in coordinate locali (muso verso +y) ruotato nella direzione `h` (normalizzata).
fn local(p: Vec2, h: Vec2, lx: f32, ly: f32) -> Vec2 {
    vec2(p.x + lx * h.y + ly * h.x, p.y - lx * h.x + ly * h.y)
}

/// Fiamma orientata in una direzione qualsiasi (per le navi che ruotano).
fn flame_dir(base: Vec2, dir: Vec2, width: f32, len: f32, tint: Color, core: Color) {
    let perp = vec2(-dir.y, dir.x);
    draw_circle(
        base.x + dir.x * len * 0.2,
        base.y + dir.y * len * 0.2,
        width * 1.8,
        Color::new(tint.r, tint.g, tint.b, 0.2),
    );
    draw_triangle(
        base + perp * width,
        base - perp * width,
        base + dir * len,
        Color::new(tint.r, tint.g, tint.b, 0.65),
    );
    draw_triangle(
        base + perp * width * 0.5,
        base - perp * width * 0.5,
        base + dir * len * 0.62,
        core,
    );
}

fn draw_kamikaze(p: Vec2, r: f32, flash: f32, age: f32, heading: Vec2) {
    let h = heading.try_normalize().unwrap_or(Vec2::Y);
    let pt = |lx: f32, ly: f32| local(p, h, lx * r, ly * r);
    let hull = |c: Color| flash_color(c, flash);
    let white = hull(Color::new(0.95, 0.9, 0.9, 1.0));
    let red = hull(Color::new(0.95, 0.2, 0.3, 1.0));
    let dark = hull(Color::new(0.35, 0.05, 0.1, 1.0));
    let pulse = 0.5 + 0.5 * (age * 14.0).sin();

    // allarme: anello pulsante prima dello scatto
    if age < 0.7 {
        draw_circle_lines(
            p.x,
            p.y,
            r * (1.6 + 0.4 * pulse),
            2.0,
            Color::new(1.0, 0.3, 0.3, 0.8),
        );
    }
    flame_dir(
        pt(0.0, -0.8),
        -h,
        r * 0.3,
        r * (1.1 + 0.4 * pulse),
        Color::new(1.0, 0.3, 0.3, 1.0),
        Color::new(1.0, 0.95, 0.75, 0.9),
    );
    // pinne di coda
    for s in [-1.0_f32, 1.0] {
        draw_triangle(pt(s * 0.95, -0.85), pt(s * 0.3, -0.9), pt(s * 0.35, 0.1), dark);
    }
    // corpo a dardo bicolore
    let tip = pt(0.0, 1.35);
    draw_triangle(tip, pt(-0.55, -0.55), pt(0.0, -0.85), white);
    draw_triangle(tip, pt(0.55, -0.55), pt(0.0, -0.85), red);
    draw_triangle(pt(0.0, 0.9), pt(-0.18, -0.3), pt(0.18, -0.3), dark);
    // nucleo incandescente
    let c = pt(0.0, -0.1);
    draw_circle(c.x, c.y, r * 0.5, Color::new(1.0, 0.3, 0.3, 0.25 + 0.2 * pulse));
    draw_circle(c.x, c.y, r * 0.22, Color::new(1.0, 0.75, 0.6, 1.0));
}

/// Intercettore: sagoma sottile con ali spazzate all'indietro, orientata lungo la rotta.
fn draw_raider(p: Vec2, r: f32, flash: f32, age: f32, heading: Vec2) {
    let h = heading.try_normalize().unwrap_or(Vec2::Y);
    let pt = |lx: f32, ly: f32| local(p, h, lx * r, ly * r);
    let hull = |c: Color| flash_color(c, flash);
    let teal = hull(Color::new(0.2, 0.8, 0.55, 1.0));
    let teal_hi = hull(Color::new(0.55, 1.0, 0.8, 1.0));
    let dark = hull(Color::new(0.04, 0.25, 0.2, 1.0));
    let flick = 0.8 + 0.2 * (age * 42.0).sin();

    for s in [-1.0_f32, 1.0] {
        flame_dir(
            pt(s * 0.3, -0.85),
            -h,
            r * 0.16,
            r * 1.1 * flick,
            Color::new(0.3, 1.0, 0.7, 1.0),
            Color::new(0.9, 1.0, 0.9, 0.9),
        );
    }
    for s in [-1.0_f32, 1.0] {
        draw_triangle(pt(s * 1.55, -0.85), pt(s * 0.3, 0.55), pt(s * 0.3, -0.4), dark);
        draw_triangle(pt(s * 1.35, -0.7), pt(s * 0.35, 0.4), pt(s * 0.35, -0.3), teal);
        draw_line(
            pt(s * 1.55, -0.85).x,
            pt(s * 1.55, -0.85).y,
            pt(s * 0.3, 0.55).x,
            pt(s * 0.3, 0.55).y,
            1.5,
            teal_hi,
        );
        let light = pt(s * 1.5, -0.8);
        draw_circle(
            light.x,
            light.y,
            r * 0.08,
            if blink(age, s) { WHITE } else { dark },
        );
    }
    let nose = pt(0.0, 1.4);
    draw_triangle(nose, pt(-0.35, -0.2), pt(0.0, -0.9), teal_hi);
    draw_triangle(nose, pt(0.35, -0.2), pt(0.0, -0.9), teal);
    let ridge_a = pt(0.0, 1.4);
    let ridge_b = pt(0.0, -0.9);
    draw_line(ridge_a.x, ridge_a.y, ridge_b.x, ridge_b.y, 1.5, dark);
    let c = pt(0.0, 0.3);
    draw_circle(c.x, c.y, r * 0.34, Color::new(1.0, 0.9, 0.4, 0.22));
    draw_circle(c.x, c.y, r * 0.18, hull(Color::new(1.0, 0.92, 0.45, 1.0)));
    draw_circle(c.x - r * 0.04, c.y - r * 0.04, r * 0.06, WHITE);
}

fn draw_cruiser(p: Vec2, r: f32, flash: f32, age: f32, charge: f32, hp: i32) {
    let (x, y) = (p.x, p.y);
    let hull = |c: Color| flash_color(c, flash);
    let purple = hull(Color::new(0.6, 0.35, 0.85, 1.0));
    let purple_hi = hull(Color::new(0.8, 0.6, 1.0, 1.0));
    let dark = hull(Color::new(0.2, 0.1, 0.32, 1.0));
    let steel = hull(Color::new(0.45, 0.45, 0.55, 1.0));
    let flick = 0.8 + 0.2 * (age * 33.0).sin();

    // motori in linea
    for i in -1..=1 {
        let ex = x + i as f32 * r * 0.55;
        draw_rectangle(ex - r * 0.17, y - r * 1.0, r * 0.34, r * 0.3, dark);
        engine_flame(
            ex,
            y - r * 1.0,
            r * 0.15,
            r * 0.7 * flick,
            -1.0,
            Color::new(0.6, 0.5, 1.0, 1.0),
        );
    }
    // pinne laterali
    for s in [-1.0_f32, 1.0] {
        draw_triangle(
            vec2(x + s * r * 1.5, y - r * 0.1),
            vec2(x + s * r * 0.8, y - r * 0.8),
            vec2(x + s * r * 0.8, y + r * 0.55),
            dark,
        );
        draw_triangle(
            vec2(x + s * r * 1.3, y - r * 0.05),
            vec2(x + s * r * 0.85, y - r * 0.55),
            vec2(x + s * r * 0.85, y + r * 0.4),
            purple,
        );
        draw_circle(
            x + s * r * 1.42,
            y - r * 0.08,
            r * 0.06,
            if blink(age, s) { WHITE } else { dark },
        );
    }
    // prua
    draw_triangle(
        vec2(x - r * 0.5, y + r * 0.7),
        vec2(x + r * 0.5, y + r * 0.7),
        vec2(x, y + r * 1.3),
        steel,
    );
    // scafo: corazza scura + piastra chiara + nervature
    draw_poly(x, y, 6, r, 30.0, dark);
    draw_poly(x, y, 6, r * 0.88, 30.0, purple);
    draw_poly(x, y - r * 0.12, 6, r * 0.6, 30.0, purple_hi);
    for k in 0..6 {
        let a = (k as f32 * 60.0 + 30.0).to_radians();
        draw_line(
            x,
            y,
            x + a.cos() * r * 0.88,
            y + a.sin() * r * 0.88,
            1.0,
            dark,
        );
    }
    // torrette: si illuminano poco prima dello sparo
    for s in [-1.0_f32, 1.0] {
        let (tx, ty) = (x + s * r * 0.55, y + r * 0.35);
        draw_circle(tx, ty, r * 0.2, steel);
        draw_rectangle(tx - 2.0, ty, 4.0, r * 0.45, dark);
        if charge > 0.0 {
            draw_circle(
                tx,
                ty + r * 0.45,
                3.0 + 4.0 * charge,
                Color::new(1.0, 0.5, 0.2, 0.5 + 0.5 * charge),
            );
        }
    }
    // plancia illuminata e nucleo
    draw_rectangle(
        x - r * 0.32,
        y - r * 0.2,
        r * 0.64,
        r * 0.16,
        Color::new(0.55, 0.95, 1.0, 0.95),
    );
    let pulse = 0.5 + 0.5 * (age * 5.0).sin();
    draw_circle(x, y + r * 0.1, r * 0.2, Color::new(1.0, 0.3, 0.3, 0.25 + 0.2 * pulse));
    draw_circle(x, y + r * 0.1, r * 0.1, Color::new(1.0, 0.45, 0.4, 1.0));

    let max = EnemyKind::Cruiser.max_hp();
    if hp < max {
        let w = r * 2.0;
        draw_rectangle(x - r, y - r - 14.0, w, 4.0, DARKGRAY);
        draw_rectangle(
            x - r,
            y - r - 14.0,
            w * hp.max(0) as f32 / max as f32,
            4.0,
            GREEN,
        );
    }
}

/// Caccia d'avanguardia: ali a delta rovesciate e doppia salva mirata.
fn draw_vanguard(p: Vec2, r: f32, flash: f32, age: f32, charge: f32, heading: Vec2) {
    let h = heading.try_normalize().unwrap_or(Vec2::Y);
    let pt = |lx: f32, ly: f32| local(p, h, lx * r, ly * r);
    let hull = |c: Color| flash_color(c, flash);
    let cyan = hull(Color::new(0.2, 0.72, 1.0, 1.0));
    let cyan_hi = hull(Color::new(0.65, 0.92, 1.0, 1.0));
    let dark = hull(Color::new(0.08, 0.2, 0.36, 1.0));
    let flick = 0.82 + 0.18 * (age * 39.0).sin();

    for s in [-1.0_f32, 1.0] {
        flame_dir(
            pt(s * 0.42, -0.85),
            -h,
            r * 0.16,
            r * 0.95 * flick,
            Color::new(0.35, 0.8, 1.0, 1.0),
            Color::new(0.9, 0.98, 1.0, 0.95),
        );
        draw_triangle(pt(s * 1.5, 0.35), pt(s * 0.3, -0.85), pt(s * 0.3, 0.45), dark);
        draw_triangle(pt(s * 1.32, 0.25), pt(s * 0.35, -0.65), pt(s * 0.35, 0.35), cyan);
        draw_line(
            pt(s * 1.5, 0.35).x,
            pt(s * 1.5, 0.35).y,
            pt(s * 0.3, -0.85).x,
            pt(s * 0.3, -0.85).y,
            1.8,
            cyan_hi,
        );
        let gun = pt(s * 1.1, 0.25);
        draw_circle(
            gun.x,
            gun.y,
            (2.2 + 3.0 * charge) * r * 0.06,
            Color::new(1.0, 0.45, 0.85, 0.45 + 0.55 * charge),
        );
    }

    let nose = pt(0.0, 1.3);
    draw_triangle(nose, pt(-0.42, -0.2), pt(0.0, -0.9), cyan_hi);
    draw_triangle(nose, pt(0.42, -0.2), pt(0.0, -0.9), cyan);
    let c = pt(0.0, 0.2);
    cockpit(c.x, c.y, r * 0.2, Color::new(1.0, 0.55, 0.9, 1.0), flash);
}

/// Artiglieria pesante: scafo largo a scudo con batterie a ventaglio.
fn draw_artillery(p: Vec2, r: f32, flash: f32, age: f32, charge: f32, hp: i32) {
    let (x, y) = (p.x, p.y);
    let hull = |c: Color| flash_color(c, flash);
    let rose = hull(Color::new(0.95, 0.28, 0.65, 1.0));
    let rose_hi = hull(Color::new(1.0, 0.65, 0.85, 1.0));
    let dark = hull(Color::new(0.32, 0.08, 0.22, 1.0));
    let steel = hull(Color::new(0.55, 0.52, 0.62, 1.0));
    let flick = 0.8 + 0.2 * (age * 35.0).sin();

    for s in [-1.0_f32, 0.0, 1.0] {
        engine_flame(
            x + s * r * 0.52,
            y - r * 0.95,
            r * 0.16,
            r * 0.75 * flick,
            -1.0,
            Color::new(1.0, 0.45, 0.75, 1.0),
        );
    }

    // ali-scudo larghe
    for s in [-1.0_f32, 1.0] {
        draw_triangle(
            vec2(x + s * r * 1.6, y + r * 0.35),
            vec2(x + s * r * 0.4, y - r * 0.9),
            vec2(x + s * r * 0.4, y + r * 0.65),
            dark,
        );
        draw_triangle(
            vec2(x + s * r * 1.4, y + r * 0.25),
            vec2(x + s * r * 0.45, y - r * 0.7),
            vec2(x + s * r * 0.45, y + r * 0.5),
            rose,
        );
        let bx = x + s * r * 0.85;
        let by = y + r * 0.35;
        draw_rectangle(bx - 3.0, by, 6.0, r * 0.55, steel);
        if charge > 0.0 {
            draw_circle(
                bx,
                by + r * 0.55,
                3.0 + 4.5 * charge,
                Color::new(1.0, 0.6, 0.25, 0.5 + 0.5 * charge),
            );
        }
    }

    draw_poly(x, y, 8, r * 0.92, 22.5, dark);
    draw_poly(x, y, 8, r * 0.8, 22.5, rose);
    draw_poly(x, y - r * 0.08, 8, r * 0.52, 22.5, rose_hi);
    cockpit(x, y + r * 0.1, r * 0.22, Color::new(1.0, 0.9, 0.45, 1.0), flash);

    let max = EnemyKind::Artillery.max_hp();
    if hp < max {
        let w = r * 2.0;
        draw_rectangle(x - r, y - r - 14.0, w, 4.0, DARKGRAY);
        draw_rectangle(
            x - r,
            y - r - 14.0,
            w * hp.max(0) as f32 / max as f32,
            4.0,
            ORANGE,
        );
    }
}

// ---------------------------------------------------------------------------
// Giocatore
// ---------------------------------------------------------------------------

/// Navicella del giocatore: muso in alto, propulsori animati, dettagli che
/// crescono col livello dell'arma.
pub fn draw_player(pos: Vec2, weapon_level: u8, overdrive: bool) {
    let k = 1.25_f32; // scala della grafica (la hitbox resta piccola)
    let t = get_time() as f32;
    let pt = |dx: f32, dy: f32| vec2(pos.x + dx * k, pos.y + dy * k);
    let blue = Color::new(0.3, 0.72, 1.0, 1.0);
    let blue_hi = Color::new(0.6, 0.88, 1.0, 1.0);
    let navy = Color::new(0.08, 0.22, 0.45, 1.0);
    let steel = Color::new(0.75, 0.8, 0.9, 1.0);
    let boost: f32 = if overdrive { 1.5 } else { 1.0 };
    let tint = if overdrive {
        Color::new(1.0, 0.6, 0.2, 1.0)
    } else {
        Color::new(0.3, 0.6, 1.0, 1.0)
    };
    let core = Color::new(0.85, 0.95, 1.0, 0.95);

    // propulsori animati (due principali + piccole fiamme laterali)
    for (i, dx) in [-6.5_f32, 6.5].iter().enumerate() {
        let flick = 0.75 + 0.25 * (t * 45.0 + i as f32 * 2.0).sin() + 0.12 * (t * 91.0).sin();
        let e = pt(*dx, 15.0);
        flame(
            e.x,
            e.y,
            3.6 * k * boost.min(1.25),
            24.0 * k * flick * boost,
            1.0,
            tint,
            core,
        );
    }
    for s in [-1.0_f32, 1.0] {
        let flick = 0.7 + 0.3 * (t * 60.0 + s).sin();
        let e = pt(s * 17.0, 15.0);
        flame(e.x, e.y, 1.8 * k, 11.0 * k * flick * boost, 1.0, tint, core);
    }

    // ali a freccia bicolori
    for s in [-1.0_f32, 1.0] {
        let (a, b, c) = (pt(s * 23.0, 17.0), pt(s * 7.0, -5.0), pt(s * 7.0, 15.0));
        draw_triangle(a, b, c, navy);
        draw_triangle(pt(s * 20.0, 14.0), pt(s * 8.0, -2.0), pt(s * 8.0, 12.0), blue);
        draw_line(a.x, a.y, b.x, b.y, 1.5, blue_hi);
        // cannoni alari: aumentano con il livello dell'arma
        if weapon_level >= 2 {
            let g = pt(s * 14.0, -2.0);
            draw_rectangle(g.x - 1.5 * k, g.y, 3.0 * k, 12.0 * k, steel);
            draw_circle(g.x, g.y, 2.0 * k, WHITE);
        }
        if weapon_level >= 3 {
            let g = pt(s * 19.0, 4.0);
            draw_rectangle(g.x - 1.2 * k, g.y, 2.4 * k, 9.0 * k, steel);
        }
    }

    // fusoliera bicolore
    let nose = pt(0.0, -25.0);
    draw_triangle(nose, pt(-9.0, -1.0), pt(-9.5, 16.0), blue_hi);
    draw_triangle(nose, pt(9.0, -1.0), pt(9.5, 16.0), blue);
    draw_triangle(nose, pt(-9.5, 16.0), pt(9.5, 16.0), blue);
    draw_triangle(nose, pt(-4.0, -5.0), pt(4.0, -5.0), blue_hi);
    let r = pt(-5.0, 10.0);
    draw_rectangle(r.x, r.y, 10.0 * k, 6.0 * k, navy);

    // cannone al plasma sul muso (livello massimo)
    if weapon_level >= 4 {
        let pulse = 0.5 + 0.5 * (t * 8.0).sin();
        let n = pt(0.0, -24.0);
        draw_circle(
            n.x,
            n.y,
            (5.0 + 2.0 * pulse) * k,
            Color::new(0.3, 0.95, 1.0, 0.35),
        );
        draw_circle(n.x, n.y, 2.6 * k, Color::new(0.6, 1.0, 1.0, 1.0));
    }

    // cabina di vetro con riflesso
    let c = pt(0.0, -5.0);
    draw_circle(c.x, c.y, 6.0 * k, navy);
    draw_circle(c.x, c.y, 4.6 * k, Color::new(0.45, 0.9, 1.0, 1.0));
    draw_circle(
        c.x - 1.6 * k,
        c.y - 1.6 * k,
        1.6 * k,
        Color::new(1.0, 1.0, 1.0, 0.9),
    );
}

/// Icona ridotta per l'indicatore delle vite nell'HUD.
pub fn draw_player_icon(x: f32, y: f32) {
    let blue = Color::new(0.3, 0.72, 1.0, 1.0);
    draw_triangle(
        vec2(x - 11.0, y + 9.0),
        vec2(x - 3.0, y - 2.0),
        vec2(x - 3.0, y + 8.0),
        blue,
    );
    draw_triangle(
        vec2(x + 11.0, y + 9.0),
        vec2(x + 3.0, y - 2.0),
        vec2(x + 3.0, y + 8.0),
        blue,
    );
    draw_triangle(
        vec2(x, y - 11.0),
        vec2(x - 5.0, y + 9.0),
        vec2(x + 5.0, y + 9.0),
        Color::new(0.6, 0.88, 1.0, 1.0),
    );
    draw_circle(x, y - 1.0, 2.2, Color::new(0.1, 0.25, 0.5, 1.0));
}
