//! Sowa — the player. Browse published games and play them.
//! (Build games in the separate Sowa Studios app.)

use macroquad::prelude::*;
use sowa_core::model::{load_library, Place};
use sowa_core::physics::{step_player, PlayerState, WALK_SPEED};
use sowa_core::places::demo_place;
use sowa_core::render::{draw_avatar, draw_place, OrbitCam};
use sowa_core::ui;

fn window_conf() -> Conf {
    Conf {
        window_title: "Sowa".to_owned(),
        window_width: 1280,
        window_height: 760,
        ..Default::default()
    }
}

enum Screen {
    Home,
    HowTo,
    Play,
    Win,
}

struct Game {
    place: Place,
    player: PlayerState,
    cam: OrbitCam,
    time: f32,
    play_time: f32,
}

impl Game {
    fn new(place: Place) -> Self {
        let player = PlayerState::new(&place);
        let target = vec3(player.pos[0], player.pos[1] + 1.0, player.pos[2]);
        Game {
            place,
            player,
            cam: OrbitCam {
                yaw: 0.0,
                pitch: 0.32,
                dist: 13.0,
                target,
            },
            time: 0.0,
            play_time: 0.0,
        }
    }
    fn restart(&mut self) {
        self.player = PlayerState::new(&self.place);
        self.time = 0.0;
        self.play_time = 0.0;
    }
}

