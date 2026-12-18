use macroquad::prelude::*;

use crate::audio::{Audio, Sfx};
use crate::background::Background;
use crate::boss::{Boss, BossHit, BossOutput, BossSpec};
use crate::entities::{
    circles_overlap, spawn_explosion, Bullet, Enemy, EnemyKind, Particle, Player, PlayerBullet,
    PlayerHit, PlayerShotKind, Star, FLASH_TIME, MAX_WEAPON_LEVEL, PLAYER_RADIUS,
};
use crate::levels::{
    build_level, level_note, style_of, threat_fraction, threat_label, LevelConfig, BOSS_INTERVAL,
    LEVEL_COUNT,
};
use crate::meteors::{MeteorEvent, MeteorField};
use crate::powerups::{drop_chance, PowerKind, PowerUp, POWERUP_RADIUS};
use crate::progress::{self, Progress};
use crate::sectors;

const TRANSITION_TIME: f32 = 3.0;
const BANNER_TIME: f32 = 2.5;
const BOSS_WARNING_TIME: f32 = 2.5;
const LEVEL_BONUS: u32 = 500;
const MAX_BOSS_MINIONS: usize = 8;
const SHAKE_DECAY: f32 = 1.5;
const SHAKE_MAX_OFFSET: f32 = 14.0;

const COMBO_WINDOW: f32 = 2.5;
const COMBO_STEP: u32 = 5;
const MAX_MULTIPLIER: u32 = 8;

const EMP_DAMAGE: i32 = 8;
const EMP_BOSS_DAMAGE: i32 = 12;
const EMP_FX_TIME: f32 = 0.7;

const MAX_POWERUPS: usize = 5;
const NOTICE_TIME: f32 = 1.8;
const WEAPON_MAX_BONUS: u32 = 1000;
const BOMB_MAX_BONUS: u32 = 500;

#[derive(Clone, Copy, PartialEq, Eq)]
enum GameState {
    Menu,
    Playing,
    Paused,
    LevelTransition,
    GameOver,
    Victory,
}

pub struct Game {
    state: GameState,
    stars: Vec<Star>,
    bg: Background,
    player: Player,
    bullets: Vec<PlayerBullet>,
    enemy_bullets: Vec<Bullet>,
    enemies: Vec<Enemy>,
    meteors: MeteorField,
    particles: Vec<Particle>,
    powerups: Vec<PowerUp>,
    boss: Option<Boss>,
    boss_pending: Option<BossSpec>,
    boss_warning: Option<f32>,
    shake: f32,
    score: u32,
    combo: u32,
    combo_timer: f32,
    progress: Progress,
    saved_progress: Progress,
    menu_sector: usize,
    sector: usize,
    run_start_record: u32,
    save_failed: bool,
    emp_fx: f32,
    emp_pos: Vec2,
    notice: String,
    notice_timer: f32,
    level_num: u32,
    level: LevelConfig,
    level_time: f32,
    next_spawn: usize,
    transition_timer: f32,
    last_bonus: u32,
    audio: Audio,
    quit: bool,
}

fn confirm_pressed() -> bool {
    is_key_pressed(KeyCode::Enter)
        || is_key_pressed(KeyCode::KpEnter)
        || is_key_pressed(KeyCode::Space)
}

fn pause_pressed() -> bool {
    is_key_pressed(KeyCode::P) || is_key_pressed(KeyCode::Escape)
}

fn bomb_pressed() -> bool {
    is_key_pressed(KeyCode::X)
        || is_key_pressed(KeyCode::LeftShift)
        || is_key_pressed(KeyCode::RightShift)
}

fn draw_centered(text: &str, y: f32, size: f32, color: Color) {
    let dim = measure_text(text, None, size as u16, 1.0);
    draw_text(text, (screen_width() - dim.width) * 0.5, y, size, color);
}

fn sector_color(sector: usize) -> Color {
    match sector {
        0 => Color::new(0.4, 0.8, 1.0, 1.0),
        1 => Color::new(0.9, 0.5, 1.0, 1.0),
        2 => Color::new(0.4, 1.0, 0.8, 1.0),
        3 => Color::new(0.6, 0.65, 1.0, 1.0),
        4 => Color::new(1.0, 0.5, 0.3, 1.0),
        _ => Color::new(1.0, 0.4, 0.9, 1.0),
    }
}

fn threat_color(frac: f32, alpha: f32) -> Color {
    let f = frac.clamp(0.0, 1.0);
    Color::new(
        0.2 + 0.8 * f.min(0.6) / 0.6,
        0.9 - 0.7 * ((f - 0.4).max(0.0) / 0.6),
        0.25,
        alpha,
    )
}

fn draw_threat_label(cx: f32, y: f32, level: u32, alpha: f32) {
    let frac = threat_fraction(level);
    let width = 220.0;
    let x = cx - width * 0.5;
    draw_rectangle(x, y, width, 10.0, Color::new(1.0, 1.0, 1.0, 0.12 * alpha));
    draw_rectangle(x, y, width * frac, 10.0, threat_color(frac, alpha));
    draw_rectangle_lines(x, y, width, 10.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.5 * alpha));
    draw_centered(
        &format!("MINACCIA {}", threat_label(level)),
        y + 30.0,
        22.0,
        threat_color(frac, alpha),
    );
}

fn draw_right(text: &str, right: f32, y: f32, size: f32, color: Color) {
    let dim = measure_text(text, None, size as u16, 1.0);
    draw_text(text, right - dim.width, y, size, color);
}

