mod audio;
mod background;
mod boss;
mod entities;
mod game;
mod levels;
mod meteors;
mod patterns;
mod powerups;
mod procgen;
mod progress;
mod sectors;
mod ships;

use macroquad::prelude::*;

use audio::Audio;
use game::Game;

fn window_conf() -> Conf {
    Conf {
        window_title: "Space Shooter".to_owned(),
        window_width: 720,
        window_height: 800,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    rand::srand(macroquad::miniquad::date::now() as u64);
    // Gestiamo noi la chiusura della finestra, cosi' i progressi vengono salvati.
    prevent_quit();

    // Schermata di attesa mentre si generano texture dello sfondo e suoni.
    clear_background(Color::new(0.01, 0.015, 0.06, 1.0));
    let msg = "Caricamento...";
    let dim = measure_text(msg, None, 32, 1.0);
    draw_text(msg, (screen_width() - dim.width) * 0.5, screen_height() * 0.5, 32.0, WHITE);
    next_frame().await;

    let audio = Audio::load();
    let mut game = Game::new(audio);

    loop {
        game.update(get_frame_time());
        if game.should_quit() || is_quit_requested() {
            game.shutdown();
            break;
        }
        game.draw();
        next_frame().await;
    }
}