fn fmt_time(s: f32) -> String {
    format!("{}:{:05.2}", (s / 60.0) as i32, s % 60.0)
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut screen = Screen::Home;
    let mut games: Vec<Place> = Vec::new();
    let mut game: Option<Game> = None;
    let mut scroll = 0.0f32;
    let mut status = String::new();

    loop {
        let dt = get_frame_time().min(0.05);
        match screen {
            Screen::Home => {
                clear_background(Color::new(0.07, 0.09, 0.17, 1.0));
                // Decorative floating blocks
                let t = get_time() as f32;
                for i in 0..14 {
                    let x = (i as f32 * 173.0) % screen_width();
                    let y = (i as f32 * 97.0 + (t * 14.0 + i as f32 * 40.0) % 160.0) % screen_height();
                    let s = 16.0 + (i % 4) as f32 * 10.0;
                    let c = [ui::ACCENT, ui::ACCENT2, Color::new(0.45, 0.65, 1.0, 1.0)][i % 3];
                    draw_rectangle(x, y, s, s, Color::new(c.r, c.g, c.b, 0.13));
                }
                ui::centered(screen_width() / 2.0, 105.0, "SOWA", 92.0, ui::TEXT);
                ui::centered(
                    screen_width() / 2.0,
                    142.0,
                    "Build blocky games in Sowa Studios. Play them here.",
                    22.0,
                    ui::MUTED,
                );

                // Demo card
                let cx = screen_width() / 2.0;
                ui::panel(cx - 330.0, 175.0, 660.0, 118.0);
                ui::label(cx - 305.0, 215.0, "Sky Hop Demo", 32.0, ui::TEXT);
                ui::label(
                    cx - 305.0,
                    245.0,
                    "Steps, bounce pad, moving platform, coins and a goal flag.",
                    19.0,
                    ui::MUTED,
                );
                if ui::button(cx + 120.0, 205.0, 185.0, 56.0, "PLAY", true) {
                    game = Some(Game::new(demo_place()));
                    screen = Screen::Play;
                }

                ui::label(cx - 330.0, 340.0, "Your published games", 26.0, ui::TEXT);
                if ui::button(cx + 150.0, 312.0, 180.0, 40.0, "Refresh", false) {
                    games = load_library();
                    status = if games.is_empty() {
                        "No published games yet. Make one in Sowa Studios and hit Publish!".into()
                    } else {
                        format!("Found {} game(s).", games.len())
                    };
                }
                if games.is_empty() {
                    ui::label(
                        cx - 330.0,
                        382.0,
                        "Nothing here yet — open Sowa Studios, build a place, press Publish,",
                        19.0,
                        ui::MUTED,
                    );
                    ui::label(
                        cx - 330.0,
                        408.0,
                        "then come back and hit Refresh. Your game will appear here.",
                        19.0,
                        ui::MUTED,
                    );
                }
                // Game list (scrollable)
                let (_, wy) = mouse_wheel();
                scroll = (scroll - wy * 30.0).max(0.0);
                let mut y = 360.0 - scroll;
                let mut start: Option<Place> = None;
                for g in &games {
                    if y > 340.0 && y < screen_height() - 90.0 {
                        ui::panel(cx - 330.0, y, 660.0, 84.0);
                        ui::label(cx - 305.0, y + 36.0, &g.name, 27.0, ui::TEXT);
                        let desc = if g.description.is_empty() {
                            format!("{} blocks  •  {} coins", g.blocks.len(), g.coin_total())
                        } else {
                            g.description.clone()
                        };
                        ui::label(cx - 305.0, y + 64.0, &desc, 18.0, ui::MUTED);
                        if ui::button(cx + 150.0, y + 16.0, 155.0, 52.0, "PLAY", true) {
                            start = Some(g.clone());
                        }
                    }
                    y += 96.0;
                }
                if let Some(g) = start {
                    game = Some(Game::new(g));
                    screen = Screen::Play;
                }
                if !status.is_empty() {
                    ui::centered(cx, screen_height() - 78.0, &status, 18.0, ui::ACCENT2);
                }
                if ui::button(cx - 110.0, screen_height() - 62.0, 220.0, 44.0, "How to play", false) {
                    screen = Screen::HowTo;
                }
            }
            Screen::HowTo => {
                clear_background(Color::new(0.07, 0.09, 0.17, 1.0));
                let cx = screen_width() / 2.0;
                ui::centered(cx, 110.0, "How to play", 52.0, ui::TEXT);
                let lines = [
                    "W A S D  —  move your avatar",
                    "SPACE  —  jump",
                    "Hold RIGHT MOUSE + drag  —  orbit camera",
                    "Mouse wheel  —  zoom camera",
                    "R  —  restart the game",
                    "ESC  —  back to the menu",
                    "",
                    "Green pads bounce you high. Red bricks are deadly.",
                    "Purple platforms move — ride them. Grab every coin,",
                    "then touch the orange goal flag to win!",
                ];
                for (i, l) in lines.iter().enumerate() {
                    ui::centered(cx, 175.0 + i as f32 * 36.0, l, 23.0, ui::TEXT);
                }
                if ui::button(cx - 110.0, screen_height() - 90.0, 220.0, 50.0, "Back", true)
                    || is_key_pressed(KeyCode::Escape)
                {
                    screen = Screen::Home;
                }
            }
            Screen::Play | Screen::Win => {
                let won = matches!(screen, Screen::Win);
                if let Some(g) = game.as_mut() {
                    if !won {
                        g.time += dt;
                        g.play_time += dt;
                        // Camera orbit with right mouse
                        if is_mouse_button_down(MouseButton::Right) {
                            let d = mouse_delta_position();
                            g.cam.yaw -= d.x * 3.2;
                            g.cam.pitch = (g.cam.pitch + d.y * 3.2).clamp(-0.15, 1.35);
                        }
                        let (_, wy) = mouse_wheel();
                        g.cam.dist = (g.cam.dist - wy * 1.6).clamp(6.0, 26.0);

                        // Movement relative to camera yaw. Camera looks toward -forward of yaw.
                        let fwd = vec3(-g.cam.yaw.sin(), 0.0, -g.cam.yaw.cos());
                        let right = vec3(fwd.z * -1.0, 0.0, fwd.x).normalize_or_zero();
                        let mut wish = Vec3::ZERO;
                        if is_key_down(KeyCode::W) {
                            wish += fwd;
                        }
                        if is_key_down(KeyCode::S) {
                            wish -= fwd;
                        }
                        if is_key_down(KeyCode::D) {
                            wish += right;
                        }
                        if is_key_down(KeyCode::A) {
                            wish -= right;
                        }
                        if wish.length() > 0.01 {
                            wish = wish.normalize() * WALK_SPEED;
                        }
                        let ev = step_player(
                            &mut g.player,
                            &g.place,
                            [wish.x, wish.z],
                            is_key_pressed(KeyCode::Space),
                            g.time,
                            dt,
                        );
                        if ev.won {
                            screen = Screen::Win;
                        }
                        if is_key_pressed(KeyCode::R) {
                            g.restart();
                        }
                    }
                    g.cam.target = vec3(g.player.pos[0], g.player.pos[1] + 1.2, g.player.pos[2]);

                    clear_background(Color::new(0.53, 0.81, 0.98, 1.0));
                    set_camera(&g.cam.camera());
                    draw_place(&g.place, g.time, Some(&g.player.collected), None);
                    draw_avatar(&g.player);
                    set_default_camera();

                    // HUD
                    ui::panel(16.0, 16.0, 330.0, 86.0);
                    ui::label(32.0, 48.0, &g.place.name, 24.0, ui::TEXT);
                    ui::label(
                        32.0,
                        82.0,
                        &format!(
                            "Coins {} / {}    Time {}",
                            g.player.coins,
                            g.place.coin_total(),
                            fmt_time(g.play_time)
                        ),
                        21.0,
                        Color::new(1.0, 0.85, 0.3, 1.0),
                    );
                    if ui::button(screen_width() - 316.0, 16.0, 140.0, 46.0, "Restart", false) {
                        g.restart();
                        screen = Screen::Play;
                    }
                    if ui::button(screen_width() - 162.0, 16.0, 146.0, 46.0, "Menu", false)
                        || is_key_pressed(KeyCode::Escape)
                    {
                        games = load_library();
                        screen = Screen::Home;
                    }
                    ui::label(
                        16.0,
                        screen_height() - 16.0,
                        "WASD move  •  SPACE jump  •  hold RIGHT MOUSE to orbit  •  wheel zoom",
                        18.0,
                        Color::new(0.1, 0.12, 0.2, 0.85),
                    );

                    if won {
                        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.45));
                        let cx = screen_width() / 2.0;
                        let cy = screen_height() / 2.0;
                        ui::panel(cx - 260.0, cy - 170.0, 520.0, 340.0);
                        ui::centered(cx, cy - 95.0, "YOU WIN!", 58.0, Color::new(1.0, 0.85, 0.3, 1.0));
                        ui::centered(
                            cx,
                            cy - 40.0,
                            &format!("Time  {}", fmt_time(g.play_time)),
                            27.0,
                            ui::TEXT,
                        );
                        ui::centered(
                            cx,
                            cy + 2.0,
                            &format!("Coins  {} / {}", g.player.coins, g.place.coin_total()),
                            27.0,
                            ui::TEXT,
                        );
                        ui::centered(
                            cx,
                            cy + 44.0,
                            &format!("Respawns  {}", g.player.deaths),
                            22.0,
                            ui::MUTED,
                        );
                        if ui::button(cx - 215.0, cy + 80.0, 200.0, 54.0, "Play again", true) {
                            g.restart();
                            screen = Screen::Play;
                        }
                        if ui::button(cx + 15.0, cy + 80.0, 200.0, 54.0, "Menu", false) {
                            games = load_library();
                            screen = Screen::Home;
                        }
                    }
                } else {
                    screen = Screen::Home;
                }
            }
        }
        next_frame().await;
    }
}