fn resolve_bullet_hits(
    bullets: &mut Vec<PlayerBullet>,
    enemies: &mut [Enemy],
    meteors: &mut MeteorField,
    boss: &mut Option<Boss>,
    particles: &mut Vec<Particle>,
    meteor_ev: &mut MeteorEvent,
) {
    bullets.retain(|b| {
        let spark = if b.kind == PlayerShotKind::Plasma {
            SKYBLUE
        } else {
            YELLOW
        };
        for e in enemies.iter_mut() {
            if e.hp > 0 && circles_overlap(b.pos, b.radius, e.pos, e.kind.radius()) {
                e.hp -= b.damage;
                e.flash = FLASH_TIME;
                spawn_explosion(particles, b.pos, spark, 3, 90.0);
                return false;
            }
        }
        if meteors.hit_by(b.pos, b.radius, b.damage, meteor_ev) {
            spawn_explosion(particles, b.pos, spark, 3, 90.0);
            return false;
        }
        if let Some(boss) = boss.as_mut() {
            if let Some(hit) = boss.hit_by(b.pos, b.radius, b.damage) {
                match hit {
                    BossHit::Shield => spawn_explosion(particles, b.pos, SKYBLUE, 3, 90.0),
                    BossHit::Core => {
                        spawn_explosion(particles, b.pos, GOLD, 8, 160.0);
                        spawn_explosion(particles, b.pos, WHITE, 4, 110.0);
                    }
                    BossHit::Hull | BossHit::Turret => {
                        spawn_explosion(particles, b.pos, spark, 3, 90.0);
                    }
                }
                return false;
            }
        }
        true
    });
}

impl Game {
    pub fn new(audio: Audio) -> Self {
        let mut stars = Vec::new();
        for (layer, count) in [(0, 70), (1, 40), (2, 20)] {
            for _ in 0..count {
                stars.push(Star::random(layer));
            }
        }
        let saved = progress::load();
        Self {
            state: GameState::Menu,
            stars,
            bg: Background::new(),
            player: Player::default(),
            bullets: Vec::new(),
            enemy_bullets: Vec::new(),
            enemies: Vec::new(),
            meteors: MeteorField::new(),
            particles: Vec::new(),
            powerups: Vec::new(),
            boss: None,
            boss_pending: None,
            boss_warning: None,
            shake: 0.0,
            score: 0,
            combo: 0,
            combo_timer: 0.0,
            progress: saved,
            saved_progress: saved,
            menu_sector: 0,
            sector: 0,
            run_start_record: saved.high_score,
            save_failed: false,
            emp_fx: 0.0,
            emp_pos: Vec2::ZERO,
            notice: String::new(),
            notice_timer: 0.0,
            level_num: 1,
            level: build_level(1),
            level_time: 0.0,
            next_spawn: 0,
            transition_timer: 0.0,
            last_bonus: 0,
            audio,
            quit: false,
        }
    }

    pub fn should_quit(&self) -> bool {
        self.quit
    }

    pub fn shutdown(&mut self) {
        self.commit_progress();
    }

    fn add_score(&mut self, points: u32) {
        self.score = self.score.saturating_add(points);
        self.progress.high_score = self.progress.high_score.max(self.score);
    }

    fn combo_multiplier(&self) -> u32 {
        (1 + self.combo / COMBO_STEP).min(MAX_MULTIPLIER)
    }

    fn register_kill(&mut self, base_points: u32) {
        let mult = self.combo_multiplier();
        let sector_bonus = sectors::score_multiplier(self.level_num);
        self.add_score(((base_points * mult) as f32 * sector_bonus).round() as u32);
        self.combo += 1;
        self.combo_timer = COMBO_WINDOW;
    }

    fn update_combo(&mut self, dt: f32) {
        if self.combo > 0 {
            self.combo_timer -= dt;
            if self.combo_timer <= 0.0 {
                self.combo = 0;
            }
        }
    }

    fn commit_progress(&mut self) {
        if self.progress == self.saved_progress {
            return;
        }
        match progress::save(&self.progress) {
            Ok(()) => {
                self.saved_progress = self.progress;
                self.save_failed = false;
            }
            Err(_) => self.save_failed = true,
        }
    }

    fn reach_level(&mut self, level: u32) {
        if level > self.progress.max_level {
            self.progress.max_level = level;
            self.commit_progress();
        }
    }

    fn unlocked(&self) -> usize {
        sectors::unlocked_sectors(self.progress.max_level)
    }

    fn apply_sector(&mut self, sector: usize) {
        self.sector = sector;
        self.bg.set_sector(sector);
        let tint = self.bg.star_tint();
        for star in &mut self.stars {
            star.set_tint(tint);
        }
    }

    fn notify(&mut self, text: &str) {
        self.notice = text.to_string();
        self.notice_timer = NOTICE_TIME;
    }

    fn start_game(&mut self, sector: usize) {
        let sector = sector.min(self.unlocked() - 1);
        self.score = 0;
        self.combo = 0;
        self.combo_timer = 0.0;
        self.run_start_record = self.progress.high_score;
        self.player = Player::with_loadout(&sectors::SECTORS[sector].loadout);
        self.particles.clear();
        self.powerups.clear();
        self.shake = 0.0;
        self.emp_fx = 0.0;
        self.notice_timer = 0.0;
        self.start_level(sectors::first_level(sector));
    }

    fn start_level(&mut self, number: u32) {
        self.level_num = number;
        self.level = build_level(number);
        self.apply_sector(sectors::sector_of(number));
        self.bg.configure_level(number, self.level.style);
        self.reach_level(number);
        self.level_time = 0.0;
        self.next_spawn = 0;
        self.enemies.clear();
        self.meteors.clear();
        self.bullets.clear();
        self.enemy_bullets.clear();
        self.boss = None;
        self.boss_pending = self.level.boss;
        self.boss_warning = None;
        self.state = GameState::Playing;
    }

    fn finish_run(&mut self, state: GameState) {
        self.state = state;
        self.commit_progress();
    }

    fn complete_level(&mut self) {
        self.last_bonus = LEVEL_BONUS * self.level_num;
        self.add_score(self.last_bonus);
        self.enemy_bullets.clear();
        if self.level.boss.is_none() || self.level_num == LEVEL_COUNT {
            self.audio.play(Sfx::LevelComplete);
        }
        if self.level_num % sectors::LEVELS_PER_SECTOR == 0 {
            let extra_life = self.player.add_life();
            self.player.charge_shield();
            self.player.add_bomb();
            self.notify(if extra_life {
                "SETTORE COMPLETATO: +1 VITA, SCUDO, EMP"
            } else {
                "SETTORE COMPLETATO: SCUDO, EMP"
            });
        }
        if self.level_num == LEVEL_COUNT {
            self.reach_level(LEVEL_COUNT + 1);
            self.finish_run(GameState::Victory);
        } else {
            self.transition_timer = TRANSITION_TIME;
            self.state = GameState::LevelTransition;
        }
    }

