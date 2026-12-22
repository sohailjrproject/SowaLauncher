//! Sowa — the player. Browse published games and play them.
//! (Build games in the separate Sowa Studios app.)

use macroquad::prelude::*;
use sowa_core::avatar::{load_avatar, save_avatar, Avatar, HatStyle};
use sowa_core::model::{load_library, Place};
use sowa_core::physics::{step_player, PlayerState, WALK_SPEED};
use sowa_core::places::demo_place;
use sowa_core::render::{draw_avatar_custom, draw_place, OrbitCam};
use sowa_core::sound::Sounds;
use sowa_core::ui;

fn window_conf() -> Conf {
    Conf {
        window_title: "Sowa".to_owned(),
        window_width: 1152,
        window_height: 648,
        ..Default::default()
    }
}

enum Screen {
    Home,
    HowTo,
    Avatar,
    Play,
    Win,
}

const SWATCHES: [[u8; 3]; 10] = [
    [245, 205, 150],
    [198, 145, 95],
    [140, 95, 60],
    [90, 60, 40],
    [249, 115, 22],
    [239, 68, 68],
    [250, 204, 21],
    [74, 222, 128],
    [56, 189, 248],
    [192, 132, 252],
];

/// Simple 2D blocky preview of the avatar (home + customize screens).
fn draw_avatar_preview(cx: f32, top: f32, scale: f32, av: &Avatar) {
    let c = |rgb: [u8; 3]| Color::from_rgba(rgb[0], rgb[1], rgb[2], 255);
    let u = scale;
    // legs
    draw_rectangle(cx - 0.5 * u, top + 2.6 * u, 0.42 * u, 1.0 * u, c(av.pants));
    draw_rectangle(cx + 0.08 * u, top + 2.6 * u, 0.42 * u, 1.0 * u, c(av.pants));
    // torso + arms
    draw_rectangle(cx - 0.55 * u, top + 1.55 * u, 1.1 * u, 1.1 * u, c(av.shirt));
    draw_rectangle(cx - 0.95 * u, top + 1.55 * u, 0.36 * u, 1.05 * u, c(av.skin));
    draw_rectangle(cx + 0.59 * u, top + 1.55 * u, 0.36 * u, 1.05 * u, c(av.skin));
    // head + face
    draw_rectangle(cx - 0.45 * u, top + 0.55 * u, 0.9 * u, 0.95 * u, c(av.skin));
    draw_rectangle(cx - 0.28 * u, top + 0.9 * u, 0.13 * u, 0.18 * u, Color::from_rgba(25, 25, 35, 255));
    draw_rectangle(cx + 0.15 * u, top + 0.9 * u, 0.13 * u, 0.18 * u, Color::from_rgba(25, 25, 35, 255));
    draw_rectangle(cx - 0.18 * u, top + 1.28 * u, 0.36 * u, 0.08 * u, Color::from_rgba(25, 25, 35, 255));
    // hat
    match av.hat {
        HatStyle::Cap => {
            draw_rectangle(cx - 0.5 * u, top + 0.32 * u, 1.0 * u, 0.26 * u, c(av.hat_color));
            draw_rectangle(cx - 0.5 * u, top + 0.52 * u, 1.25 * u, 0.1 * u, c(av.hat_color));
        }
        HatStyle::None => {}
        HatStyle::Crown => {
            draw_rectangle(cx - 0.5 * u, top + 0.3 * u, 1.0 * u, 0.28 * u, c(av.hat_color));
            for i in 0..3 {
                draw_rectangle(cx - 0.5 * u + i as f32 * 0.36 * u, top + 0.05 * u, 0.22 * u, 0.28 * u, c(av.hat_color));
            }
        }
        HatStyle::Party => {
            draw_triangle(
                vec2(cx - 0.45 * u, top + 0.58 * u),
                vec2(cx + 0.45 * u, top + 0.58 * u),
                vec2(cx, top - 0.55 * u),
                c(av.hat_color),
            );
            draw_circle(cx, top - 0.55 * u, 0.14 * u, WHITE);
        }
    }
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
    let sounds = Sounds::load().await;
    let mut avatar = load_avatar();
    let mut paused = false;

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
                    sounds.click();
                    paused = false;
                    game = Some(Game::new(demo_place()));
                    screen = Screen::Play;
                }
                // Avatar preview + customize entry
                ui::panel(cx + 360.0, 175.0, 190.0, 300.0);
                ui::centered(cx + 455.0, 208.0, "Your avatar", 21.0, ui::TEXT);
                draw_avatar_preview(cx + 455.0, 245.0, 42.0, &avatar);
                if ui::button(cx + 380.0, 415.0, 150.0, 44.0, "Customize", true) {
                    sounds.click();
                    screen = Screen::Avatar;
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
                            sounds.click();
                            start = Some(g.clone());
                        }
                    }
                    y += 96.0;
                }
                if let Some(g) = start {
                    paused = false;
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
                    "ESC  —  pause menu (resume / restart / menu)",
                    "",
                    "Green pads bounce you, purple Mega Bounce launches you!",
                    "Blue Speed Pads make you run fast. Green Checkpoint",
                    "pads save your respawn spot. Red bricks are deadly.",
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
            Screen::Avatar => {
                clear_background(Color::new(0.07, 0.09, 0.17, 1.0));
                let cx = screen_width() / 2.0;
                ui::centered(cx, 80.0, "Customize your avatar", 44.0, ui::TEXT);
                ui::panel(cx - 430.0, 110.0, 300.0, 430.0);
                draw_avatar_preview(cx - 280.0, 180.0, 78.0, &avatar);
                let rows: [(&str, usize); 4] = [
                    ("Skin", 0),
                    ("Shirt", 1),
                    ("Pants", 2),
                    ("Hat color", 3),
                ];
                let mut changed = false;
                for (r, (name, slot)) in rows.iter().enumerate() {
                    let y = 150.0 + r as f32 * 82.0;
                    ui::label(cx - 90.0, y, name, 23.0, ui::TEXT);
                    let current = [avatar.skin, avatar.shirt, avatar.pants, avatar.hat_color][*slot];
                    for (i, sw) in SWATCHES.iter().enumerate() {
                        let x = cx - 90.0 + i as f32 * 48.0;
                        draw_rectangle(x, y + 12.0, 40.0, 40.0, Color::from_rgba(sw[0], sw[1], sw[2], 255));
                        if current == *sw {
                            draw_rectangle_lines(x - 2.0, y + 10.0, 44.0, 44.0, 3.0, WHITE);
                        }
                        let (mx, my) = mouse_position();
                        if mx >= x && mx <= x + 40.0 && my >= y + 12.0 && my <= y + 52.0
                            && is_mouse_button_released(MouseButton::Left)
                        {
                            match slot {
                                0 => avatar.skin = *sw,
                                1 => avatar.shirt = *sw,
                                2 => avatar.pants = *sw,
                                _ => avatar.hat_color = *sw,
                            }
                            changed = true;
                        }
                    }
                }
                ui::label(cx - 90.0, 492.0, "Hat style", 23.0, ui::TEXT);
                for (i, hat) in HatStyle::ALL.iter().enumerate() {
                    if ui::button(cx - 90.0 + i as f32 * 128.0, 505.0, 120.0, 44.0, hat.label(), avatar.hat == *hat) {
                        avatar.hat = *hat;
                        changed = true;
                    }
                }
                if changed {
                    sounds.click();
                    let _ = save_avatar(&avatar);
                }
                ui::centered(cx, screen_height() - 92.0, "Saved automatically to Documents\\Sowa\\avatar.json", 18.0, ui::MUTED);
                if ui::button(cx - 110.0, screen_height() - 72.0, 220.0, 50.0, "Back", true)
                    || is_key_pressed(KeyCode::Escape)
                {
                    sounds.click();
                    screen = Screen::Home;
                }
            }
            Screen::Play | Screen::Win => {
                let won = matches!(screen, Screen::Win);
                if let Some(g) = game.as_mut() {
                    if !won && is_key_pressed(KeyCode::Escape) {
                        paused = !paused;
                        sounds.click();
                    }
                    if !won && !paused {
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
                        if ev.jumped {
                            sounds.jump();
                        }
                        if ev.coin {
                            sounds.coin();
                        }
                        if ev.bounced {
                            sounds.bounce();
                        }
                        if ev.checkpoint {
                            sounds.checkpoint();
                        }
                        if ev.speed_pad {
                            sounds.speed();
                        }
                        if ev.died {
                            sounds.death();
                        }
                        if ev.won {
                            sounds.win();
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
                    draw_avatar_custom(&g.player, &avatar);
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
                    if ui::button(screen_width() - 162.0, 16.0, 146.0, 46.0, "Menu", false) {
                        sounds.click();
                        paused = false;
                        games = load_library();
                        screen = Screen::Home;
                    }
                    ui::label(
                        16.0,
                        screen_height() - 16.0,
                        "WASD move  •  SPACE jump  •  hold RIGHT MOUSE to orbit  •  wheel zoom  •  ESC pause",
                        18.0,
                        Color::new(0.1, 0.12, 0.2, 0.85),
                    );

                    if paused && !won {
                        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.5));
                        let cx = screen_width() / 2.0;
                        let cy = screen_height() / 2.0;
                        ui::panel(cx - 190.0, cy - 190.0, 380.0, 380.0);
                        ui::centered(cx, cy - 118.0, "Paused", 46.0, ui::TEXT);
                        ui::centered(cx, cy - 78.0, &g.place.name, 21.0, ui::MUTED);
                        if ui::button(cx - 140.0, cy - 48.0, 280.0, 54.0, "Resume", true) {
                            sounds.click();
                            paused = false;
                        }
                        if ui::button(cx - 140.0, cy + 22.0, 280.0, 54.0, "Restart", false) {
                            sounds.click();
                            g.restart();
                            paused = false;
                        }
                        if ui::button(cx - 140.0, cy + 92.0, 280.0, 54.0, "Menu", false) {
                            sounds.click();
                            paused = false;
                            games = load_library();
                            screen = Screen::Home;
                        }
                    }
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