    fn continue_escalation(&mut self) {
        self.start_level(LEVEL_COUNT + 1);
    }

    fn damage_player(&mut self) {
        let pos = self.player.pos;
        let weapon_before = self.player.weapon_level;
        match self.player.take_hit() {
            PlayerHit::Absorbed => {
                self.audio.play(Sfx::ShieldHit);
                self.shake = self.shake.max(0.15);
                spawn_explosion(&mut self.particles, pos, SKYBLUE, 20, 200.0);
            }
            hit => {
                self.combo = 0;
                self.enemy_bullets.clear();
                self.shake = self.shake.max(0.25);
                self.audio.play(Sfx::Hurt);
                spawn_explosion(&mut self.particles, pos, SKYBLUE, 30, 220.0);
                if self.player.weapon_level < weapon_before {
                    self.notify("ARMA DECLASSATA");
                }
                if matches!(hit, PlayerHit::Destroyed) {
                    spawn_explosion(&mut self.particles, pos, WHITE, 40, 320.0);
                    self.audio.play(Sfx::BigExplosion);
                    self.finish_run(GameState::GameOver);
                }
            }
        }
    }

    fn kill_boss(&mut self) {
        let Some(boss) = self.boss.take() else {
            return;
        };
        self.register_kill(boss.score());
        for _ in 0..7 {
            let p = boss.pos + vec2(rand::gen_range(-70.0, 70.0), rand::gen_range(-40.0, 40.0));
            spawn_explosion(&mut self.particles, p, ORANGE, 40, 320.0);
            spawn_explosion(&mut self.particles, p, WHITE, 15, 200.0);
        }
        self.shake = 1.2;
        self.audio.play(Sfx::BossDown);
        self.drop_boss_loot(boss.pos);
        for e in &mut self.enemies {
            e.hp = 0;
        }
        self.enemy_bullets.clear();
    }

    fn spawn_powerup(&mut self, kind: PowerKind, pos: Vec2) {
        if self.powerups.len() < MAX_POWERUPS {
            self.powerups.push(PowerUp::new(kind, pos));
        }
    }

    fn try_drop(&mut self, kind: EnemyKind, pos: Vec2) {
        if rand::gen_range(0.0, 1.0) < drop_chance(kind) * sectors::drop_multiplier(self.level_num) {
            let power = PowerKind::random(self.player.weapon_level);
            self.spawn_powerup(power, pos);
        }
    }

    fn drop_boss_loot(&mut self, pos: Vec2) {
        let first = if self.player.weapon_maxed() {
            PowerKind::Rapid
        } else {
            PowerKind::Weapon
        };
        for (kind, dx) in [(first, -60.0), (PowerKind::Shield, 0.0), (PowerKind::Bomb, 60.0)] {
            self.powerups.push(PowerUp::new(kind, pos + vec2(dx, 0.0)));
        }
    }

    fn apply_powerup(&mut self, kind: PowerKind) {
        self.audio.play(Sfx::PowerUp);
        match kind {
            PowerKind::Weapon => {
                if self.player.upgrade_weapon() {
                    let level = self.player.weapon_level;
                    let text = if level >= MAX_WEAPON_LEVEL {
                        "ARMA LIVELLO MAX: PLASMA + MISSILI".to_string()
                    } else {
                        format!("ARMA LIVELLO {level}")
                    };
                    self.notify(&text);
                } else {
                    self.add_score(WEAPON_MAX_BONUS);
                    self.notify("ARMA AL MASSIMO +1000");
                }
            }
            PowerKind::Shield => {
                self.player.charge_shield();
                self.notify("SCUDO ATTIVO");
            }
            PowerKind::Rapid => {
                self.player.start_overdrive();
                self.notify("OVERDRIVE!");
            }
            PowerKind::Bomb => {
                if self.player.add_bomb() {
                    self.notify("BOMBA EMP +1  (X / Shift)");
                } else {
                    self.add_score(BOMB_MAX_BONUS);
                    self.notify("BOMBE AL MASSIMO +500");
                }
            }
        }
    }

    fn update_powerups(&mut self, dt: f32) {
        for p in &mut self.powerups {
            p.update(dt);
        }
        let ppos = self.player.pos;
        let mut collected = Vec::new();
        self.powerups.retain(|p| {
            if circles_overlap(p.pos, POWERUP_RADIUS, ppos, PLAYER_RADIUS + 8.0) {
                collected.push(p.kind);
                false
            } else {
                !p.is_offscreen()
            }
        });
        for kind in collected {
            self.apply_powerup(kind);
        }
    }

    fn try_bomb(&mut self) {
        if !self.player.use_bomb() {
            return;
        }
        self.enemy_bullets.clear();
        for e in &mut self.enemies {
            if e.pos.y > -e.kind.radius() {
                e.hp -= EMP_DAMAGE;
                e.flash = FLASH_TIME;
            }
        }
        if let Some(boss) = self.boss.as_mut() {
            boss.emp(EMP_BOSS_DAMAGE);
        }
        self.emp_fx = EMP_FX_TIME;
        self.emp_pos = self.player.pos;
        self.shake = self.shake.max(0.4);
        self.audio.play(Sfx::Bomb);
        spawn_explosion(&mut self.particles, self.player.pos, SKYBLUE, 60, 520.0);
    }

    pub fn update(&mut self, dt: f32) {
        let dt = dt.min(0.05);
        if is_key_pressed(KeyCode::M) {
            self.audio.toggle_mute();
        }
        match self.state {
            GameState::Menu => {
                self.update_ambient(dt);
                self.update_menu();
            }
            GameState::Playing => self.update_playing(dt),
            GameState::Paused => {
                if pause_pressed() {
                    self.state = GameState::Playing;
                } else if is_key_pressed(KeyCode::Q) {
                    self.commit_progress();
                    self.state = GameState::Menu;
                }
            }
            GameState::LevelTransition => self.update_transition(dt),
            GameState::GameOver => {
                self.update_ambient(dt);
                if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                    self.state = GameState::Menu;
                } else if is_key_pressed(KeyCode::R) {
                    self.start_game(sectors::sector_of(self.level_num));
                }
            }
            GameState::Victory => {
                self.update_ambient(dt);
                if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                    self.state = GameState::Menu;
                } else if is_key_pressed(KeyCode::C) {
                    self.continue_escalation();
                }
            }
        }
    }

    fn update_menu(&mut self) {
        let unlocked = self.unlocked();
        self.menu_sector = self.menu_sector.min(unlocked - 1);
        let next = is_key_pressed(KeyCode::Down)
            || is_key_pressed(KeyCode::S)
            || is_key_pressed(KeyCode::Right)
            || is_key_pressed(KeyCode::D);
        let prev = is_key_pressed(KeyCode::Up)
            || is_key_pressed(KeyCode::W)
            || is_key_pressed(KeyCode::Left)
            || is_key_pressed(KeyCode::A);
        if next {
            self.menu_sector = (self.menu_sector + 1) % unlocked;
        }
        if prev {
            self.menu_sector = (self.menu_sector + unlocked - 1) % unlocked;
        }
        if self.sector != self.menu_sector {
            self.apply_sector(self.menu_sector);
        }
        if confirm_pressed() {
            self.start_game(self.menu_sector);
        } else if is_key_pressed(KeyCode::Escape) {
            self.quit = true;
        }
    }

    fn update_ambient(&mut self, dt: f32) {
        let star_mul = self.bg.scroll_multiplier();
        for s in &mut self.stars {
            s.update(dt, star_mul);
        }
        for p in &mut self.particles {
            p.update(dt);
        }
        self.particles.retain(|p| p.life > 0.0);
        self.bg.update(dt);
        self.shake = (self.shake - SHAKE_DECAY * dt).max(0.0);
        self.emp_fx = (self.emp_fx - dt).max(0.0);
        self.notice_timer = (self.notice_timer - dt).max(0.0);
    }

    fn update_player(&mut self, dt: f32, can_fire: bool) {
        self.player.update(dt);
        if can_fire {
            if let Some(missiles) = self.player.try_fire(&mut self.bullets) {
                self.audio.play(Sfx::Shoot);
                if missiles {
                    self.audio.play(Sfx::Missile);
                }
            }
        }
        let p = self.player.pos + vec2(rand::gen_range(-7.0, 7.0), 30.0);
        let v = vec2(rand::gen_range(-12.0, 12.0), rand::gen_range(120.0, 220.0));
        let tail = if self.player.rapid > 0.0 {
            Color::new(1.0, 0.65, 0.25, 1.0)
        } else {
            Color::new(0.45, 0.75, 1.0, 1.0)
        };
        self.particles.push(Particle::new(p, v, 0.3, 1.8, tail));
    }

    fn update_bullets(&mut self, dt: f32) {
        if self.bullets.iter().any(|b| b.kind == PlayerShotKind::Missile) {
            let mut targets: Vec<Vec2> = self
                .enemies
                .iter()
                .filter(|e| e.hp > 0 && e.pos.y > 0.0)
                .map(|e| e.pos)
                .collect();
            targets.extend(
                self.meteors
                    .meteors
                    .iter()
                    .filter(|m| m.pos.y > 0.0)
                    .map(|m| m.pos),
            );
            if let Some(boss) = &self.boss {
                targets.push(boss.pos);
            }
            for b in &mut self.bullets {
                if b.kind != PlayerShotKind::Missile {
                    continue;
                }
                let from = b.pos;
                let nearest = targets.iter().copied().min_by(|a, c| {
                    a.distance_squared(from).total_cmp(&c.distance_squared(from))
                });
                if let Some(target) = nearest {
                    b.steer_towards(target, dt);
                }
            }
        }

        for b in &mut self.bullets {
            b.update(dt);
        }
        for b in &mut self.enemy_bullets {
            b.update(dt);
        }
        self.bullets.retain(|b| !b.is_offscreen());
        self.enemy_bullets.retain(|b| !b.is_offscreen());
    }

    fn update_boss(&mut self, dt: f32) {
        let target = self.player.pos;
        let (blasts, phase_changed, boss_pos) = {
            let Some(boss) = self.boss.as_mut() else {
                return;
            };
            let mut out = BossOutput::default();
            boss.update(dt, target, &mut out);

            self.enemy_bullets.append(&mut out.bullets);
            for (kind, pos) in out.spawns {
                if self.enemies.len() < MAX_BOSS_MINIONS {
                    self.enemies.push(Enemy::at(kind, pos, self.level.diff.speed_mul));
                }
            }
            (out.blasts, out.phase_changed, boss.pos)
        };

        for pos in blasts {
            spawn_explosion(&mut self.particles, pos, ORANGE, 25, 240.0);
            spawn_explosion(&mut self.particles, pos, WHITE, 10, 160.0);
            self.shake = self.shake.max(0.3);
            self.audio.play(Sfx::Explosion);
            if rand::gen_range(0.0, 1.0) < 0.5 {
                let power = PowerKind::random(self.player.weapon_level);
                self.spawn_powerup(power, pos);
            }
        }
        if phase_changed {
            spawn_explosion(&mut self.particles, boss_pos, WHITE, 40, 300.0);
            self.shake = self.shake.max(0.45);
            self.audio.play(Sfx::Explosion);
            self.enemy_bullets.clear();
        }
    }

    fn update_playing(&mut self, dt: f32) {
        if pause_pressed() {
            self.state = GameState::Paused;
            return;
        }
        if bomb_pressed() {
            self.try_bomb();
        }

        self.update_ambient(dt);
        self.update_combo(dt);
        self.update_player(dt, true);
        self.update_bullets(dt);
        self.update_powerups(dt);
        self.level_time += dt;

        self.meteors.update(
            dt,
            screen_width(),
            screen_height(),
            self.level_num,
            self.boss.is_none() && self.boss_warning.is_none(),
        );

        while self.next_spawn < self.level.events.len()
            && self.level.events[self.next_spawn].time <= self.level_time
        {
            let ev = self.level.events[self.next_spawn];
            self.next_spawn += 1;
            self.enemies.push(Enemy::new(
                ev.kind,
                ev.x_frac * screen_width(),
                self.level.diff.speed_mul,
            ));
        }

        let target = self.player.pos;
        for e in &mut self.enemies {
            e.update(dt, &self.level.diff, target, &mut self.enemy_bullets);
        }
        self.update_boss(dt);

        let mut meteor_ev = MeteorEvent::default();
        resolve_bullet_hits(
            &mut self.bullets,
            &mut self.enemies,
            &mut self.meteors,
            &mut self.boss,
            &mut self.particles,
            &mut meteor_ev,
        );
        for pos in meteor_ev.destroyed_at {
            spawn_explosion(&mut self.particles, pos, ORANGE, 20, 200.0);
            spawn_explosion(&mut self.particles, pos, WHITE, 8, 130.0);
            self.audio.play(Sfx::Explosion);
        }
        if meteor_ev.score_delta > 0 {
            self.register_kill(meteor_ev.score_delta);
        }

        if self.boss.as_ref().is_some_and(|b| b.is_dead()) {
            self.kill_boss();
        }

        self.collect_destroyed_enemies();

        if !self.player.is_invulnerable() {
            let ppos = self.player.pos;
            let mut hit = false;

            self.enemy_bullets.retain(|b| {
                if !hit && circles_overlap(b.pos, b.radius, ppos, PLAYER_RADIUS) {
                    hit = true;
                    false
                } else {
                    true
                }
            });
            for e in &mut self.enemies {
                if circles_overlap(e.pos, e.kind.radius() * 0.85, ppos, PLAYER_RADIUS) {
                    e.hp -= 3;
                    e.flash = FLASH_TIME;
                    hit = true;
                }
            }
            self.meteors.meteors.retain(|m| {
                if !hit && m.touches(ppos, PLAYER_RADIUS) {
                    hit = true;
                    spawn_explosion(&mut self.particles, m.pos, ORANGE, 18, 190.0);
                    false
                } else {
                    true
                }
            });
            if let Some(boss) = &self.boss {
                if boss.touches(ppos, PLAYER_RADIUS) || boss.laser_hits(ppos, PLAYER_RADIUS) {
                    hit = true;
                }
            }
            if hit {
                self.damage_player();
                return;
            }
        }

        self.update_level_progress(dt);
    }

    fn collect_destroyed_enemies(&mut self) {
        let mut killed: Vec<(EnemyKind, Vec2)> = Vec::new();
        let particles = &mut self.particles;
        self.enemies.retain(|e| {
            if e.hp <= 0 {
                let n = if e.kind.radius() > 20.0 { 45 } else { 18 };
                spawn_explosion(particles, e.pos, e.kind.color(), n, 240.0);
                spawn_explosion(particles, e.pos, WHITE, n / 3, 150.0);
                killed.push((e.kind, e.pos));
                false
            } else {
                !e.is_gone()
            }
        });
        for (kind, pos) in killed {
            self.register_kill(kind.score());
            self.try_drop(kind, pos);
            let sfx = if kind == EnemyKind::Cruiser {
                Sfx::BigExplosion
            } else {
                Sfx::Explosion
            };
            self.audio.play(sfx);
        }
    }

    fn update_level_progress(&mut self, dt: f32) {
        let waves_cleared = self.next_spawn >= self.level.events.len() && self.enemies.is_empty();
        if !waves_cleared || self.boss.is_some() {
            return;
        }
        match self.boss_pending {
            Some(spec) => {
                if self.boss_warning.is_none() {
                    self.audio.play(Sfx::Warning);
                }
                let left = self.boss_warning.get_or_insert(BOSS_WARNING_TIME);
                *left -= dt;
                if *left <= 0.0 {
                    self.boss = Some(Boss::new(spec));
                    self.boss_pending = None;
                    self.boss_warning = None;
                }
            }
            None => self.complete_level(),
        }
    }

    fn update_transition(&mut self, dt: f32) {
        self.update_ambient(dt);
        self.update_player(dt, false);
        self.update_bullets(dt);
        self.update_powerups(dt);
        self.transition_timer -= dt;
        if self.transition_timer <= 0.0 || confirm_pressed() {
            self.start_level(self.level_num + 1);
        }
    }

    pub fn draw(&self) {
        clear_background(self.bg.sky());

        if self.shake > 0.0 && self.state != GameState::Paused {
            let (w, h) = (screen_width(), screen_height());
            let m = self.shake.min(1.0) * SHAKE_MAX_OFFSET;
            let offset = vec2(rand::gen_range(-m, m), rand::gen_range(-m, m));
            set_camera(&Camera2D {
                target: vec2(w * 0.5, h * 0.5) + offset,
                ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, w, h))
            });
            self.draw_scene();
            set_default_camera();
        } else {
            self.draw_scene();
        }

        if self.state == GameState::Menu {
            self.draw_menu();
            return;
        }

        if self.emp_fx > 0.0 {
            let t = self.emp_fx / EMP_FX_TIME;
            draw_rectangle(
                0.0,
                0.0,
                screen_width(),
                screen_height(),
                Color::new(0.6, 0.9, 1.0, 0.3 * t * t),
            );
        }

        self.draw_hud();

        match self.state {
            GameState::Playing => {
                self.draw_level_banner();
                self.draw_boss_warning();
                self.draw_notice();
            }
            GameState::Paused => self.draw_pause(),
            GameState::LevelTransition => {
                self.draw_transition();
                self.draw_notice();
            }
            GameState::GameOver => self.draw_game_over(),
            GameState::Victory => self.draw_victory(),
            GameState::Menu => {}
        }
    }

    fn draw_scene(&self) {
        self.bg.draw_deep();
        for s in self.stars.iter().filter(|s| s.layer == 0) {
            s.draw();
        }
        self.bg.draw_planets();
        for s in self.stars.iter().filter(|s| s.layer > 0) {
            s.draw();
        }
        if self.state == GameState::Menu {
            for p in &self.particles {
                p.draw();
            }
            return;
        }
        if let Some(boss) = &self.boss {
            boss.draw();
        }
        for e in &self.enemies {
            e.draw();
        }
        self.meteors.draw();
        for p in &self.powerups {
            p.draw();
        }
        for b in &self.enemy_bullets {
            b.draw();
        }
        for b in &self.bullets {
            b.draw();
        }
        if self.state != GameState::GameOver {
            self.player.draw();
        }
        for p in &self.particles {
            p.draw();
        }
        self.draw_emp_ring();
    }

    fn draw_emp_ring(&self) {
        if self.emp_fx <= 0.0 {
            return;
        }
        let progress = 1.0 - self.emp_fx / EMP_FX_TIME;
        let max_r = screen_width().max(screen_height()) * 1.1;
        let alpha = 1.0 - progress;
        let (x, y) = (self.emp_pos.x, self.emp_pos.y);
        draw_circle_lines(x, y, progress * max_r, 8.0, Color::new(0.6, 0.95, 1.0, alpha));
        draw_circle_lines(x, y, progress * max_r * 0.8, 3.0, Color::new(1.0, 1.0, 1.0, alpha));
    }

    fn draw_hud(&self) {
        let w = screen_width();
        let h = screen_height();

        draw_text(&format!("PUNTI {:06}", self.score), 14.0, 30.0, 30.0, WHITE);
        let level_text = if self.level_num > LEVEL_COUNT {
            format!("LIVELLO {}", self.level_num)
        } else {
            format!("LIVELLO {}/{}", self.level_num, LEVEL_COUNT)
        };
        draw_centered(&level_text, 30.0, 30.0, YELLOW);
        for i in 0..self.player.lives {
            Player::draw_icon(w - 24.0 - i as f32 * 28.0, 22.0);
        }

        let max_level = self.progress.max_level.max(self.level_num);
        draw_text(
            &format!("RECORD {:06}  MAX LIV {}", self.progress.high_score, max_level),
            14.0,
            58.0,
            16.0,
            GRAY,
        );
        draw_right(
            &format!("BOMBE EMP x{}", self.player.bombs),
            w - 14.0,
            56.0,
            22.0,
            if self.player.bombs > 0 { SKYBLUE } else { GRAY },
        );

        if self.combo >= 2 {
            let mult = self.combo_multiplier();
            let color = match mult {
                1 => WHITE,
                2 => YELLOW,
                3..=4 => ORANGE,
                _ => RED,
            };
            draw_text(&format!("COMBO x{mult}  ({})", self.combo), 14.0, 84.0, 26.0, color);
            let frac = (self.combo_timer / COMBO_WINDOW).clamp(0.0, 1.0);
            draw_rectangle(14.0, 92.0, 140.0, 4.0, Color::new(1.0, 1.0, 1.0, 0.15));
            draw_rectangle(14.0, 92.0, 140.0 * frac, 4.0, color);
        }

        if let Some(boss) = &self.boss {
            boss.draw_bar();
            draw_centered(&boss.label(), 90.0, 22.0, WHITE);
        } else {
            let sector = sectors::sector_of(self.level_num);
            let name = sectors::SECTORS[sector].name;
            let mut line = if sector < sectors::ENDLESS_SECTOR {
                format!("SETTORE {}: {}", sector + 1, name)
            } else {
                name.to_string()
            };
            line.push_str(&format!("  [{}]", self.level.style.label()));
            let bonus = sectors::score_multiplier(self.level_num);
            if bonus > 1.005 {
                line.push_str(&format!("  BONUS x{bonus:.2}"));
            }
            draw_centered(&line, 47.0, 15.0, sector_color(sector));
            self.draw_threat_bar(w * 0.5, 56.0, 150.0, self.level_num);
        }

        draw_text("ARMA", 14.0, h - 40.0, 22.0, LIGHTGRAY);
        for i in 0..MAX_WEAPON_LEVEL {
            let lit = i < self.player.weapon_level;
            let color = if lit {
                Color::new(1.0, 0.5, 0.3, 1.0)
            } else {
                Color::new(1.0, 1.0, 1.0, 0.15)
            };
            draw_rectangle(70.0 + i as f32 * 18.0, h - 54.0, 14.0, 12.0, color);
        }

        let remaining = self.level.events.len() - self.next_spawn + self.enemies.len();
        let status = if self.boss.is_some() || (self.boss_pending.is_some() && remaining == 0) {
            "BOSS".to_string()
        } else {
            format!("NEMICI {remaining}")
        };
        draw_text(&status, 14.0, h - 14.0, 22.0, LIGHTGRAY);

        if self.player.shield > 0 {
            draw_centered(
                &format!("SCUDO x{}", self.player.shield),
                h - 40.0,
                22.0,
                Color::new(0.4, 0.9, 1.0, 1.0),
            );
        }
        if self.player.rapid > 0.0 {
            draw_centered(
                &format!("OVERDRIVE {:.1}s", self.player.rapid),
                h - 14.0,
                22.0,
                Color::new(1.0, 0.8, 0.2, 1.0),
            );
        }

        draw_right("[X/Shift] EMP", w - 14.0, h - 14.0, 20.0, GRAY);
    }

    fn draw_notice(&self) {
        if self.notice_timer <= 0.0 {
            return;
        }
        let a = self.notice_timer.min(1.0);
        draw_centered(
            &self.notice,
            screen_height() * 0.74,
            30.0,
            Color::new(1.0, 1.0, 0.7, a),
        );
    }

    fn banner_time(&self) -> f32 {
        if sectors::level_in_sector(self.level_num) == 1 {
            4.0
        } else {
            BANNER_TIME
        }
    }

    fn draw_level_banner(&self) {
        let total = self.banner_time();
        if self.level_time >= total {
            return;
        }
        let a = (total - self.level_time).clamp(0.0, 1.0);
        let h = screen_height();
        let sector = sectors::sector_of(self.level_num);
        let mut y = h * 0.35;

        if sectors::level_in_sector(self.level_num) == 1 {
            let info = &sectors::SECTORS[sector];
            let c = sector_color(sector);
            let color = Color::new(c.r, c.g, c.b, a);
            y = h * 0.22;
            if sector < sectors::ENDLESS_SECTOR {
                draw_centered(&format!("SETTORE {}", sector + 1), y, 36.0, color);
                y += 38.0;
            }
            draw_centered(info.name, y, 34.0, color);
            draw_centered(info.tagline, y + 30.0, 22.0, Color::new(0.85, 0.9, 1.0, a));
            y += 110.0;
        }

        draw_centered(
            &format!("LIVELLO {}", self.level_num),
            y,
            64.0,
            Color::new(1.0, 1.0, 1.0, a),
        );
        let sub = format!(
            "{} ondate{} - STILE {}",
            self.level.waves,
            if self.level.boss.is_some() { " + BOSS" } else { "" },
            self.level.style.label()
        );
        draw_centered(&sub, y + 36.0, 26.0, Color::new(0.7, 0.8, 1.0, a));
        draw_threat_label(screen_width() * 0.5, y + 64.0, self.level_num, a);
        if let Some(note) = level_note(self.level_num) {
            draw_centered(note, y + 112.0, 26.0, Color::new(1.0, 0.85, 0.4, a));
        }
    }

    fn draw_threat_bar(&self, cx: f32, y: f32, width: f32, level: u32) {
        let frac = threat_fraction(level);
        let x = cx - width * 0.5;
        draw_rectangle(x, y, width, 7.0, Color::new(1.0, 1.0, 1.0, 0.12));
        draw_rectangle(x, y, width * frac, 7.0, threat_color(frac, 1.0));
        draw_rectangle_lines(x, y, width, 7.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.4));
        let label = format!("MINACCIA {}", threat_label(level));
        let dim = measure_text(&label, None, 16, 1.0);
        draw_text(&label, cx - dim.width * 0.5, y + 22.0, 16.0, threat_color(frac, 1.0));
    }

    fn draw_boss_warning(&self) {
        let (Some(left), Some(spec)) = (self.boss_warning, self.boss_pending) else {
            return;
        };
        let h = screen_height();
        let blink = if (left * 6.0) as i32 % 2 == 0 { 1.0 } else { 0.45 };
        draw_centered("ATTENZIONE!", h * 0.35, 72.0, Color::new(1.0, 0.2, 0.2, blink));
        draw_centered(
            &format!("BOSS IN ARRIVO: {}", spec.kind.name()),
            h * 0.35 + 40.0,
            30.0,
            Color::new(1.0, 0.85, 0.85, blink),
        );
    }

    fn draw_dim(&self) {
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.6));
    }

    fn draw_menu(&self) {
        let w = screen_width();
        let h = screen_height();
        draw_centered("SPACE SHOOTER", h * 0.12, 72.0, Color::new(0.4, 0.85, 1.0, 1.0));
        draw_centered(
            &format!("{LEVEL_COUNT} livelli - 5 settori - modalita' Escalation"),
            h * 0.12 + 32.0,
            22.0,
            LIGHTGRAY,
        );
        draw_centered(
            &format!(
                "RECORD {:06}     LIVELLO MAX {}",
                self.progress.high_score,
                self.progress.max_level.max(1)
            ),
            h * 0.12 + 66.0,
            26.0,
            YELLOW,
        );

        let unlocked = self.unlocked();
        let top = h * 0.30;
        let (left, right) = (50.0, w - 50.0);
        draw_rectangle(
            left - 28.0,
            top - 28.0,
            right - left + 56.0,
            sectors::SECTORS.len() as f32 * 38.0 + 52.0,
            Color::new(0.0, 0.0, 0.04, 0.6),
        );
        draw_centered("SCEGLI IL SETTORE DI PARTENZA  (Frecce / W S)", top, 20.0, GRAY);
        for (i, sector) in sectors::SECTORS.iter().enumerate() {
            let y = top + 36.0 + i as f32 * 38.0;
            let first = sectors::first_level(i);
            let selected = i == self.menu_sector;
            let accent = sector_color(i);
            if selected {
                draw_rectangle(left - 12.0, y - 24.0, right - left + 24.0, 32.0, Color::new(1.0, 1.0, 1.0, 0.1));
                draw_rectangle_lines(left - 12.0, y - 24.0, right - left + 24.0, 32.0, 2.0, accent);
            }
            if i < unlocked {
                let (title, range) = if i < sectors::ENDLESS_SECTOR {
                    (
                        format!("SETTORE {}: {}", i + 1, sector.name),
                        format!("LIV {}-{}", first, first + sectors::LEVELS_PER_SECTOR - 1),
                    )
                } else {
                    (sector.name.to_string(), format!("LIV {first}+"))
                };
                let color = if selected { accent } else { LIGHTGRAY };
                draw_text(&title, left, y, 22.0, color);
                draw_right(&range, right, y, 22.0, color);
            } else {
                let title = if i < sectors::ENDLESS_SECTOR {
                    format!("SETTORE {}: ???", i + 1)
                } else {
                    "ESCALATION: ???".to_string()
                };
                let dim = Color::new(0.45, 0.45, 0.5, 1.0);
                draw_text(&title, left, y, 22.0, dim);
                let need = if i < sectors::ENDLESS_SECTOR {
                    format!("SBLOCCA: LIV {first}")
                } else {
                    "SBLOCCA: COMPLETA IL 50".to_string()
                };
                draw_right(&need, right, y, 20.0, dim);
            }
        }

        let sel = &sectors::SECTORS[self.menu_sector];
        let load = sel.loadout;
        let info_y = top + 36.0 + sectors::SECTORS.len() as f32 * 38.0 + 14.0;
        draw_centered(sel.tagline, info_y, 22.0, WHITE);
        draw_centered(
            &format!("Dotazione: ARMA {}  SCUDO {}  BOMBE EMP {}", load.weapon, load.shield, load.bombs),
            info_y + 28.0,
            20.0,
            SKYBLUE,
        );
        let pulse = 0.65 + 0.35 * (get_time() as f32 * 3.0).sin();
        draw_centered(
            &format!("Premi INVIO per iniziare dal livello {}", sectors::first_level(self.menu_sector)),
            info_y + 74.0,
            30.0,
            Color::new(1.0, 1.0, 1.0, pulse),
        );

        draw_centered("WASD / Frecce: muovi    Spazio / Z: spara    X / Shift: bomba EMP", h - 74.0, 20.0, GRAY);
        draw_centered("P / Esc: pausa    Esc: esci", h - 50.0, 20.0, GRAY);
        let audio_line = if !self.audio.is_available() {
            "Audio non disponibile (ALSA / scheda audio)".to_string()
        } else if self.audio.is_muted() {
            "M: audio OFF".to_string()
        } else {
            "M: audio ON".to_string()
        };
        draw_centered(&audio_line, h - 26.0, 20.0, GRAY);

// credito discreto in basso a destra (non invade il blocco centrale)
        let credit = "Sviluppato con IA - www.andrealinux.it";
        let hint = &audio_line;
        let hw = measure_text(hint, None, 20, 1.0).width;
        let avail = (w * 0.5 - hw * 0.5 - 24.0).max(60.0);
        let mut cs = 13.0f32;
        while cs > 8.0 && measure_text(credit, None, cs as u16, 1.0).width > avail {
            cs -= 1.0;
        }
        let dims = measure_text(credit, None, cs as u16, 1.0);
        let margin = 12.0;
        let x = (w - dims.width - margin).max(margin);
        let y = h - margin;
        draw_text(credit, x, y, cs, Color::new(1.0, 1.0, 1.0, 0.55));

    }

    fn draw_pause(&self) {
        self.draw_dim();
        let h = screen_height();
        draw_centered("PAUSA", h * 0.42, 70.0, WHITE);
        draw_centered("P / Esc: riprendi", h * 0.42 + 40.0, 26.0, LIGHTGRAY);
        draw_centered("Q: torna al menu", h * 0.42 + 72.0, 26.0, LIGHTGRAY);
    }

    fn draw_transition(&self) {
        let h = screen_height();
        let mut y = h * 0.26;
        draw_centered(&format!("LIVELLO {} COMPLETATO", self.level_num), y, 52.0, GREEN);
        y += 40.0;
        draw_centered(&format!("Bonus +{}", self.last_bonus), y, 30.0, YELLOW);
        y += 50.0;

        let next = self.level_num + 1;
        let next_sector = sectors::sector_of(next);
        if next_sector != sectors::sector_of(self.level_num) {
            let c = sector_color(next_sector);
            draw_centered("NUOVO SETTORE", y, 24.0, LIGHTGRAY);
            draw_centered(sectors::SECTORS[next_sector].name, y + 34.0, 32.0, c);
            draw_centered(sectors::SECTORS[next_sector].tagline, y + 62.0, 22.0, LIGHTGRAY);
            y += 100.0;
        }
        draw_centered(&format!("Prossimo: livello {next}"), y, 28.0, LIGHTGRAY);
        draw_threat_label(screen_width() * 0.5, y + 28.0, next, 1.0);
        draw_centered(
            &format!("Stile: {}", style_of(next).label()),
            y + 86.0,
            22.0,
            Color::new(0.7, 0.8, 1.0, 1.0),
        );
        y += 120.0;
        if let Some(note) = level_note(next) {
            draw_centered(note, y, 26.0, Color::new(1.0, 0.85, 0.4, 1.0));
            y += 32.0;
        }
        if next % BOSS_INTERVAL == 0 {
            draw_centered("ATTENZIONE: LIVELLO CON BOSS", y, 24.0, Color::new(1.0, 0.4, 0.4, 1.0));
        }
    }

    fn draw_record_lines(&self, y: f32) {
        if self.score > self.run_start_record && self.score > 0 {
            draw_centered("NUOVO RECORD!", y, 34.0, GOLD);
        } else {
            draw_centered(&format!("Record: {}", self.progress.high_score), y, 26.0, LIGHTGRAY);
        }
        if self.save_failed {
            draw_centered("Impossibile salvare i progressi su disco", y + 30.0, 22.0, RED);
        }
    }

    fn draw_game_over(&self) {
        self.draw_dim();
        let h = screen_height();
        let sector = sectors::sector_of(self.level_num);
        draw_centered("GAME OVER", h * 0.34, 80.0, RED);
        draw_centered(&format!("Punteggio: {}", self.score), h * 0.34 + 50.0, 34.0, WHITE);
        draw_centered(
            &format!("Livello raggiunto: {}  ({})", self.level_num, sectors::SECTORS[sector].name),
            h * 0.34 + 86.0,
            24.0,
            LIGHTGRAY,
        );
        self.draw_record_lines(h * 0.34 + 130.0);
        let restart = if sector < sectors::ENDLESS_SECTOR {
            format!("R: riparti dal settore {}", sector + 1)
        } else {
            "R: riparti dall'Escalation".to_string()
        };
        draw_centered(&restart, h * 0.34 + 210.0, 28.0, YELLOW);
        draw_centered("INVIO: torna al menu", h * 0.34 + 244.0, 26.0, GRAY);
    }

    fn draw_victory(&self) {
        self.draw_dim();
        let h = screen_height();
        draw_centered("CAMPAGNA COMPLETATA!", h * 0.34, 64.0, GOLD);
        draw_centered(
            &format!("Hai completato tutti i {LEVEL_COUNT} livelli"),
            h * 0.34 + 44.0,
            28.0,
            WHITE,
        );
        draw_centered(&format!("Punteggio finale: {}", self.score), h * 0.34 + 84.0, 34.0, YELLOW);
        self.draw_record_lines(h * 0.34 + 130.0);
        draw_centered(
            "C: continua in ESCALATION (oltre il 50)",
            h * 0.34 + 210.0,
            28.0,
            sector_color(sectors::ENDLESS_SECTOR),
        );
        draw_centered("INVIO: torna al menu", h * 0.34 + 244.0, 26.0, GRAY);
    }
}
