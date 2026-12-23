#![windows_subsystem = "windows"]

//! Sowa - the player. Browse published games and play them.
//! (Build games in the separate Sowa Studios app.)

use macroquad::prelude::*;
use sowa_core::avatar::{load_avatar, save_avatar, Avatar, HatStyle};
use sowa_core::friends::{load_friends, save_friends, Friends};
use sowa_core::install;
use sowa_core::net::{self, Client, Msg, RemotePlayer};
use sowa_core::update::{self, ReleaseInfo};
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use sowa_core::model::{load_library, Place};
use sowa_core::physics::{step_player, PlayerState, WALK_SPEED};
use sowa_core::places::{demo_place, template_baseplate, template_castle, template_city, template_obby, template_race, template_tycoon};
use sowa_core::render::{draw_avatar_custom, draw_dynamic, draw_place, sky_color, OrbitCam};
use sowa_core::sound::Sounds;
use sowa_core::supabase::{self, FriendsData, LiveServer, OnlineGame, Session};
use sowa_core::ui;
use sowa_core::wallet::{self, ItemKind, Wallet};

fn window_conf() -> Conf {
    Conf {
        window_title: "Sowa".to_owned(),
        // QA: SOWA_WINDOW=390x844 renders phone/tiny/ultrawide states.
        window_width: std::env::var("SOWA_WINDOW").ok()
            .and_then(|v| v.split('x').next().and_then(|w| w.parse().ok())).unwrap_or(1280),
        window_height: std::env::var("SOWA_WINDOW").ok()
            .and_then(|v| v.split('x').nth(1).and_then(|h| h.parse().ok())).unwrap_or(720),
        icon: Some(ui::window_icon()),
        high_dpi: true, // crisp at 125/150/200% Windows scaling
        ..Default::default()
    }
}

enum Screen {
    Setup,
    Login,
    Home,
    Detail,
    HowTo,
    Avatar,
    Multi,
    Friends,
    Shop,
    Play,
    Win,
}

struct NetGame {
    client: Client,
    remotes: HashMap<u32, RemotePlayer>,
    chat: Vec<String>,
    send_timer: f32,
    host_info: String,
    addr: String,
    hosting: bool,
    server_id: Option<String>,
    server_rx: Option<Receiver<String>>,
    disconnected: bool,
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

#[derive(Clone)]
struct DetailGame {
    name: String,
    desc: String,
    creator: String,
    stats: String,
    place: Option<Place>,
    online_id: Option<String>,
}

impl DetailGame {
    fn from_place(p: &Place) -> Self {
        DetailGame {
            name: p.name.clone(),
            desc: p.description.clone(),
            creator: if p.author.is_empty() { "Sowa".into() } else { p.author.clone() },
            stats: format!("{} coins", p.coin_total()),
            place: Some(p.clone()),
            online_id: None,
        }
    }
    fn from_online(g: &OnlineGame) -> Self {
        DetailGame {
            name: g.name.clone(),
            desc: g.description.clone(),
            creator: g.creator.clone(),
            stats: format!("{} plays", g.plays),
            place: None,
            online_id: Some(g.id.clone()),
        }
    }
}

/// Square game card like the reference: art, title under, stats line.
/// Click opens the game page (no PLAY button on the card).
fn draw_game_card(x: f32, y: f32, w: f32, d: &DetailGame, players: i64) -> bool {
    let hov = ui::hovered(x, y, w, w + 52.0);
    let lift = if hov { 3.0 } else { 0.0 };
    ui::rounded(x, y - lift + 4.0, w, w, 10.0, Color::new(0.0, 0.0, 0.0, if hov { 0.18 } else { 0.08 }));
    match &d.place {
        Some(p) => ui::place_thumb(x, y - lift, w, w, p),
        None => ui::game_art_cached(x, y - lift, w, w, &d.name),
    }
    if hov {
        ui::rounded(x, y - lift, w, w, 12.0, Color::new(1.0, 1.0, 1.0, 0.07));
        draw_circle(x + w - 24.0, y - lift + w - 24.0, 17.0, ui::ACCENT);
        ui::icon(ui::IconKind::Play, x + w - 22.0, y - lift + w - 24.0, 17.0, ui::ON_ACCENT);
    }
    // title (up to 2 lines, truncated)
    let mut title = d.name.clone();
    while title.len() > 4 && ui::text_width(&title, 16.0) > w * 1.9 {
        title.pop();
    }
    let mut line1 = title.clone();
    let mut line2 = String::new();
    if ui::text_width(&title, 16.0) > w {
        let mut cut = title.len();
        while cut > 1 && ui::text_width(&title[..cut], 15.0) > w {
            cut -= 1;
            while cut > 0 && !title.is_char_boundary(cut) { cut -= 1; }
        }
        line1 = title[..cut].trim_end().to_string();
        line2 = title[cut..].trim_start().to_string();
    }
    ui::label(x + 2.0, y + w + 21.0, &line1, 16.0, ui::TEXT);
    if !line2.is_empty() {
        ui::label(x + 2.0, y + w + 39.0, &line2, 16.0, ui::TEXT);
    }
    let sy = y + w + if line2.is_empty() { 40.0 } else { 56.0 };
    ui::icon(ui::IconKind::Play, x + 9.0, sy - 5.0, 15.0, ui::L_MUTED);
    ui::label(x + 20.0, sy, &d.stats, 13.0, ui::L_MUTED);
    if players > 0 {
        let px = x + 24.0 + ui::text_width(&d.stats, 13.0) + 14.0;
        ui::icon(ui::IconKind::Friends, px, sy - 5.0, 15.0, ui::L_MUTED);
        ui::label(px + 11.0, sy, &players.to_string(), 13.0, ui::L_MUTED);
    }
    ui::click_in(x, y, w, w + 52.0)
}

enum RailAction {
    Nav(i32),
    Thumb(usize),
    Avatar,
}

enum BarAction {
    None,
    Primary,
    Friends,
    Shop,
    HowTo,
    Logout,
}

/// Slim icon rail on pure black: pistachio logo top, nav icons, small
/// square recent-game thumbs, avatar pinned at the bottom.
fn draw_rail(active: i32, avatar: &Avatar, thumbs: &[DetailGame], sh: f32) -> Option<RailAction> {
    ui::logo(14.0, 14.0, 36.0);
    if ui::click_in(8.0, 8.0, 48.0, 48.0) {
        return Some(RailAction::Nav(0));
    }
    let rail: [(ui::IconKind, i32); 8] = [
        (ui::IconKind::Home, 0),
        (ui::IconKind::Compass, 1),
        (ui::IconKind::Grid, 2),
        (ui::IconKind::Server, 3),
        (ui::IconKind::Friends, 4),
        (ui::IconKind::Avatar, 5),
        (ui::IconKind::Coin, 7),
        (ui::IconKind::Gamepad, 6),
    ];
    for (i, (kind, id)) in rail.iter().enumerate() {
        let cy = 92.0 + i as f32 * 52.0;
        if ui::rail_button(32.0, cy, *kind, active == *id) {
            return Some(RailAction::Nav(*id));
        }
    }
    // small square thumbs of recently played games
    let mut ty = 500.0;
    if !thumbs.is_empty() && ty < sh - 130.0 {
        ui::rounded(20.0, ty - 12.0, 24.0, 2.0, 1.0, ui::BORDER);
        for (i, d) in thumbs.iter().take(3).enumerate() {
            if ty + 40.0 > sh - 76.0 {
                break;
            }
            match &d.place {
                Some(p) => ui::place_thumb(14.0, ty, 36.0, 36.0, p),
                None => ui::game_art_cached(14.0, ty, 36.0, 36.0, &d.name),
            }
            if ui::click_in(14.0, ty, 36.0, 36.0) {
                return Some(RailAction::Thumb(i));
            }
            ty += 46.0;
        }
    }
    ui::avatar_tile(14.0, sh - 52.0, 36.0, avatar, Some(true));
    if ui::click_in(14.0, sh - 52.0, 36.0, 36.0) {
        return Some(RailAction::Avatar);
    }
    None
}

/// Floating bottom player-bar: profile + Sowas balance left, big
/// pistachio circular Play/Continue center, icon actions right.
fn draw_bottom_bar(
    sw: f32,
    sh: f32,
    avatar: &Avatar,
    username: &str,
    balance: i64,
    center_title: &str,
    center_sub: &str,
    incoming: usize,
) -> BarAction {
    let (bx, by, bw, bh) = (72.0, sh - 74.0, sw - 82.0, 64.0);
    ui::bottom_bar(bx, by, bw, bh);
    ui::avatar_tile(bx + 12.0, by + 10.0, 44.0, avatar, Some(true));
    ui::label(bx + 68.0, by + 28.0, username, 17.0, ui::TEXT);
    ui::coin_icon(bx + 76.0, by + 45.0, 8.0);
    ui::label(bx + 90.0, by + 51.0, &format!("{balance} Sowas"), 14.0, ui::MUTED);
    if ui::click_in(bx + 8.0, by + 6.0, 210.0, 52.0) {
        return BarAction::Shop;
    }
    // center primary
    let cx = sw / 2.0;
    if ui::circle_primary(cx, by + 32.0, 26.0, ui::IconKind::Play) {
        return BarAction::Primary;
    }
    let mut title = center_title.to_string();
    while title.len() > 4 && ui::text_width(&title, 16.0) > 190.0 {
        title.pop();
    }
    ui::label(cx + 40.0, by + 28.0, &title, 16.0, ui::TEXT);
    ui::label(cx + 40.0, by + 49.0, center_sub, 13.0, ui::MUTED);
    if ui::click_in(cx + 36.0, by + 8.0, 200.0, 48.0) {
        return BarAction::Primary;
    }
    // right icon actions
    let right = bx + bw;
    if ui::circle_glass(right - 196.0, by + 32.0, 20.0, ui::IconKind::Bell, false) {
        return BarAction::Friends;
    }
    if incoming > 0 {
        draw_circle(right - 182.0, by + 18.0, 9.0, Color::new(0.88, 0.20, 0.20, 1.0));
        ui::centered(right - 182.0, by + 22.5, &incoming.to_string(), 12.0, WHITE);
    }
    if ui::circle_glass(right - 148.0, by + 32.0, 20.0, ui::IconKind::Gear, false) {
        return BarAction::HowTo;
    }
    if ui::button_light(right - 118.0, by + 14.0, 102.0, 36.0, "Log out", false) {
        return BarAction::Logout;
    }
    BarAction::None
}

struct Game {
    place: Place,
    player: PlayerState,
    cam: OrbitCam,
    cam_yaw_t: f32,
    cam_pitch_t: f32,
    cam_dist_t: f32,
    time: f32,
    play_time: f32,
    net: Option<NetGame>,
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
            cam_yaw_t: 0.0,
            cam_pitch_t: 0.32,
            cam_dist_t: 13.0,
            time: 0.0,
            play_time: 0.0,
            net: None,
        }
    }
    fn restart(&mut self) {
        self.player = PlayerState::new(&self.place);
        self.time = 0.0;
        self.play_time = 0.0;
    }
}

/// Every session is a server session: PLAY hosts a server and joins it,
/// so friends can always join you. Returns game + status error.
fn host_and_play(place: Place, username: &str, avatar: Avatar, session: Option<Session>, game_id: Option<String>) -> Result<Game, String> {
    let gname = place.name.clone();
    record_recent(&gname);
    // Prefer the standard port; if it's taken (old session still running,
    // firewall, another app) host on a free port instead of silently
    // joining the OLD server and serving friends the wrong game.
    let bound = net::start_server(
        &format!("0.0.0.0:{}", net::DEFAULT_PORT),
        place.to_json(),
        username.to_string(),
        gname.clone(),
    )
    .or_else(|_| {
        net::start_server("0.0.0.0:0", place.to_json(), username.to_string(), gname)
    })
    .map_err(|e| format!("Couldn't start your server (firewall?): {e}"))?;
    let port = bound.port();
    let ip = net::local_ip().unwrap_or_else(|| "127.0.0.1".into());
    let addr = format!("{ip}:{port}");
    let code = net::invite_code(&addr).unwrap_or_default();
    let (client, _json, players) =
        Client::connect(&format!("127.0.0.1:{port}"), username, avatar)?;
    // Register in the public server browser (background).
    let server_rx = session.map(|sess| {
        let (tx, rx) = std::sync::mpsc::channel();
        let reg_addr = addr.clone();
        std::thread::spawn(move || {
            if let Ok(id) = supabase::register_server(&sess, game_id.as_deref(), &reg_addr, 1) {
                let _ = tx.send(id);
            }
        });
        rx
    });
    let mut g = Game::new(place);
    g.net = Some(NetGame {
        remotes: { let mid = client.my_id; players.into_iter().filter(|p| p.id != mid).map(|p| (p.id, p)).collect() },
        client,
        chat: vec![format!("Server started! Friends join with code {code} or {addr}")],
        send_timer: 0.0,
        host_info: format!("Invite code: {code}   ({addr})"),
        addr,
        hosting: true,
        server_id: None,
        server_rx,
        disconnected: false,
    });
    Ok(g)
}

/// Join someone else's server by address.
fn join_and_play(addr: &str, username: &str, avatar: Avatar) -> Result<Game, String> {
    let (client, json, players) = Client::connect(addr, username, avatar)?;
    let place = Place::from_json(&json).map_err(|e| format!("Bad place data: {e}"))?;
    let mut g = Game::new(place);
    g.net = Some(NetGame {
        remotes: { let mid = client.my_id; players.into_iter().filter(|p| p.id != mid).map(|p| (p.id, p)).collect() },
        client,
        chat: vec![format!("Joined {addr}")],
        send_timer: 0.0,
        host_info: format!("Connected to {addr}"),
        addr: addr.to_string(),
        hosting: false,
        server_id: None,
        server_rx: None,
        disconnected: false,
    });
    Ok(g)
}

fn recent_path() -> std::path::PathBuf {
    sowa_core::model::sowa_dir().join("recent.txt")
}

fn load_recent() -> Vec<String> {
    std::fs::read_to_string(recent_path())
        .map(|t| t.lines().map(|l| l.to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

fn record_recent(name: &str) {
    let mut list = load_recent();
    list.retain(|n| n != name);
    list.insert(0, name.to_string());
    list.truncate(12);
    let dir = sowa_core::model::sowa_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(recent_path(), list.join("\n"));
}

fn fmt_time(s: f32) -> String {
    format!("{}:{:05.2}", (s / 60.0) as i32, s % 60.0)
}

#[macroquad::main(window_conf)]
async fn main() {
    ui::init();
    if install::wants_uninstall() {
        install::uninstall();
        return;
    }
    // QA screenshot mode: Sowa --screenshot <state> <path.png>
    let shot_args: Vec<String> = std::env::args().collect();
    let shot: Option<(String, String)> = shot_args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| {
            Some((
                shot_args.get(i + 1)?.clone(),
                shot_args.get(i + 2)?.clone(),
            ))
        });
    // Bench: Sowa --bench <state>  (300 frames, prints avg frame ms)
    let bench: Option<String> = shot_args
        .iter()
        .position(|a| a == "--bench")
        .and_then(|i| shot_args.get(i + 1).cloned());
    let mut bench_frames = 0u32;
    let mut bench_time = 0.0f64;
    // Dedicated server: Sowa.exe --server <place.sowaplace> [port]
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--server") {
        // GUI subsystem = no console by default; allocate one for the
        // dedicated server and also log to Documents/Sowa/server.log.
        #[cfg(windows)]
        unsafe {
            extern "system" {
                fn AllocConsole() -> i32;
            }
            AllocConsole();
        }
        let log_line = |msg: &str| {
            println!("{msg}");
            let dir = sowa_core::model::sowa_dir();
            let _ = std::fs::create_dir_all(&dir);
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("server.log"))
            {
                let _ = writeln!(f, "{msg}");
            }
        };
        let path = args.get(i + 1).cloned().unwrap_or_default();
        let port: u16 = args.get(i + 2).and_then(|s| s.parse().ok()).unwrap_or(net::DEFAULT_PORT);
        let place = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| Place::from_json(&t).ok())
            .unwrap_or_else(demo_place);
        let name = place.name.clone();
        match net::start_server(&format!("0.0.0.0:{port}"), place.to_json(), "Server".into(), name.clone()) {
            Ok(bound) => {
                log_line(&format!("Sowa dedicated server: '{name}' on {bound}"));
                if let Some(ip) = net::local_ip() {
                    log_line(&format!("Friends join at {ip}:{port}  invite {}", net::invite_code(&format!("{ip}:{port}")).unwrap_or_default()));
                }
                loop {
                    clear_background(ui::BG);
                    ui::centered(screen_width() / 2.0, 200.0, "Sowa Server", 52.0, ui::TEXT);
                    ui::centered(screen_width() / 2.0, 260.0, &format!("'{name}' on port {port} - close this window to stop"), 22.0, ui::MUTED);
                    next_frame().await;
                }
            }
            Err(e) => {
                log_line(&format!("Server failed: {e}"));
                return;
            }
        }
    }
    let mut screen = Screen::Login;
    let mut games: Vec<Place> = Vec::new();
    let mut game: Option<Game> = None;
    let mut scroll = 0.0f32;
    let mut status = String::new();
    let sounds = Sounds::load().await;
    let mut avatar = load_avatar();
    let mut paused = false;
    // Multiplayer / friends / update state
    let mut username = std::fs::read_to_string(sowa_core::model::sowa_dir().join("username.txt"))
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Player".to_string());
    let mut join_addr = String::new();
    let mut multi_status = String::new();
    let mut focus_field = 0usize; // 1 username, 2 join addr, 3 friend name, 4 friend addr
    let mut friends: Friends = load_friends();
    let mut friend_name = String::new();
    let mut friend_addr = String::new();
    let mut presence: HashMap<String, Option<(String, usize, usize, String)>> = HashMap::new();
    let mut presence_rx: Option<Receiver<(String, Option<(String, usize, usize, String)>)>> = None;
    let mut presence_timer = 99.0f32;
    let mut chat_input = String::new();
    let mut chat_typing = false;
    let mut update_rx: Option<Receiver<Option<ReleaseInfo>>> = Some(update::check_in_background());
    let mut update_info: Option<ReleaseInfo> = None;
    let mut update_status = String::new();
    let mut manual_update_check = false;
    // --- Supabase account state ---
    let mut session: Option<Session> = None;
    let mut auth_rx: Option<Receiver<Result<Session, String>>> = None;
    let mut auth_status = String::new();
    let mut login_user = String::new();
    let mut login_pass = String::new();
    let mut signup_mode = false;
    // Sign-in redesign: one screen, form opens from a quiet button,
    // last-used method remembered locally, in-app legal pages.
    let mut auth_form_open = false;
    let mut legal_page: Option<&'static str> = None;
    let mut last_auth: String = std::fs::read_to_string(
        sowa_core::model::sowa_dir().join("last-auth.txt")).unwrap_or_default().trim().to_string();
    let mut pending_auth = String::new();
    if shot.is_none() {
        if let Some(stored) = supabase::load_session() {
        login_user = stored.username.clone();
        auth_status = format!("Signing in as {}...", stored.username);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(supabase::refresh(&stored));
        });
        auth_rx = Some(rx);
        }
    }
    let mut online_games: Vec<OnlineGame> = Vec::new();
    let mut online_rx: Option<Receiver<Result<Vec<OnlineGame>, String>>> = None;
    let mut live_servers: Vec<LiveServer> = Vec::new();
    let mut servers_rx: Option<Receiver<Result<Vec<LiveServer>, String>>> = None;
    let mut list_mode = 0usize; // 0 online games, 1 my games, 2 servers
    let mut acct_friends = FriendsData::default();
    let mut acct_rx: Option<Receiver<Result<FriendsData, String>>> = None;
    let mut acct_timer = 99.0f32;
    let mut add_username = String::new();
    let mut friends_status = String::new();
    let mut heartbeat_timer = 99.0f32;
    let mut download_rx: Option<Receiver<Result<(Place, String), String>>> = None;
    let mut profile_rx: Option<Receiver<Option<Avatar>>> = None;
    let mut was_in_game = false;
    let mut search = String::new();
    let mut scroll_target = 0.0f32;
    let mut detail: Option<DetailGame> = None;
    let builtin_games: Vec<Place> = vec![
        demo_place(), template_obby(), template_tycoon(), template_city(),
        template_castle(), template_race(), template_baseplate(),
    ];
    let mut recent_names: Vec<String> = load_recent();
    let mut recent_timer = 0.0f32;
    // --- Sowas wallet / shop / palette ---
    let mut wallet: Wallet = wallet::load_wallet();
    let mut wallet_server = false; // true once currency.sql migration answers
    let mut wallet_known = false; // false until first fetch answers (server OR local-only)
    let mut wallet_rx: Option<Receiver<Result<supabase::ServerWallet, String>>> = None;
    let mut shop_status = String::new();
    let mut palette = ui::Palette::default();
    let mut trail_hist: Vec<[f32; 3]> = Vec::new();
    let mut earned_play = false;
    let mut earned_win = false;
    // Installer-first flow: a downloaded (not installed) exe on Windows
    // opens ONLY the setup window, installs, then launches installed Sowa.
    let needs_setup = cfg!(windows) && !install::is_installed();
    let mut setup_rx: Option<Receiver<(f32, String, Option<Result<std::path::PathBuf, String>>)>> = None;
    let mut setup_frac = 0.0f32;
    let mut setup_msg = "Sowa + Sowa Studios will be installed for your user account. No admin needed.".to_string();
    let mut setup_step = 0usize;
    let mut setup_dir = install::install_dir().display().to_string();
    let mut setup_shortcuts = true;
    let mut setup_launch = true;
    let mut setup_installed: Option<std::path::PathBuf> = None;
    if needs_setup && shot.is_none() {
        screen = Screen::Setup;
    }
    // QA screenshot state injection (fake data, no network)
    let mut shot_frames = 0u32;
    let inject_state = shot.as_ref().map(|(s, _)| s.clone()).or_else(|| bench.clone());
    if let Some(state) = &inject_state {
        session = Some(Session {
            access_token: "qa".into(),
            refresh_token: "qa".into(),
            user_id: "qa".into(),
            username: "Sohail".into(),
        });
        username = "Sohail".into();
        online_games = vec![
            OnlineGame { id: "1".into(), name: "Sky Hop".into(), description: "Bounce to the flag".into(), plays: 128, creator: "Sohail".into() },
            OnlineGame { id: "2".into(), name: "Castle Obby".into(), description: "Hard jumps".into(), plays: 64, creator: "Mina".into() },
            OnlineGame { id: "3".into(), name: "City Tycoon".into(), description: "Build your empire".into(), plays: 42, creator: "Leo".into() },
            OnlineGame { id: "4".into(), name: "Race Island".into(), description: "Speed pads everywhere".into(), plays: 17, creator: "Ava".into() },
        ];
        live_servers = vec![LiveServer {
            id: "s1".into(), address: "192.168.1.5:7777".into(), player_count: 3,
            max_players: 50, game_name: "Sky Hop".into(), host_name: "Mina".into(),
        }];
        acct_friends.friends = vec![
            supabase::FriendInfo { id: "f1".into(), username: "Mina".into(), avatar: None, status: "in_game".into(), game_name: Some("Sky Hop".into()), server_address: Some("192.168.1.5:7777".into()), player_count: 3, fresh: true },
            supabase::FriendInfo { id: "f2".into(), username: "Leo".into(), avatar: None, status: "online".into(), game_name: None, server_address: None, player_count: 0, fresh: true },
            supabase::FriendInfo { id: "f3".into(), username: "Ava".into(), avatar: None, status: "offline".into(), game_name: None, server_address: None, player_count: 0, fresh: false },
        ];
        acct_friends.incoming = vec![supabase::Profile { id: "f4".into(), username: "Kai".into(), avatar: None }];
        match state.as_str() {
            "setup" => screen = Screen::Setup,
            "setup-location" => { screen = Screen::Setup; setup_step = 1; }
            "setup-installing" => { screen = Screen::Setup; setup_step = 2; setup_frac = 0.65; setup_msg = "Copying SowaStudios.exe...".into(); }
            "setup-finish" => { screen = Screen::Setup; setup_step = 3; }
            "detail" => {
                detail = Some(DetailGame::from_place(&demo_place()));
                screen = Screen::Detail;
            }
            "login" => { session = None; last_auth = "login".into(); screen = Screen::Login; }
            "login-form" => { session = None; auth_form_open = true; last_auth = "login".into(); screen = Screen::Login; }
            "login-legal" => { session = None; legal_page = Some("privacy"); screen = Screen::Login; }
            "login-error" => {
                session = None;
                login_user = "Sohail".into();
                login_pass = "wrongpass".into();
                auth_status = "Wrong username or password.".into();
                screen = Screen::Login;
            }
            "home" | "discover" => { list_mode = 0; screen = Screen::Home; }
            "mygames" => { list_mode = 1; screen = Screen::Home; }
            "servers" => { list_mode = 2; screen = Screen::Home; }
            "friends" => screen = Screen::Friends,
            "shop" | "wallet" => {
                wallet_known = true; wallet_server = true;
                wallet.balance = 350;
                wallet.owned = vec!["hat_cap_indigo".into(), "trail_indigo".into()];
                wallet.equipped_trail = Some("trail_indigo".into());
                screen = Screen::Shop;
            }
            "palette" => { screen = Screen::Home; palette.open = true; }
            "avatar" => screen = Screen::Avatar,
            "multi" => screen = Screen::Multi,
            "game" | "pause" => {
                if let Ok(g) = host_and_play(demo_place(), &username, avatar, None, None) {
                    game = Some(g);
                    paused = state == "pause";
                    screen = Screen::Play;
                }
            }
            _ => screen = Screen::Home,
        }
    }

    loop {
        // Minimum usable window (fixed-pixel layouts break below this);
        // SOWA_WINDOW QA renders are exempt.
        if std::env::var("SOWA_WINDOW").is_err()
            && (screen_width() < 1024.0 || screen_height() < 600.0)
        {
            request_new_screen_size(1024.0_f32.max(screen_width()), 600.0_f32.max(screen_height()));
        }
        let dt = get_frame_time().min(0.05);
        // Poll background update check.
        if let Some(rx) = &update_rx {
            if let Ok(result) = rx.try_recv() {
                update_rx = None;
                if let Some(rel) = result {
                    if update::update_available(&rel.tag, update::stored_tag().as_deref(), manual_update_check) {
                        manual_update_check = false;
                        update_info = Some(rel);
                    } else if update::stored_tag().is_none() {
                        update::store_tag(&rel.tag);
                    }
                }
            }
        }
        // --- account background results ---
        if let Some(rx) = &auth_rx {
            if let Ok(result) = rx.try_recv() {
                auth_rx = None;
                match result {
                    Ok(sess) => {
                        username = sess.username.clone();
                        auth_status.clear();
                        // fetch profile avatar + lists
                        {
                            let sess2 = sess.clone();
                            let (tx, rx2) = std::sync::mpsc::channel();
                            std::thread::spawn(move || {
                                let _ = tx.send(
                                    supabase::my_profile(&sess2)
                                        .ok()
                                        .flatten()
                                        .and_then(|p| p.avatar),
                                );
                            });
                            profile_rx = Some(rx2);
                        }
                        if !pending_auth.is_empty() {
                            last_auth = pending_auth.clone();
                            let _ = std::fs::create_dir_all(sowa_core::model::sowa_dir());
                            let _ = std::fs::write(
                                sowa_core::model::sowa_dir().join("last-auth.txt"), &last_auth);
                        }
                        session = Some(sess);
                        screen = Screen::Home;
                        heartbeat_timer = 99.0;
                        acct_timer = 99.0;
                        if let Some(sess) = &session {
                            let (tx, rx2) = std::sync::mpsc::channel();
                            let sess2 = sess.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send(supabase::fetch_online_games(&sess2));
                            });
                            online_rx = Some(rx2);
                            let (tx, rx3) = std::sync::mpsc::channel();
                            let sess3 = sess.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send(supabase::fetch_servers(&sess3));
                            });
                            servers_rx = Some(rx3);
                            let (tx, rx4) = std::sync::mpsc::channel();
                            let sess4 = session.clone().unwrap();
                            std::thread::spawn(move || {
                                let _ = tx.send(supabase::fetch_wallet(&sess4));
                            });
                            wallet_rx = Some(rx4);
                        }
                    }
                    Err(e) => {
                        // Airplane mode must not log you out: only a real
                        // auth rejection clears the stored session.
                        if supabase::is_offline_error(&e) {
                            auth_status = "You're offline - your login is saved. Reconnect and reopen Sowa.".into();
                        } else {
                            supabase::clear_session();
                            auth_status = e;
                        }
                        screen = Screen::Login;
                    }
                }
            }
        }
        if let Some(rx) = &profile_rx {
            if let Ok(av) = rx.try_recv() {
                profile_rx = None;
                if let Some(av) = av {
                    avatar = av;
                    let _ = save_avatar(&avatar);
                }
            }
        }
        if let Some(rx) = &online_rx {
            if let Ok(result) = rx.try_recv() {
                online_rx = None;
                match result {
                    Ok(list) => online_games = list,
                    Err(e) => status = e,
                }
            }
        }
        if let Some(rx) = &servers_rx {
            if let Ok(result) = rx.try_recv() {
                servers_rx = None;
                match result {
                    Ok(list) => live_servers = list,
                    Err(e) => status = e,
                }
            }
        }
        if let Some(rx) = &acct_rx {
            if let Ok(result) = rx.try_recv() {
                acct_rx = None;
                match result {
                    Ok(data) => acct_friends = data,
                    Err(e) => friends_status = e,
                }
            }
        }
        if let Some(rx) = &download_rx {
            if let Ok(result) = rx.try_recv() {
                download_rx = None;
                match result {
                    Ok((place, gid)) => match host_and_play(place, &username, avatar, session.clone(), Some(gid)) {
                        Ok(g) => {
                            paused = false;
                            game = Some(g);
                            screen = Screen::Play;
                        }
                        Err(e) => status = e,
                    },
                    Err(e) => status = e,
                }
            }
        }
        if let Some(rx) = &wallet_rx {
            if let Ok(result) = rx.try_recv() {
                wallet_rx = None;
                match result {
                    Ok(sw) => {
                        wallet_server = true;
                        wallet_known = true;
                        wallet.balance = sw.balance;
                        wallet.owned = sw.owned;
                        wallet.equipped_trail = sw.equipped_trail;
                        wallet::save_wallet(&wallet);
                    }
                    Err(e) if e == "currency_not_installed" => {
                        wallet_server = false;
                        wallet_known = true; // confirmed local-only mode
                    }
                    Err(e) => shop_status = e,
                }
            }
        }
        // Earn Sowas: +5 starting a game, +25 winning (server-validated
        // when the migration is live, local wallet until then).
        {
            let playing = matches!(screen, Screen::Play) && game.is_some();
            if playing && !earned_play && wallet_known && wallet_rx.is_none() {
                earned_play = true;
                earned_win = false;
                if wallet_server {
                    if let Some(sess) = &session {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let sess2 = sess.clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(supabase::earn_sowas(&sess2, "play"));
                        });
                        wallet_rx = Some(rx);
                    }
                } else {
                    wallet.earn(wallet::PLAY_REWARD, "playing a game");
                    wallet::save_wallet(&wallet);
                }
            }
            if !playing && !matches!(screen, Screen::Win) {
                earned_play = false;
            }
            if matches!(screen, Screen::Win) && !earned_win && wallet_known && wallet_rx.is_none() {
                earned_win = true;
                if wallet_server {
                    if let Some(sess) = &session {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let sess2 = sess.clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(supabase::earn_sowas(&sess2, "win"));
                        });
                        wallet_rx = Some(rx);
                    }
                } else {
                    wallet.earn(wallet::WIN_REWARD, "winning a game");
                    wallet::save_wallet(&wallet);
                }
            }
        }
        acct_timer += dt;
        if acct_timer > 20.0 && acct_rx.is_none() {
            if let Some(sess) = &session {
                acct_timer = 0.0;
                let sess2 = sess.clone();
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(supabase::fetch_friends(&sess2));
                });
                acct_rx = Some(rx);
            }
        }
        // Presence + server heartbeat every 20s; cleanup on leaving a game.
        let in_game_now = matches!(screen, Screen::Play | Screen::Win) && game.is_some();
        if was_in_game && !in_game_now {
            if let (Some(sess), Some(g)) = (&session, &game) {
                if let Some(ng) = &g.net {
                    if ng.hosting {
                        if let Some(sid) = &ng.server_id {
                            let (sess2, sid2) = (sess.clone(), sid.clone());
                            std::thread::spawn(move || {
                                supabase::unregister_server(&sess2, &sid2);
                            });
                        }
                    }
                }
            }
            heartbeat_timer = 99.0;
        }
        was_in_game = in_game_now;
        heartbeat_timer += dt;
        if heartbeat_timer > 20.0 {
            if let Some(sess) = &session {
                heartbeat_timer = 0.0;
                let sess2 = sess.clone();
                let payload = if in_game_now {
                    game.as_ref().and_then(|g| {
                        g.net.as_ref().map(|ng| {
                            (
                                g.place.name.clone(),
                                ng.addr.clone(),
                                (ng.remotes.len() + 1) as i64,
                                ng.server_id.clone(),
                                ng.hosting,
                            )
                        })
                    })
                } else {
                    None
                };
                std::thread::spawn(move || match payload {
                    Some((gname, addr, count, sid, hosting)) => {
                        let _ = supabase::set_presence(
                            &sess2,
                            "in_game",
                            Some(&gname),
                            Some(&addr),
                            count,
                        );
                        if hosting {
                            if let Some(sid) = sid {
                                supabase::heartbeat_server(&sess2, &sid, count);
                            }
                        }
                    }
                    None => {
                        let _ = supabase::set_presence(&sess2, "online", None, None, 0);
                    }
                });
            }
        }
        match screen {
            Screen::Setup => {
                // Real installer wizard: Welcome -> Location -> Installing -> Finish.
                clear_background(ui::BG);
                let cx = screen_width() / 2.0;
                let cy = screen_height() / 2.0;
                ui::glow(cx, cy - 120.0, 340.0, ui::ACCENT2);
                ui::halftone(cx + 430.0, cy - 190.0, 150.0, 90.0, ui::ACCENT);
                ui::panel_light(cx - 320.0, cy - 250.0, 640.0, 500.0);
                ui::logo(cx - 288.0, cy - 218.0, 52.0);
                ui::heading2(cx - 220.0, cy - 188.0, "Sowa", "Setup", 30.0);
                ui::label(cx - 220.0, cy - 162.0, "Play games with friends. Build your own in Sowa Studios.", 16.0, ui::L_MUTED);
                // step dots
                for i in 0..4 {
                    let dx = cx - 66.0 + i as f32 * 44.0;
                    draw_circle(dx, cy - 128.0, 9.0, if i <= setup_step { ui::ACCENT } else { ui::L_BORDER });
                    ui::centered(dx, cy - 123.0, &(i + 1).to_string(), 13.0, if i <= setup_step { ui::ON_ACCENT } else { ui::MUTED });
                    if i < 3 {
                        draw_rectangle(dx + 11.0, cy - 130.0, 22.0, 3.0, ui::L_BORDER);
                    }
                }
                let mut setup_msgs = Vec::new();
                if let Some(rx) = &setup_rx {
                    while let Ok(m) = rx.try_recv() {
                        setup_msgs.push(m);
                    }
                }
                for (frac, msg, done) in setup_msgs {
                    setup_frac = frac;
                    setup_msg = msg;
                    if let Some(result) = done {
                        match result {
                            Ok(path) => {
                                setup_installed = Some(path);
                                setup_step = 3;
                            }
                            Err(e) => {
                                setup_msg = e;
                                setup_rx = None;
                                setup_step = 1;
                            }
                        }
                    }
                }
                match setup_step {
                    0 => {
                        ui::game_art(cx - 272.0, cy - 104.0, 544.0, 210.0, "Sky Hop Demo");
                        ui::corner_cut(cx - 272.0, cy - 104.0, 544.0, 210.0, 12.0, ui::CARD, ui::CARD);
                        ui::centered(cx, cy + 140.0, "Welcome to Sowa", 30.0, ui::L_TEXT);
                        ui::centered(cx, cy + 168.0, "This installs Sowa + Sowa Studios for your user account. No admin needed.", 16.0, ui::L_MUTED);
                        if ui::button_light(cx - 272.0, cy + 190.0, 260.0, 50.0, "Cancel", false) {
                            std::process::exit(0);
                        }
                        if ui::button_light_icon(cx + 12.0, cy + 190.0, 260.0, 50.0, Some(ui::IconKind::ChevronRight), "Next", true) {
                            sounds.click();
                            setup_step = 1;
                        }
                    }
                    1 => {
                        ui::label(cx - 272.0, cy - 78.0, "Install location", 24.0, ui::L_TEXT);
                        ui::label(cx - 272.0, cy - 50.0, "Sowa + Sowa Studios will be installed here:", 16.0, ui::L_MUTED);
                        if ui::text_field_light_plain(cx - 272.0, cy - 36.0, 544.0, 48.0, &setup_dir.clone(), "Install folder", focus_field == 20) {
                            focus_field = 20;
                        }
                        if focus_field == 20 {
                            ui::edit_text(&mut setup_dir, 180);
                        }
                        // options checkboxes
                        let opt = |y: f32, on: bool, label: &str| -> bool {
                            ui::rounded(cx - 272.0, y, 26.0, 26.0, 7.0, if on { ui::ACCENT } else { ui::L_FIELD });
                            ui::rounded_lines(cx - 272.0, y, 26.0, 26.0, 7.0, ui::L_BORDER);
                            if on {
                                ui::icon(ui::IconKind::Check, cx - 259.0, y + 13.0, 18.0, ui::ON_ACCENT);
                            }
                            ui::label(cx - 236.0, y + 20.0, label, 18.0, ui::L_TEXT);
                            ui::click_in(cx - 272.0, y, 420.0, 30.0)
                        };
                        if opt(cy + 34.0, setup_shortcuts, "Desktop + Start Menu shortcuts") {
                            setup_shortcuts = !setup_shortcuts;
                        }
                        if opt(cy + 76.0, setup_launch, "Launch Sowa when finished") {
                            setup_launch = !setup_launch;
                        }
                        ui::label(cx - 272.0, cy + 138.0, "Adds a Windows Installed Apps entry with uninstaller.", 15.0, ui::L_MUTED);
                        if !setup_msg.is_empty()
                            && !matches!(setup_msg.as_str(), "Preparing..." | "Copying SowaStudios.exe...")
                            && !setup_msg.starts_with("Sowa + Sowa Studios will be installed")
                        {
                            ui::label_fit(cx - 272.0, cy + 164.0, &setup_msg.clone(), 15.0, 544.0, Color::new(0.85, 0.35, 0.3, 1.0));
                        }
                        if ui::button_light(cx - 272.0, cy + 190.0, 260.0, 50.0, "Back", false) {
                            setup_step = 0;
                        }
                        if ui::button_light_icon(cx + 12.0, cy + 190.0, 260.0, 50.0, Some(ui::IconKind::Download), "Install", true) {
                            sounds.click();
                            setup_step = 2;
                            setup_frac = 0.05;
                            setup_msg = "Preparing...".into();
                            let dir = std::path::PathBuf::from(setup_dir.trim().to_string());
                            let want_shortcuts = setup_shortcuts;
                            let (tx, rx) = std::sync::mpsc::channel();
                            std::thread::spawn(move || {
                                let send = |f: f32, m: &str| {
                                    let _ = tx.send((f, m.to_string(), None));
                                };
                                send(0.15, "Copying Sowa.exe...");
                                let sibling_beside = std::env::current_exe()
                                    .ok()
                                    .and_then(|e| e.parent().map(|p| p.join("SowaStudios.exe")))
                                    .map(|p| p.exists())
                                    .unwrap_or(false);
                                let mut downloaded: Option<std::path::PathBuf> = None;
                                if !sibling_beside {
                                    send(0.35, "Downloading SowaStudios.exe...");
                                    if let Some(rel) = update::check_in_background().recv().ok().flatten() {
                                        downloaded = rel.download_asset("SowaStudios.exe").ok();
                                        if downloaded.is_some() {
                                        }
                                    }
                                }
                                send(0.65, "Copying SowaStudios.exe...");
                                let result = install::install_to(&dir, "Sowa.exe", "SowaStudios.exe").map(|path| {
                                    if let Some(dl) = &downloaded {
                                        let _ = std::fs::copy(dl, dir.join("SowaStudios.exe"));
                                    }
                                    path
                                });
                                if want_shortcuts {
                                    send(0.85, "Creating shortcuts + Installed Apps entry...");
                                    install::ensure_shortcuts();
                                }
                                let _ = tx.send((1.0, "Done".to_string(), Some(result)));
                            });
                            setup_rx = Some(rx);
                        }
                    }
                    2 => {
                        ui::centered(cx, cy - 60.0, "Installing Sowa...", 28.0, ui::L_TEXT);
                        ui::progress(cx - 272.0, cy - 20.0, 544.0, setup_frac);
                        ui::spinner(cx + 296.0, cy - 15.0, 10.0);
                        ui::centered_fit(cx, cy + 26.0, &setup_msg.clone(), 17.0, 540.0, ui::L_MUTED);
                        ui::centered(cx, cy + 58.0, &format!("{}%", (setup_frac * 100.0) as i32), 20.0, ui::L_TEXT);
                    }
                    _ => {
                        draw_circle(cx, cy - 64.0, 40.0, ui::ACCENT);
                        ui::icon(ui::IconKind::Check, cx, cy - 64.0, 46.0, ui::ON_ACCENT);
                        ui::centered(cx, cy + 22.0, "Sowa is installed!", 30.0, ui::L_TEXT);
                        ui::centered(cx, cy + 52.0, "Find Sowa + Sowa Studios on your Desktop and Start Menu.", 16.0, ui::L_MUTED);
                        let y = cy + 84.0;
                        ui::rounded(cx - 150.0, y, 26.0, 26.0, 7.0, if setup_launch { ui::ACCENT } else { ui::L_FIELD });
                        ui::rounded_lines(cx - 150.0, y, 26.0, 26.0, 7.0, ui::L_BORDER);
                        if setup_launch {
                            ui::icon(ui::IconKind::Check, cx - 137.0, y + 13.0, 18.0, ui::ON_ACCENT);
                        }
                        ui::label(cx - 114.0, y + 20.0, "Launch Sowa now", 18.0, ui::L_TEXT);
                        if ui::click_in(cx - 150.0, y, 300.0, 30.0) {
                            setup_launch = !setup_launch;
                        }
                        if ui::button_light_icon(cx - 150.0, cy + 140.0, 300.0, 54.0, Some(ui::IconKind::Check), "Finish", true) {
                            if setup_launch {
                                if let Some(path) = &setup_installed {
                                    install::launch(path);
                                }
                            }
                            std::process::exit(0);
                        }
                    }
                }
            }
            Screen::Login => {
                // One screen for sign-in + sign-up. No heading, no card.
                // Sowa's real methods only (username+password via Supabase;
                // no Apple/Google OAuth is wired, so no fake buttons).
                clear_background(ui::BG);
                let sw = screen_width();
                let sh = screen_height();
                let cx = sw / 2.0;
                let bw = 400.0f32.min(sw - 48.0).max(220.0);
                let bx = cx - bw / 2.0;
                if let Some(page) = legal_page {
                    ui::logo(bx, 36.0, 44.0);
                    ui::label(bx + 58.0, 66.0, if page == "privacy" { "Privacy" } else { "Terms" }, 28.0, ui::TEXT);
                    let lines: &[&str] = if page == "privacy" {
                        &["Sowa stores your username, avatar, friends,",
                          "games you publish, and your Sowas balance on",
                          "Supabase servers so multiplayer works.",
                          "",
                          "Your password is hashed by Supabase Auth.",
                          "Sowa never sees or stores it in plain text.",
                          "Your login token stays on this device.",
                          "",
                          "Hosting a game shares your IP address with",
                          "players who join your server. Chat is sent",
                          "to players in your game, not stored by Sowa.",
                          "",
                          "Delete your account data by asking the owner",
                          "to remove your profile from Supabase."]
                    } else {
                        &["Play fair: no cheating, no impersonating",
                          "other players, no hateful or unsafe content",
                          "in games, names, or chat.",
                          "",
                          "Games you publish are yours. Publishing",
                          "lets everyone on Sowa play them.",
                          "",
                          "Sowas are in-game coins with no cash value.",
                          "They can't be bought with real money.",
                          "",
                          "Sowa is provided as-is. The owner may",
                          "remove games or accounts that break",
                          "these terms."]
                    };
                    for (i, line) in lines.iter().enumerate() {
                        ui::label(bx, 130.0 + i as f32 * 26.0, line, 17.0, ui::MUTED);
                    }
                    if ui::button_light(bx, sh - 110.0, bw, 52.0, "Back", true)
                        || is_key_pressed(KeyCode::Escape)
                    {
                        legal_page = None;
                    }
                } else if !auth_form_open {
                    // Artwork up top: logo + halftone + avatar trio.
                    ui::halftone(cx + bw * 0.42, sh * 0.16, 120.0, 64.0, ui::ACCENT);
                    ui::halftone(cx - bw * 0.44, sh * 0.34, 90.0, 50.0, ui::ACCENT);
                    ui::logo(cx - 52.0, sh * 0.14, 104.0);
                    ui::centered(cx, sh * 0.14 + 150.0, "Sowa", 40.0, ui::TEXT);
                    let mut av2 = avatar; av2.shirt = [45, 212, 191];
                    let mut av3 = avatar; av3.shirt = [249, 115, 22];
                    ui::avatar_mini(cx - 74.0, sh * 0.14 + 178.0, 20.0, &av2);
                    ui::avatar_mini(cx, sh * 0.14 + 168.0, 24.0, &avatar);
                    ui::avatar_mini(cx + 74.0, sh * 0.14 + 178.0, 20.0, &av3);
                    // Buttons at thumb height.
                    let by = (sh - 300.0).max(sh * 0.52);
                    if ui::button_light(bx, by, bw, 56.0, "Continue with username", true) {
                        sounds.click();
                        signup_mode = false;
                        auth_form_open = true;
                        focus_field = 10;
                    }
                    if last_auth == "login" {
                        ui::rounded(bx + bw - 92.0, by - 11.0, 84.0, 22.0, 11.0, ui::ACCENT2);
                        ui::centered(bx + bw - 50.0, by + 5.0, "Last used", 13.0, ui::ON_ACCENT);
                    }
                    if ui::button_light(bx, by + 68.0, bw, 56.0, "Create account", false) {
                        sounds.click();
                        signup_mode = true;
                        auth_form_open = true;
                        focus_field = 10;
                    }
                    if last_auth == "signup" {
                        ui::rounded(bx + bw - 92.0, by + 57.0, 84.0, 22.0, 11.0, ui::ACCENT2);
                        ui::centered(bx + bw - 50.0, by + 73.0, "Last used", 13.0, ui::ON_ACCENT);
                    }
                    if !auth_status.is_empty() {
                        ui::centered_fit(cx, by + 152.0, &auth_status.clone(), 16.0, bw, Color::new(0.85, 0.35, 0.3, 1.0));
                    }
                    // Privacy + terms, bottom.
                    let pw2 = 74.0;
                    if ui::click_in(cx - pw2 - 8.0, sh - 52.0, pw2, 32.0) {
                        legal_page = Some("privacy");
                    }
                    ui::centered(cx - pw2 / 2.0 - 8.0, sh - 30.0, "Privacy", 15.0, ui::MUTED);
                    ui::centered(cx, sh - 30.0, "·", 15.0, ui::FAINT);
                    if ui::click_in(cx + 8.0, sh - 52.0, pw2, 32.0) {
                        legal_page = Some("terms");
                    }
                    ui::centered(cx + pw2 / 2.0 + 8.0, sh - 30.0, "Terms", 15.0, ui::MUTED);
                } else {
                    // The form: both actions on one screen, no tabs.
                    ui::logo(bx, 32.0, 44.0);
                    if ui::click_in(bx + bw - 70.0, 32.0, 70.0, 44.0)
                        || is_key_pressed(KeyCode::Escape)
                    {
                        auth_form_open = false;
                        login_pass.clear();
                        auth_status.clear();
                    }
                    ui::centered(bx + bw - 35.0, 60.0, "Back", 17.0, ui::MUTED);
                    let fy = (sh * 0.30).min(300.0);
                    ui::label(bx, fy, "Username", 17.0, ui::MUTED);
                    if ui::text_field_light_plain(bx, fy + 10.0, bw, 52.0, &login_user.clone(), "Username", focus_field == 10) {
                        focus_field = 10;
                    }
                    ui::label(bx, fy + 96.0, "Password", 17.0, ui::MUTED);
                    let masked = "*".repeat(login_pass.chars().count());
                    if ui::text_field_light_plain(bx, fy + 106.0, bw, 52.0, &masked, "Password (8+ characters)", focus_field == 11) {
                        focus_field = 11;
                    }
                    if focus_field == 10 {
                        ui::edit_text(&mut login_user, 20);
                    }
                    if focus_field == 11 {
                        ui::edit_text(&mut login_pass, 64);
                    }
                    let busy = auth_rx.is_some();
                    let by = (sh - 300.0).max(fy + 200.0);
                    let mut submit: Option<bool> = None; // Some(signup?)
                    let main_label = if busy { "Please wait..." }
                        else if signup_mode { "Create account" } else { "Log in" };
                    if ui::button_light(bx, by, bw, 56.0, main_label, true) && !busy {
                        submit = Some(signup_mode);
                    }
                    if (last_auth == "signup") == signup_mode && !last_auth.is_empty() {
                        ui::rounded(bx + bw - 92.0, by - 11.0, 84.0, 22.0, 11.0, ui::ACCENT2);
                        ui::centered(bx + bw - 50.0, by + 5.0, "Last used", 13.0, ui::ON_ACCENT);
                    }
                    let other_label = if signup_mode { "Log in instead" } else { "Create account instead" };
                    if ui::button_light(bx, by + 68.0, bw, 52.0, other_label, false) && !busy {
                        submit = Some(!signup_mode);
                    }
                    if is_key_pressed(KeyCode::Enter) && focus_field >= 10 && !busy {
                        submit = Some(signup_mode);
                    }
                    if busy {
                        ui::spinner(cx, by + 150.0, 11.0);
                    }
                    if let Some(su) = submit {
                        sounds.click();
                        signup_mode = su;
                        pending_auth = if su { "signup".into() } else { "login".into() };
                        auth_status = if su { "Creating account...".into() } else { "Logging in...".into() };
                        let (u, pw) = (login_user.clone(), std::mem::take(&mut login_pass));
                        let (tx, rx) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            let _ = tx.send(if su {
                                supabase::signup(&u, &pw)
                            } else {
                                supabase::login(&u, &pw)
                            });
                        });
                        auth_rx = Some(rx);
                    }
                    if !auth_status.is_empty() {
                        ui::centered_fit(cx, by + 152.0, &auth_status.clone(), 16.0, bw, Color::new(0.85, 0.35, 0.3, 1.0));
                    }
                }
            }
            Screen::Home => {
                clear_background(ui::BG);
                let sw = screen_width();
                let sh = screen_height();
                let (px, py, pw, ph) = (72.0, 10.0, sw - 82.0, sh - 92.0);
                ui::floating_panel(px, py, pw, ph);
                let cx0 = px + 28.0;
                let cw = pw - 56.0;
                // Continue list first (hero, rail thumbs, bottom bar)
                let mut cont: Vec<DetailGame> = Vec::new();
                for name in &recent_names {
                    if let Some(p) = builtin_games.iter().chain(games.iter()).find(|p| &p.name == name) {
                        cont.push(DetailGame::from_place(p));
                    } else if let Some(g) = online_games.iter().find(|g| &g.name == name) {
                        cont.push(DetailGame::from_online(g));
                    }
                }
                if cont.len() < 4 {
                    for p in builtin_games.iter().chain(games.iter()) {
                        if cont.len() >= 6 { break; }
                        if !cont.iter().any(|d| d.name == p.name) {
                            cont.push(DetailGame::from_place(p));
                        }
                    }
                }
                let (_, wy) = mouse_wheel();
                if focus_field != 6 {
                    scroll_target = (scroll_target - wy * 46.0).clamp(0.0, 1500.0);
                }
                scroll += (scroll_target - scroll) * (1.0 - (-14.0 * dt).exp());
                if (scroll_target - scroll).abs() < 0.05 { scroll = scroll_target; }
                let q = search.to_lowercase();
                let mut open_detail: Option<DetailGame> = None;
                let live_players = |name: &str, servers: &[LiveServer]| -> i64 {
                    servers.iter().filter(|s| s.game_name == name).map(|s| s.player_count).sum()
                };
                let mut y = py + 74.0 - scroll;
                if list_mode == 0 {
                    // ----- hero: huge two-tone headline, glow, halftone -----
                    ui::glow(cx0 + cw * 0.72, y + 84.0, 300.0, ui::ACCENT2);
                    ui::halftone(cx0 + cw * 0.80, y + 82.0, cw * 0.19, 78.0, ui::ACCENT);
                    ui::label(cx0, y + 52.0, "Your", 66.0, ui::TEXT);
                    ui::label(cx0, y + 116.0, "Games", 66.0, ui::ACCENT);
                    ui::label(cx0 + 262.0, y + 104.0, &format!("Jump back in, {username}."), 19.0, ui::MUTED);
                    ui::label(cx0 + 262.0, y + 130.0, "Play with friends, earn Sowas, build your own.", 16.0, ui::FAINT);
                    if ui::play_button(cx0 + 262.0, y + 146.0, 190.0, 48.0, "Play") {
                        if let Some(d) = cont.first() {
                            open_detail = Some(d.clone());
                        }
                    }
                    if ui::button_light_icon(cx0 + 464.0, y + 146.0, 190.0, 48.0, Some(ui::IconKind::Compass), "Discover", false) {
                        scroll_target = 640.0;
                    }
                    y += 224.0;
                } else if list_mode == 1 {
                    ui::glow(cx0 + cw * 0.82, y + 30.0, 220.0, ui::ACCENT2);
                    ui::halftone(cx0 + cw * 0.86, y + 34.0, cw * 0.13, 52.0, ui::ACCENT);
                    ui::heading2(cx0, y + 48.0, "Your", "Games", 52.0);
                    ui::label(cx0, y + 78.0, "Games you published from Sowa Studios.", 17.0, ui::MUTED);
                    y += 104.0;
                } else {
                    ui::glow(cx0 + cw * 0.82, y + 30.0, 220.0, ui::ACCENT2);
                    ui::halftone(cx0 + cw * 0.86, y + 34.0, cw * 0.13, 52.0, ui::ACCENT);
                    ui::heading2(cx0, y + 48.0, "Live", "Servers", 52.0);
                    ui::label(cx0, y + 78.0, "Jump into a world someone is hosting right now.", 17.0, ui::MUTED);
                    y += 104.0;
                }
                // ----- Friends -----
                ui::heading2(cx0, y + 24.0, "Your", "Friends", 27.0);
                if ui::button_light(cx0 + cw - 84.0, y - 4.0, 84.0, 34.0, "See All", false) {
                    acct_timer = 99.0;
                    screen = Screen::Friends;
                }
                y += 42.0;
                {
                    let fx = cx0 + 34.0;
                    draw_circle(fx, y + 34.0, 34.0, ui::PANEL2);
                    draw_circle_lines(fx, y + 34.0, 34.0, 1.5, ui::BORDER);
                    ui::icon(ui::IconKind::Friends, fx, y + 34.0, 32.0, ui::MUTED);
                    ui::centered(fx, y + 88.0, "Add Friends", 13.0, ui::MUTED);
                    if ui::click_in(fx - 36.0, y, 72.0, 94.0) {
                        acct_timer = 99.0;
                        screen = Screen::Friends;
                    }
                    let mut join_friend_addr: Option<String> = None;
                    for (i, f) in acct_friends.friends.iter().take(9).enumerate() {
                        let fx = cx0 + 34.0 + (i as f32 + 1.0) * 96.0;
                        if fx > cx0 + cw - 30.0 { break; }
                        let online = f.fresh && f.status != "offline";
                        draw_circle(fx, y + 34.0, 34.0, ui::PANEL2);
                        ui::halftone_rect(fx - 30.0, y + 4.0, 60.0, 60.0, ui::ACCENT, 0.08);
                        let fav = f.avatar.unwrap_or_else(|| {
                            let mut a = Avatar::default();
                            let h = f.username.bytes().fold(7u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
                            a.shirt = SWATCHES[(h % 10) as usize];
                            a.hat_color = SWATCHES[((h / 10) % 10) as usize];
                            a
                        });
                        ui::avatar_mini(fx, y + 8.0, 15.0, &fav);
                        draw_circle(fx + 24.0, y + 58.0, 8.0, ui::PANEL);
                        draw_circle(fx + 24.0, y + 58.0, 6.0, if online { ui::GREEN } else { Color::new(0.45, 0.45, 0.45, 1.0) });
                        let mut name = f.username.clone();
                        while name.len() > 3 && ui::text_width(&name, 13.0) > 84.0 { name.pop(); }
                        ui::centered(fx, y + 88.0, &name, 13.0, ui::TEXT);
                        if online && f.status == "in_game" && f.server_address.is_some() {
                            if ui::button_light(fx - 30.0, y + 94.0, 60.0, 28.0, "Join", true) {
                                join_friend_addr = f.server_address.clone();
                            }
                        }
                    }
                    if acct_friends.friends.is_empty() {
                        ui::label(cx0 + 120.0, y + 42.0, "Friends you add by username will show here.", 16.0, ui::MUTED);
                    }
                    if let Some(addr) = join_friend_addr {
                        match join_and_play(&addr, &username, avatar) {
                            Ok(g) => { paused = false; game = Some(g); screen = Screen::Play; }
                            Err(e) => status = e,
                        }
                    }
                }
                y += 142.0;
                let cols = ((cw / 178.0) as usize).clamp(4, 6);
                let gap = 16.0;
                let card_w = (cw - gap * (cols as f32 - 1.0)) / cols as f32;
                let card_h = card_w + 58.0;
                if list_mode == 2 {
                    if ui::button_light_icon(cx0 + cw - 130.0, y - 38.0, 130.0, 34.0, Some(ui::IconKind::Redo), "Refresh", false) {
                        acct_timer = 99.0;
                        if let Some(sess) = &session {
                            let (tx, rx) = std::sync::mpsc::channel();
                            let sess2 = sess.clone();
                            std::thread::spawn(move || { let _ = tx.send(supabase::fetch_servers(&sess2)); });
                            servers_rx = Some(rx);
                        }
                    }
                    if live_servers.is_empty() {
                        ui::label(cx0, y + 24.0, "Live servers will appear here. Host a game and friends can join you!", 17.0, ui::MUTED);
                        if ui::play_button(cx0, y + 44.0, 240.0, 48.0, "Host Sky Hop Demo") {
                            match host_and_play(demo_place(), &username, avatar, session.clone(), None) {
                                Ok(g) => { paused = false; game = Some(g); screen = Screen::Play; }
                                Err(e) => status = e,
                            }
                        }
                    }
                    let mut join_addr2: Option<String> = None;
                    for (i, sv) in live_servers.iter().enumerate() {
                        if y > py + 60.0 && y < py + ph - 70.0 {
                            ui::panel_light(cx0, y, cw, 72.0);
                            ui::label(cx0 + 22.0, y + 45.0, &(i + 1).to_string(), 19.0, ui::FAINT);
                            ui::game_art_cached(cx0 + 52.0, y + 9.0, 54.0, 54.0, &sv.game_name);
                            ui::label(cx0 + 122.0, y + 34.0, &sv.game_name, 21.0, ui::TEXT);
                            ui::label(cx0 + 122.0, y + 57.0, &format!("host {}", sv.host_name), 15.0, ui::MUTED);
                            let count = format!("{}/{}", sv.player_count, sv.max_players);
                            let count_w = ui::text_width(&count, 17.0);
                            ui::label(cx0 + cw - 176.0 - count_w, y + 44.0, &count, 17.0, ui::MUTED);
                            if ui::play_button(cx0 + cw - 146.0, y + 14.0, 126.0, 44.0, "Join") {
                                join_addr2 = Some(sv.address.clone());
                            }
                        }
                        y += 84.0;
                    }
                    if let Some(addr) = join_addr2 {
                        match join_and_play(&addr, &username, avatar) {
                            Ok(g) => { paused = false; game = Some(g); screen = Screen::Play; }
                            Err(e) => status = e,
                        }
                    }
                } else {
                    ui::heading2(cx0, y + 24.0, "Continue", "Playing", 27.0);
                    if ui::button_light(cx0 + cw - 84.0, y - 4.0, 84.0, 34.0, "See All", false) {
                        list_mode = 1;
                        scroll_target = 0.0;
                    }
                    y += 42.0;
                    for (i, d) in cont.iter().take(cols).enumerate() {
                        let gx = cx0 + i as f32 * (card_w + gap);
                        if y > py + 40.0 && y < py + ph {
                            let players = live_players(&d.name, &live_servers);
                            if draw_game_card(gx, y, card_w, d, players) {
                                open_detail = Some(d.clone());
                            }
                        }
                    }
                    y += card_h + 30.0;
                    if list_mode == 1 {
                        ui::heading2(cx0, y + 24.0, "All My", "Games", 27.0);
                    } else {
                        ui::heading2(cx0, y + 24.0, "Recommended", "For You", 27.0);
                    }
                    if ui::button_light(cx0 + cw - 84.0, y - 4.0, 84.0, 34.0, "See All", false) {
                        scroll_target = 900.0;
                    }
                    y += 42.0;
                    let mut rec: Vec<DetailGame> = Vec::new();
                    if list_mode == 1 {
                        for p in &games { rec.push(DetailGame::from_place(p)); }
                        if rec.is_empty() {
                            ui::label(cx0, y + 24.0, "Your published games will appear here. Build one in Sowa Studios!", 17.0, ui::MUTED);
                            if ui::button_light_icon(cx0, y + 44.0, 250.0, 46.0, Some(ui::IconKind::Wrench), "Open Sowa Studios", true) {
                                install::launch(&install::installed_exe("SowaStudios.exe"));
                            }
                        }
                    } else {
                        for g in &online_games { rec.push(DetailGame::from_online(g)); }
                        for p in &builtin_games { rec.push(DetailGame::from_place(p)); }
                        for p in &games { rec.push(DetailGame::from_place(p)); }
                    }
                    let rec: Vec<DetailGame> = rec.into_iter()
                        .filter(|d| q.is_empty() || d.name.to_lowercase().contains(&q))
                        .collect();
                    if rec.is_empty() && list_mode == 0 {
                        ui::label(cx0, y + 24.0, "No games match your search.", 17.0, ui::MUTED);
                    }
                    for (i, d) in rec.iter().enumerate() {
                        let gx = cx0 + (i % cols) as f32 * (card_w + gap);
                        let gy = y + (i / cols) as f32 * (card_h + 20.0);
                        if gy > py + 40.0 && gy < py + ph {
                            let players = live_players(&d.name, &live_servers);
                            if draw_game_card(gx, gy, card_w, d, players) {
                                open_detail = Some(d.clone());
                            }
                        }
                    }
                }
                if !status.is_empty() {
                    ui::label(cx0, py + ph - 14.0, &status.clone(), 15.0, ui::ACCENT2);
                }
                if !update_status.is_empty() {
                    ui::label(cx0 + 420.0, py + ph - 14.0, &update_status.clone(), 14.0, ui::MUTED);
                }
                // ----- fixed header strip inside the floating panel -----
                ui::rounded(px, py, pw, 58.0, 18.0, ui::PANEL);
                draw_rectangle(px, py + 30.0, pw, 28.0, ui::PANEL);
                draw_rectangle(px + 18.0, py + 57.0, pw - 36.0, 1.0, ui::BORDER);
                ui::rounded_lines(px, py, pw, ph, 18.0, ui::BORDER);
                let (t1, t2) = match list_mode { 1 => ("My", "Games"), 2 => ("Live", "Servers"), _ => ("Sowa", "Home") };
                ui::heading2(cx0, py + 38.0, t1, t2, 21.0);
                let search_w = 360.0f32.min(cw * 0.42);
                if ui::text_field_light(px + pw - 28.0 - search_w - 86.0, py + 9.0, search_w, 40.0, &search.clone(), "Search games", focus_field == 6) {
                    focus_field = 6;
                }
                if focus_field == 6 {
                    ui::edit_text(&mut search, 40);
                }
                ui::keycap(px + pw - 100.0, py + 19.0, "Ctrl K");
                if let Some(rel) = &update_info {
                    if ui::button_light_icon(cx0 + 170.0, py + 9.0, 200.0, 40.0, Some(ui::IconKind::Download), &format!("Update {}", rel.tag), true) {
                        update_status = "Downloading update...".into();
                        if rel.asset_url("Sowa.exe").is_some() {
                            let tag = rel.tag.clone();
                            let rel = rel.clone();
                            std::thread::spawn(move || {
                                if let Ok(path) = rel.download_asset("Sowa.exe") {
                                    if update::apply_update(&path).is_ok() {
                                        update::store_tag(&tag);
                                        std::process::exit(0);
                                    }
                                }
                            });
                        }
                    }
                }
                // ----- rail + bottom bar -----
                let active_id = match list_mode { 1 => 2, 2 => 3, _ => 0 };
                if let Some(action) = draw_rail(active_id, &avatar, &cont, sh) {
                    sounds.click();
                    match action {
                        RailAction::Nav(0 | 1) => { list_mode = 0; scroll_target = 0.0; }
                        RailAction::Nav(2) => { list_mode = 1; scroll_target = 0.0; }
                        RailAction::Nav(3) => { list_mode = 2; scroll_target = 0.0; }
                        RailAction::Nav(4) => { acct_timer = 99.0; presence_timer = 99.0; screen = Screen::Friends; }
                        RailAction::Nav(5) | RailAction::Avatar => screen = Screen::Avatar,
                        RailAction::Nav(7) => screen = Screen::Shop,
                        RailAction::Nav(_) => { games = load_library(); screen = Screen::Multi; }
                        RailAction::Thumb(i) => {
                            if let Some(d) = cont.get(i) {
                                open_detail = Some(d.clone());
                            }
                        }
                    }
                }
                let cont_name = cont.first().map(|d| d.name.clone()).unwrap_or_else(|| "Sky Hop Demo".into());
                match draw_bottom_bar(sw, sh, &avatar, &username, wallet.balance, &cont_name, "Continue playing", acct_friends.incoming.len()) {
                    BarAction::Primary => {
                        if let Some(d) = cont.first() {
                            open_detail = Some(d.clone());
                        }
                    }
                    BarAction::Friends => { acct_timer = 99.0; screen = Screen::Friends; }
                    BarAction::Shop => screen = Screen::Shop,
                    BarAction::HowTo => screen = Screen::HowTo,
                    BarAction::Logout => {
                        if let Some(sess) = session.take() {
                            std::thread::spawn(move || supabase::logout(&sess));
                        }
                        login_pass.clear();
                        screen = Screen::Login;
                    }
                    BarAction::None => {}
                }
                if let Some(d) = open_detail {
                    sounds.click();
                    detail = Some(d);
                    screen = Screen::Detail;
                }
            }
            Screen::Detail => {
                clear_background(ui::BG);
                let sw = screen_width();
                let sh = screen_height();
                let (px, py, pw, ph) = (72.0, 10.0, sw - 82.0, sh - 92.0);
                ui::floating_panel(px, py, pw, ph);
                if let Some(d) = detail.clone() {
                    // color-washed header derived from the game art color
                    let wash = ui::art_color(&d.name);
                    ui::wash_header(px + 1.0, py + 1.0, pw - 2.0, 318.0, wash);
                    ui::corner_cut(px, py, pw, ph, 18.0, ui::BG, ui::BG);
                    ui::rounded_lines(px, py, pw, ph, 18.0, ui::BORDER);
                    let cx0 = px + 32.0;
                    if ui::button_light_icon(cx0, py + 20.0, 110.0, 40.0, Some(ui::IconKind::ChevronLeft), "Back", false)
                        || is_key_pressed(KeyCode::Escape)
                    {
                        screen = Screen::Home;
                    }
                    // square art, radius 12, left
                    let art = 226.0f32;
                    let (ax, ay) = (cx0, py + 76.0);
                    match &d.place {
                        Some(p) => ui::place_thumb(ax, ay, art, art, p),
                        None => ui::game_art_cached(ax, ay, art, art, &d.name),
                    }
                    ui::corner_cut(ax, ay, art, art, 12.0,
                        ui::lerp_color(wash, ui::PANEL, 0.25),
                        ui::lerp_color(wash, ui::PANEL, 0.85));
                    let tx = ax + art + 36.0;
                    let mut title_size = 58.0f32;
                    while title_size > 30.0 && ui::text_width(&d.name, title_size) > px + pw - tx - 32.0 {
                        title_size -= 2.0;
                    }
                    ui::label(tx, ay + 58.0, &d.name, title_size, ui::TEXT);
                    let players: i64 = live_servers.iter().filter(|s| s.game_name == d.name).map(|s| s.player_count).sum();
                    ui::label(tx, ay + 94.0,
                        &format!("{}  ·  {}  ·  {} playing now", d.creator, d.stats, players),
                        18.0, Color::new(1.0, 1.0, 1.0, 0.78));
                    let mut play_clicked = ui::play_button(tx, ay + 122.0, 230.0, 56.0, "Play");
                    if ui::button_light_icon(tx + 244.0, ay + 122.0, 200.0, 56.0, Some(ui::IconKind::Friends), "Multiplayer", false) {
                        games = load_library();
                        screen = Screen::Multi;
                    }
                    // description under the header wash
                    let dy = py + 348.0;
                    ui::heading2(cx0, dy, "About", "this game", 25.0);
                    let desc = if d.desc.is_empty() { "No description yet." } else { &d.desc };
                    let mut line = String::new();
                    let mut ly = dy + 30.0;
                    for word in desc.split_whitespace() {
                        if ui::text_width(&format!("{line} {word}"), 17.0) > pw - 64.0 {
                            ui::label(cx0, ly, &line, 17.0, ui::MUTED);
                            ly += 24.0;
                            line = word.to_string();
                        } else {
                            if !line.is_empty() { line.push(' '); }
                            line.push_str(word);
                        }
                    }
                    if !line.is_empty() {
                        ui::label(cx0, ly, &line, 17.0, ui::MUTED);
                        ly += 24.0;
                    }
                    // servers as track-like rows: index, name, right count
                    let sy = (ly + 26.0).max(py + 452.0);
                    ui::heading2(cx0, sy, "Live", "Servers", 25.0);
                    let matching: Vec<&LiveServer> = live_servers.iter().filter(|s| s.game_name == d.name).collect();
                    if matching.is_empty() {
                        ui::label(cx0, sy + 32.0, "No live servers right now. Press Play to host one - friends can join you!", 16.0, ui::MUTED);
                    }
                    let mut join_srv: Option<String> = None;
                    for (i, sv) in matching.iter().take(3).enumerate() {
                        let ry = sy + 16.0 + i as f32 * 58.0;
                        if ry + 50.0 < py + ph - 8.0 {
                            ui::panel_light(cx0, ry, pw - 64.0, 50.0);
                            ui::label(cx0 + 20.0, ry + 33.0, &(i + 1).to_string(), 18.0, ui::FAINT);
                            ui::label(cx0 + 56.0, ry + 33.0, &format!("{}'s server", sv.host_name), 18.0, ui::TEXT);
                            let count = format!("{}/{} players", sv.player_count, sv.max_players);
                            let count_w = ui::text_width(&count, 16.0);
                            ui::label(cx0 + pw - 64.0 - 150.0 - count_w, ry + 33.0, &count, 16.0, ui::MUTED);
                            if ui::play_button(cx0 + pw - 64.0 - 128.0, ry + 7.0, 112.0, 36.0, "Join") {
                                join_srv = Some(sv.address.clone());
                            }
                        }
                    }
                    if let Some(addr) = join_srv {
                        match join_and_play(&addr, &username, avatar) {
                            Ok(g) => { paused = false; game = Some(g); screen = Screen::Play; }
                            Err(e) => status = e,
                        }
                    }
                    if !status.is_empty() {
                        ui::label(cx0, py + ph - 14.0, &status.clone(), 15.0, ui::ACCENT2);
                    }
                    // rail + bottom bar (center circle plays this game)
                    if let Some(action) = draw_rail(-1, &avatar, &[], sh) {
                        match action {
                            RailAction::Nav(4) => { acct_timer = 99.0; screen = Screen::Friends; }
                            RailAction::Nav(5) | RailAction::Avatar => screen = Screen::Avatar,
                            RailAction::Nav(7) => screen = Screen::Shop,
                            RailAction::Nav(6) => { games = load_library(); screen = Screen::Multi; }
                            RailAction::Nav(id) => {
                                list_mode = match id { 2 => 1, 3 => 2, _ => 0 };
                                screen = Screen::Home;
                            }
                            RailAction::Thumb(_) => {}
                        }
                    }
                    match draw_bottom_bar(sw, sh, &avatar, &username, wallet.balance, &d.name, "Play this game", acct_friends.incoming.len()) {
                        BarAction::Primary => play_clicked = true,
                        BarAction::Friends => { acct_timer = 99.0; screen = Screen::Friends; }
                        BarAction::Shop => screen = Screen::Shop,
                        BarAction::HowTo => screen = Screen::HowTo,
                        BarAction::Logout => {
                            if let Some(sess) = session.take() {
                                std::thread::spawn(move || supabase::logout(&sess));
                            }
                            login_pass.clear();
                            screen = Screen::Login;
                        }
                        BarAction::None => {}
                    }
                    if play_clicked {
                        sounds.click();
                        if let Some(p) = &d.place {
                            match host_and_play(p.clone(), &username, avatar, session.clone(), None) {
                                Ok(g) => { paused = false; game = Some(g); screen = Screen::Play; }
                                Err(e) => status = e,
                            }
                        } else if let Some(gid) = &d.online_id {
                            status = "Downloading game...".into();
                            if let Some(sess) = &session {
                                let (sess2, gid2) = (sess.clone(), gid.clone());
                                let (tx2, rx) = std::sync::mpsc::channel();
                                std::thread::spawn(move || {
                                    let r = supabase::download_game(&sess2, &gid2).and_then(|json| {
                                        Place::from_json(&json)
                                            .map(|p| (p, gid2.clone()))
                                            .map_err(|e| format!("Bad place data: {e}"))
                                    });
                                    let _ = tx2.send(r);
                                });
                                download_rx = Some(rx);
                            }
                        }
                    }
                } else {
                    screen = Screen::Home;
                }
            }
            Screen::HowTo => {
                clear_background(ui::BG);
                let cx = screen_width() / 2.0;
                ui::floating_panel(72.0, 10.0, screen_width() - 144.0, screen_height() - 20.0);
                ui::halftone(screen_width() - 220.0, 110.0, 130.0, 70.0, ui::ACCENT);
                ui::heading2_centered(cx, 104.0, "How to", "Play", 52.0);
                let lines = [
                    "W A S D  -  move your avatar",
                    "SPACE  -  jump",
                    "Hold RIGHT MOUSE + drag  -  orbit camera",
                    "Mouse wheel  -  zoom camera",
                    "R  -  restart the game",
                    "ESC  -  pause menu (resume / restart / menu)",
                    "",
                    "Green pads bounce you, Mega Bounce launches you!",
                    "Blue Speed Pads make you run fast. Green Checkpoint",
                    "pads save your respawn spot. Red bricks are deadly.",
                    "Moving platforms carry you - ride them. Grab every coin,",
                    "then touch the orange goal flag to win!",
                ];
                for (i, l) in lines.iter().enumerate() {
                    ui::centered(cx, 175.0 + i as f32 * 36.0, l, 23.0, ui::L_TEXT);
                }
                if ui::button_light(cx - 110.0, screen_height() - 90.0, 220.0, 50.0, "Back", true)
                    || is_key_pressed(KeyCode::Escape)
                {
                    screen = Screen::Home;
                }
            }
            Screen::Multi => {
                clear_background(ui::BG);
                let cx = screen_width() / 2.0;
                ui::floating_panel(72.0, 10.0, screen_width() - 144.0, screen_height() - 20.0);
                ui::halftone(screen_width() - 175.0, 84.0, 88.0, 50.0, ui::ACCENT);
                ui::heading2_centered(cx, 78.0, "Host or", "Join", 50.0);
                ui::centered(cx, 102.0, "Host a server or join a friend's. Same wifi = easy; internet needs port-forward TCP 7777.", 18.0, ui::L_MUTED);
                ui::label(cx - 330.0, 150.0, "Playing as", 20.0, ui::L_MUTED);
                ui::label(cx - 330.0, 196.0, &username.clone(), 30.0, ui::L_TEXT);
                ui::label(cx + 10.0, 150.0, "Join: invite code or IP:port", 20.0, ui::L_MUTED);
                if ui::text_field_light_plain(cx + 10.0, 160.0, 320.0, 44.0, &join_addr.clone(), "SOWA-XXXXX-XXXXX", focus_field == 2) {
                    focus_field = 2;
                }
                if focus_field == 2 {
                    ui::edit_text(&mut join_addr, 40);
                }
                // Host options
                ui::label(cx - 330.0, 250.0, "HOST A SERVER", 21.0, ui::L_TEAL);
                let mut host_place: Option<Place> = None;
                if ui::button_light(cx - 330.0, 262.0, 320.0, 50.0, "Host: Sky Hop Demo", true) {
                    host_place = Some(demo_place());
                }
                for (i, g) in games.iter().take(4).enumerate() {
                    if ui::button_light(cx - 330.0, 322.0 + i as f32 * 56.0, 320.0, 48.0, &format!("Host: {}", g.name), false) {
                        host_place = Some(g.clone());
                    }
                }
                if let Some(place) = host_place {
                    sounds.click();
                    match host_and_play(place, &username, avatar, session.clone(), None) {
                        Ok(g) => {
                            game = Some(g);
                            paused = false;
                            screen = Screen::Play;
                        }
                        Err(e) => multi_status = e,
                    }
                }
                // Join
                ui::label(cx + 10.0, 250.0, "JOIN A SERVER", 21.0, ui::L_TEAL);
                if ui::button_light(cx + 10.0, 262.0, 320.0, 50.0, "Join server", true) {
                    sounds.click();
                    match net::resolve_address(&join_addr) {
                        Some(addr) => match join_and_play(&addr, &username, avatar) {
                            Ok(g) => {
                                game = Some(g);
                                paused = false;
                                screen = Screen::Play;
                            }
                            Err(e) => multi_status = e,
                        },
                        None => multi_status = "Enter an invite code (SOWA-...) or IP:port like 192.168.1.5:7777".into(),
                    }
                }
                ui::label(cx + 10.0, 345.0, "Tip: host shows an invite code in chat.", 18.0, ui::L_MUTED);
                ui::label(cx + 10.0, 372.0, "Coins/enemies are per-player for now;", 18.0, ui::L_MUTED);
                ui::label(cx + 10.0, 399.0, "positions, avatars + chat are shared.", 18.0, ui::L_MUTED);
                if !multi_status.is_empty() {
                    ui::centered(cx, screen_height() - 110.0, &multi_status, 19.0, Color::new(1.0, 0.6, 0.5, 1.0));
                }
                if ui::button_light(cx - 110.0, screen_height() - 72.0, 220.0, 50.0, "Back", false)
                    || is_key_pressed(KeyCode::Escape)
                {
                    focus_field = 0;
                    screen = Screen::Home;
                }
            }
            Screen::Friends => {
                clear_background(ui::BG);
                let cx = screen_width() / 2.0;
                ui::floating_panel(72.0, 10.0, screen_width() - 144.0, screen_height() - 20.0);
                ui::heading2_centered(cx, 58.0, "Your", "Friends", 44.0);
                // Local invite-code presence poll (fallback section)
                presence_timer += dt;
                if presence_timer > 15.0 && presence_rx.is_none() && !friends.list.is_empty() {
                    presence_timer = 0.0;
                    let (tx, rx) = std::sync::mpsc::channel();
                    let list = friends.list.clone();
                    std::thread::spawn(move || {
                        for f in list {
                            let status = net::resolve_address(&f.address)
                                .and_then(|a| net::query_status(&a));
                            let _ = tx.send((f.username.clone(), status));
                        }
                    });
                    presence_rx = Some(rx);
                }
                if let Some(rx) = &presence_rx {
                    while let Ok((name, status)) = rx.try_recv() {
                        presence.insert(name, status);
                    }
                }
                // ---- left: account friends ----
                let lx = cx - 540.0;
                ui::label(lx, 96.0, "Account friends", 24.0, ui::L_TEAL);
                if ui::text_field_light_plain(lx, 108.0, 340.0, 44.0, &add_username.clone(), "Friend's username", focus_field == 5) {
                    focus_field = 5;
                }
                if focus_field == 5 {
                    ui::edit_text(&mut add_username, 20);
                }
                if ui::button_light(lx + 352.0, 108.0, 168.0, 44.0, "Add friend", true) {
                    sounds.click();
                    if !supabase::valid_username(&add_username) {
                        friends_status = "Usernames are 3-20 letters, numbers or _.".into();
                    } else if acct_rx.is_some() {
                        friends_status = "One sec - still working on the last one...".into();
                    } else if let Some(sess) = &session {
                        let (sess2, name) = (sess.clone(), add_username.trim().to_string());
                        friends_status = format!("Sending request to {}...", name);
                        let (tx, rx) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            let r = supabase::send_friend_request(&sess2, &name)
                                .map(|msg| (msg, supabase::fetch_friends(&sess2).unwrap_or_default()));
                            let _ = tx.send(r);
                        });
                        // reuse acct channel shape via a bridge thread
                        let (tx2, rx2) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            if let Ok(r) = rx.recv() {
                                match r {
                                    Ok((_msg, data)) => {
                                        let _ = tx2.send(Ok(data));
                                    }
                                    Err(e) => {
                                        let _ = tx2.send(Err(e));
                                    }
                                }
                            }
                        });
                        acct_rx = Some(rx2);
                        // Keep the typed name until success is known, so a
                        // failure doesn't eat the user's input.
                    }
                }
                let mut y = 168.0;
                // Incoming requests
                let mut respond: Option<(String, bool)> = None;
                for req in acct_friends.incoming.iter().take(2) {
                    ui::panel_light(lx, y, 520.0, 54.0);
                    ui::label(lx + 16.0, y + 34.0, &format!("{} wants to be friends", req.username), 19.0, ui::L_TEXT);
                    if ui::button_light(lx + 330.0, y + 8.0, 88.0, 38.0, "Accept", true) {
                        respond = Some((req.id.clone(), true));
                    }
                    if ui::button_light(lx + 426.0, y + 8.0, 84.0, 38.0, "Decline", false) {
                        respond = Some((req.id.clone(), false));
                    }
                    y += 62.0;
                }
                if let Some((rid, accept)) = respond {
                    sounds.click();
                    if let Some(sess) = &session {
                        let sess2 = sess.clone();
                        let (tx, rx) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            let _ = supabase::respond_friend_request(&sess2, &rid, accept);
                            let _ = tx.send(supabase::fetch_friends(&sess2));
                        });
                        acct_rx = Some(rx);
                    }
                }
                if acct_friends.friends.is_empty() && acct_friends.incoming.is_empty() {
                    ui::label(lx, y + 24.0, "No friends yet - add one by username above!", 19.0, ui::L_MUTED);
                    y += 40.0;
                }
                let mut join_acct: Option<String> = None;
                let mut remove_acct: Option<String> = None;
                for f in acct_friends.friends.iter().take(5) {
                    ui::panel_light(lx, y, 520.0, 56.0);
                    ui::label(lx + 16.0, y + 36.0, &f.username, 23.0, ui::L_TEXT);
                    let online = f.fresh && f.status != "offline";
                    if online && f.status == "in_game" {
                        draw_circle(lx + 190.0, y + 28.0, 8.0, Color::new(0.3, 0.95, 0.45, 1.0));
                        ui::label(
                            lx + 206.0,
                            y + 36.0,
                            &format!("in {} ({})", f.game_name.clone().unwrap_or_default(), f.player_count),
                            18.0,
                            ui::L_TEAL,
                        );
                        if f.server_address.is_some()
                            && ui::button_light(lx + 356.0, y + 8.0, 84.0, 40.0, "Join", true)
                        {
                            join_acct = f.server_address.clone();
                        }
                    } else if online {
                        draw_circle(lx + 190.0, y + 28.0, 8.0, Color::new(0.3, 0.95, 0.45, 1.0));
                        ui::label(lx + 206.0, y + 36.0, "Online", 18.0, ui::L_TEAL);
                    } else {
                        draw_circle(lx + 190.0, y + 28.0, 8.0, Color::new(0.5, 0.5, 0.55, 1.0));
                        ui::label(lx + 206.0, y + 36.0, "Offline", 18.0, ui::L_MUTED);
                    }
                    if ui::button_light(lx + 452.0, y + 8.0, 56.0, 40.0, "X", false) {
                        remove_acct = Some(f.id.clone());
                    }
                    y += 64.0;
                }
                if !acct_friends.outgoing.is_empty() {
                    ui::label(
                        lx,
                        y + 22.0,
                        &format!("Requests sent: {}", acct_friends.outgoing.join(", ")),
                        17.0,
                        ui::L_MUTED,
                    );
                }
                if let Some(addr) = join_acct {
                    sounds.click();
                    match join_and_play(&addr, &username, avatar) {
                        Ok(g) => {
                            paused = false;
                            game = Some(g);
                            screen = Screen::Play;
                        }
                        Err(e) => friends_status = e,
                    }
                }
                if let Some(fid) = remove_acct {
                    if let Some(sess) = &session {
                        let sess2 = sess.clone();
                        let (tx, rx) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            let _ = supabase::remove_friend(&sess2, &fid);
                            let _ = tx.send(supabase::fetch_friends(&sess2));
                        });
                        acct_rx = Some(rx);
                    }
                }
                // ---- right: local invite-code friends (fallback) ----
                let rx0 = cx + 20.0;
                ui::label(rx0, 96.0, "Invite-code friends", 24.0, ui::L_TEAL);
                let mut join_local: Option<String> = None;
                let mut remove_local: Option<String> = None;
                for (i, f) in friends.list.iter().take(4).enumerate() {
                    let y = 108.0 + i as f32 * 62.0;
                    ui::panel_light(rx0, y, 520.0, 54.0);
                    ui::label(rx0 + 16.0, y + 34.0, &f.username, 22.0, ui::L_TEXT);
                    match presence.get(&f.username) {
                        Some(Some((game_name, count, max, _host))) => {
                            ui::label(rx0 + 180.0, y + 34.0, &format!("in {game_name} ({count}/{max})"), 17.0, ui::L_TEAL);
                            if ui::button_light(rx0 + 356.0, y + 7.0, 84.0, 40.0, "Join", true) {
                                join_local = Some(f.address.clone());
                            }
                        }
                        Some(None) => {
                            ui::label(rx0 + 180.0, y + 34.0, "Offline", 17.0, ui::L_MUTED);
                        }
                        None => {
                            ui::label(rx0 + 180.0, y + 34.0, "Checking...", 17.0, ui::L_MUTED);
                        }
                    }
                    if ui::button_light(rx0 + 452.0, y + 7.0, 56.0, 40.0, "X", false) {
                        remove_local = Some(f.username.clone());
                    }
                }
                if friends.list.is_empty() {
                    ui::label(rx0, 140.0, "None - account friends above are the main way now.", 17.0, ui::L_MUTED);
                }
                if let Some(name) = remove_local {
                    friends.remove(&name);
                    let _ = save_friends(&friends);
                }
                if let Some(addr_input) = join_local {
                    if let Some(addr) = net::resolve_address(&addr_input) {
                        match join_and_play(&addr, &username, avatar) {
                            Ok(g) => {
                                paused = false;
                                game = Some(g);
                                screen = Screen::Play;
                            }
                            Err(e) => friends_status = e,
                        }
                    }
                }
                let fy = screen_height() - 150.0;
                ui::label(rx0, fy, "Add invite-code friend", 19.0, ui::L_TEXT);
                if ui::text_field_light_plain(rx0, fy + 10.0, 200.0, 42.0, &friend_name.clone(), "Username", focus_field == 3) {
                    focus_field = 3;
                }
                if ui::text_field_light_plain(rx0 + 210.0, fy + 10.0, 200.0, 42.0, &friend_addr.clone(), "Code or IP:port", focus_field == 4) {
                    focus_field = 4;
                }
                if focus_field == 3 {
                    ui::edit_text(&mut friend_name, 24);
                }
                if focus_field == 4 {
                    ui::edit_text(&mut friend_addr, 40);
                }
                if ui::button_light(rx0 + 420.0, fy + 10.0, 100.0, 42.0, "Add", true) {
                    sounds.click();
                    if friend_name.trim().is_empty() {
                        friends_status = "Type your friend's username first.".into();
                    } else if net::resolve_address(friend_addr.trim()).is_none() {
                        friends_status = "That code/address doesn't look right (SOWA-XXXXX-XXXXX or IP:port).".into();
                    } else {
                        friends.add(&friend_name, &friend_addr);
                        let _ = save_friends(&friends);
                        friends_status = format!("Added {}!", friend_name.trim());
                        friend_name.clear();
                        friend_addr.clear();
                        presence_timer = 99.0;
                    }
                }
                if !friends_status.is_empty() {
                    ui::centered_fit(cx, screen_height() - 76.0, &friends_status.clone(), 18.0, screen_width() - 80.0, ui::L_TEAL);
                }
                if ui::button_light(cx - 110.0, screen_height() - 62.0, 220.0, 46.0, "Back", false)
                    || is_key_pressed(KeyCode::Escape)
                {
                    focus_field = 0;
                    screen = Screen::Home;
                }
            }
            Screen::Avatar => {
                clear_background(ui::BG);
                let cx = screen_width() / 2.0;
                ui::floating_panel(72.0, 10.0, screen_width() - 144.0, screen_height() - 20.0);
                ui::halftone(screen_width() - 220.0, 96.0, 130.0, 64.0, ui::ACCENT);
                ui::heading2_centered(cx, 78.0, "Your", "Avatar", 46.0);
                ui::panel_light(cx - 430.0, 110.0, 300.0, 430.0);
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
                    ui::label(cx - 90.0, y, name, 23.0, ui::L_TEXT);
                    let current = [avatar.skin, avatar.shirt, avatar.pants, avatar.hat_color][*slot];
                    for (i, sw) in SWATCHES.iter().enumerate() {
                        let x = cx - 90.0 + i as f32 * 48.0;
                        ui::rounded(x, y + 12.0, 40.0, 40.0, 9.0, Color::from_rgba(sw[0], sw[1], sw[2], 255));
                        if current == *sw {
                            ui::rounded_lines(x - 3.0, y + 9.0, 46.0, 46.0, 11.0, ui::ACCENT);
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
                ui::label(cx - 90.0, 492.0, "Hat style", 23.0, ui::L_TEXT);
                for (i, hat) in HatStyle::ALL.iter().enumerate() {
                    if ui::button_light(cx - 90.0 + i as f32 * 128.0, 505.0, 120.0, 44.0, hat.label(), avatar.hat == *hat) {
                        avatar.hat = *hat;
                        changed = true;
                    }
                }
                if changed {
                    sounds.click();
                    let _ = save_avatar(&avatar);
                    if let Some(sess) = &session {
                        let (sess2, av) = (sess.clone(), avatar);
                        std::thread::spawn(move || {
                            let _ = supabase::sync_avatar(&sess2, &av);
                        });
                    }
                }
                ui::centered(cx, screen_height() - 88.0, "Saved automatically + synced to your account", 15.0, ui::L_MUTED);
                if ui::button_light(cx - 110.0, screen_height() - 72.0, 220.0, 50.0, "Back", true)
                    || is_key_pressed(KeyCode::Escape)
                {
                    sounds.click();
                    screen = Screen::Home;
                }
            }

            Screen::Shop => {
                clear_background(ui::BG);
                let sw = screen_width();
                let sh = screen_height();
                let (px, py, pw, ph) = (72.0, 10.0, sw - 82.0, sh - 92.0);
                ui::floating_panel(px, py, pw, ph);
                let cx0 = px + 28.0;
                let cw = pw - 56.0;
                ui::glow(cx0 + cw * 0.84, py + 64.0, 240.0, ui::ACCENT2);
                ui::halftone(cx0 + cw * 0.88, py + 66.0, cw * 0.11, 54.0, ui::ACCENT);
                ui::heading2(cx0, py + 56.0, "Sowa", "Shop", 48.0);
                ui::label(cx0, py + 84.0, "Spend Sowas on hats, shirts and trails. Earn by playing, winning, publishing.", 16.0, ui::MUTED);
                // wallet card
                ui::panel_light(cx0, py + 96.0, cw, 78.0);
                ui::coin_icon(cx0 + 44.0, py + 135.0, 24.0);
                ui::label(cx0 + 84.0, py + 130.0, &format!("{} Sowas", wallet.balance), 29.0, ui::TEXT);
                ui::label(cx0 + 84.0, py + 156.0,
                    if wallet_server { "Server wallet - balance is saved to your account." }
                    else if !wallet_known { "Checking your wallet... buying unlocks in a sec." }
                    else { "Local wallet - owner: paste docs/currency.sql in Supabase to make balances server-side." },
                    15.0, ui::MUTED);
                let daily_done = wallet.last_daily_day == wallet::today_day() && !wallet_server;
                if ui::button_light_icon(cx0 + cw - 252.0, py + 111.0, 228.0, 48.0, Some(ui::IconKind::Coin),
                    if daily_done { "Daily claimed" } else { "Claim daily +50" }, !daily_done)
                {
                    sounds.click();
                    if !wallet_known {
                        shop_status = "Still checking your wallet - try again in a sec.".into();
                    } else if wallet_rx.is_some() {
                        shop_status = "One sec - finishing the last wallet action...".into();
                    } else if wallet_server {
                        if let Some(sess) = &session {
                            let (tx, rx) = std::sync::mpsc::channel();
                            let sess2 = sess.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send(supabase::claim_daily(&sess2));
                            });
                            wallet_rx = Some(rx);
                        }
                    } else {
                        match wallet.claim_daily(wallet::today_day()) {
                            Ok(n) => {
                                shop_status = format!("+{n} Sowas claimed!");
                                wallet::save_wallet(&wallet);
                            }
                            Err(e) => shop_status = e,
                        }
                    }
                }
                // catalog grid: square-ish cards, halftone preview area
                let cols = ((cw / 210.0) as usize).clamp(3, 6);
                let gap = 12.0;
                let card_w = (cw - gap * (cols as f32 - 1.0)) / cols as f32;
                let card_h = 126.0;
                let mut buy_id: Option<&'static str> = None;
                let mut equip_id: Option<Option<String>> = None;
                for (i, it) in wallet::CATALOG.iter().enumerate() {
                    let gx = cx0 + (i % cols) as f32 * (card_w + gap);
                    let gy = py + 188.0 + (i / cols) as f32 * (card_h + gap);
                    if gy + card_h > py + ph - 36.0 { break; }
                    let hov = ui::hovered(gx, gy, card_w, card_h);
                    ui::card(gx, gy - if hov { 3.0 } else { 0.0 }, card_w, card_h);
                    ui::halftone_rect(gx + 6.0, gy + 6.0, card_w - 12.0, 62.0, ui::ACCENT, 0.12);
                    let mut pav = avatar;
                    match it.kind {
                        ItemKind::Hat => { pav.hat = it.hat.unwrap_or(HatStyle::Cap); pav.hat_color = it.color; }
                        ItemKind::ShirtColor => { pav.shirt = it.color; }
                        ItemKind::Trail => {}
                    }
                    if it.kind == ItemKind::Trail {
                        for k in 0..5 {
                            let c = Color::from_rgba(it.color[0], it.color[1], it.color[2], (60 + k * 45) as u8);
                            draw_circle(gx + 34.0 + k as f32 * 22.0, gy + 50.0 - k as f32 * 7.0, 7.0 + k as f32 * 2.0, c);
                        }
                        ui::avatar_mini(gx + card_w - 42.0, gy + 10.0, 13.0, &pav);
                    } else {
                        ui::avatar_mini(gx + card_w / 2.0, gy + 8.0, 17.0, &pav);
                    }
                    ui::centered(gx + card_w / 2.0, gy + 80.0, it.name, 17.0, ui::TEXT);
                    let owned = wallet.owns(it.id);
                    let equipped = wallet.equipped_trail.as_deref() == Some(it.id);
                    if owned {
                        let label = if equipped { "Equipped" } else { "Equip" };
                        if ui::button_light(gx + 14.0, gy + card_h - 42.0, card_w - 28.0, 34.0, label, equipped) {
                            equip_id = Some(if equipped { None } else { Some(it.id.to_string()) });
                            match it.kind {
                                ItemKind::Hat => { avatar.hat = it.hat.unwrap_or(HatStyle::Cap); avatar.hat_color = it.color; }
                                ItemKind::ShirtColor => { avatar.shirt = it.color; }
                                ItemKind::Trail => {}
                            }
                            let _ = save_avatar(&avatar);
                            if let Some(sess) = &session {
                                let (sess2, av) = (sess.clone(), avatar);
                                std::thread::spawn(move || { let _ = supabase::sync_avatar(&sess2, &av); });
                            }
                            shop_status = format!("{} equipped!", it.name);
                        }
                    } else {
                        let label = format!("{} Sowas", it.price);
                        if ui::button_light_icon(gx + 14.0, gy + card_h - 42.0, card_w - 28.0, 34.0,
                            Some(ui::IconKind::Coin), &label, wallet.balance >= it.price)
                        {
                            buy_id = Some(it.id);
                        }
                    }
                }
                if let Some(id) = buy_id {
                    sounds.click();
                    if !wallet_known {
                        shop_status = "Still checking your wallet - try again in a sec.".into();
                    } else if wallet_rx.is_some() {
                        shop_status = "One sec - finishing the last wallet action...".into();
                    } else if wallet_server {
                        if let Some(sess) = &session {
                            let (tx, rx) = std::sync::mpsc::channel();
                            let sess2 = sess.clone();
                            std::thread::spawn(move || {
                                let _ = tx.send(supabase::buy_item(&sess2, id));
                            });
                            wallet_rx = Some(rx);
                            shop_status = "Buying...".into();
                        }
                    } else {
                        match wallet.buy(id) {
                            Ok(it) => {
                                shop_status = format!("Bought {}! Equip it below.", it.name);
                                wallet::save_wallet(&wallet);
                            }
                            Err(e) => shop_status = e,
                        }
                    }
                }
                if let Some(eq) = equip_id {
                    let is_trail = eq.as_deref().and_then(wallet::item).map(|i| i.kind == ItemKind::Trail).unwrap_or(true);
                    if is_trail {
                        wallet.equipped_trail = eq.clone();
                        wallet::save_wallet(&wallet);
                        if wallet_server && wallet_rx.is_none() {
                            if let Some(sess) = &session {
                                let (tx, rx) = std::sync::mpsc::channel();
                                let sess2 = sess.clone();
                                std::thread::spawn(move || {
                                    let _ = tx.send(supabase::equip_trail(&sess2, eq.as_deref()));
                                });
                                wallet_rx = Some(rx);
                            }
                        }
                    }
                }
                if !shop_status.is_empty() {
                    ui::label(cx0, py + ph - 14.0, &shop_status.clone(), 15.0, ui::ACCENT2);
                }
                if !wallet.history.is_empty() {
                    ui::label(cx0 + cw - 320.0, py + ph - 14.0, &wallet.history[0].clone(), 14.0, ui::MUTED);
                }
                if let Some(action) = draw_rail(7, &avatar, &[], sh) {
                    match action {
                        RailAction::Nav(4) => { acct_timer = 99.0; screen = Screen::Friends; }
                        RailAction::Nav(5) | RailAction::Avatar => screen = Screen::Avatar,
                        RailAction::Nav(7) => {}
                        RailAction::Nav(6) => { games = load_library(); screen = Screen::Multi; }
                        RailAction::Nav(id) => {
                            list_mode = match id { 2 => 1, 3 => 2, _ => 0 };
                            screen = Screen::Home;
                        }
                        RailAction::Thumb(_) => {}
                    }
                }
                if is_key_pressed(KeyCode::Escape) {
                    screen = Screen::Home;
                }
                match draw_bottom_bar(sw, sh, &avatar, &username, wallet.balance, "Back to games", "Continue playing", acct_friends.incoming.len()) {
                    BarAction::Primary => screen = Screen::Home,
                    BarAction::Friends => { acct_timer = 99.0; screen = Screen::Friends; }
                    BarAction::Shop => {}
                    BarAction::HowTo => screen = Screen::HowTo,
                    BarAction::Logout => {
                        if let Some(sess) = session.take() {
                            std::thread::spawn(move || supabase::logout(&sess));
                        }
                        login_pass.clear();
                        screen = Screen::Login;
                    }
                    BarAction::None => {}
                }
            }
            Screen::Play | Screen::Win => {
                let won = matches!(screen, Screen::Win);
                if let Some(g) = game.as_mut() {
                    if !won && !chat_typing && is_key_pressed(KeyCode::Escape) {
                        paused = !paused;
                        sounds.click();
                    }
                    // Never strand a hidden/grabbed cursor over menus.
                    if paused || won || !is_mouse_button_down(MouseButton::Right) {
                        set_cursor_grab(false);
                        show_mouse(true);
                    }
                    if !won && !paused {
                        g.time += dt;
                        g.play_time += dt;
                        // Roblox-style camera: hold right mouse to orbit
                        // (cursor captured + hidden), wheel zooms to
                        // first-person, everything smoothly damped.
                        if is_mouse_button_pressed(MouseButton::Right) {
                            set_cursor_grab(true);
                            show_mouse(false);
                        }
                        if is_mouse_button_released(MouseButton::Right) {
                            set_cursor_grab(false);
                            show_mouse(true);
                        }
                        if is_mouse_button_down(MouseButton::Right) {
                            let d = mouse_delta_position();
                            g.cam_yaw_t -= d.x * 3.4;
                            g.cam_pitch_t = (g.cam_pitch_t + d.y * 3.4).clamp(-0.35, 1.35);
                        }
                        let (_, wy) = mouse_wheel();
                        if wy != 0.0 {
                            g.cam_dist_t = (g.cam_dist_t * (1.0 - wy * 0.12)).clamp(1.2, 42.0);
                        }
                        let damp = 1.0 - (-18.0 * dt).exp();
                        g.cam.yaw += (g.cam_yaw_t - g.cam.yaw) * damp;
                        g.cam.pitch += (g.cam_pitch_t - g.cam.pitch) * damp;
                        g.cam.dist += (g.cam_dist_t - g.cam.dist) * (1.0 - (-12.0 * dt).exp());

                        // Movement relative to camera yaw. Camera looks toward -forward of yaw.
                        let fwd = vec3(-g.cam.yaw.sin(), 0.0, -g.cam.yaw.cos());
                        let right = vec3(fwd.z * -1.0, 0.0, fwd.x).normalize_or_zero();
                        let mut wish = Vec3::ZERO;
                        if chat_typing {
                            // typing in chat: no movement
                        } else if is_key_down(KeyCode::W) {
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
                            let sprint = if is_key_down(KeyCode::LeftShift) { 1.45 } else { 1.0 };
                            wish = wish.normalize() * WALK_SPEED * sprint;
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
                        if ev.button || ev.teleported {
                            sounds.checkpoint();
                        }
                        if ev.won {
                            sounds.win();
                            screen = Screen::Win;
                        }
                        if is_key_pressed(KeyCode::R) && !chat_typing {
                            g.restart();
                        }
                        // --- multiplayer sync ---
                        if let Some(ng) = g.net.as_mut() {
                            if let Some(rx) = &ng.server_rx {
                                if let Ok(id) = rx.try_recv() {
                                    ng.server_id = Some(id);
                                    ng.server_rx = None;
                                }
                            }
                            ng.send_timer += dt;
                            if ng.send_timer >= 0.05 {
                                ng.send_timer = 0.0;
                                ng.client.send(&Msg::State {
                                    pos: g.player.pos,
                                    yaw: g.player.facing,
                                    walk_phase: g.player.walk_phase,
                                    on_ground: g.player.on_ground,
                                });
                            }
                            // Cap messages per frame; never trust a server:
                            // sanitize strings, clamp numbers, replace the
                            // remote set (departed/fake players expire).
                            for _ in 0..64 {
                                let msg = match ng.client.incoming.try_recv() {
                                    Ok(m) => m,
                                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                        if !ng.disconnected {
                                            ng.disconnected = true;
                                            ng.chat.push("Connection lost - leave and rejoin to reconnect.".into());
                                        }
                                        break;
                                    }
                                };
                                match msg {
                                    Msg::Snapshot { players } => {
                                        let mut next = std::collections::HashMap::new();
                                        for mut rp in players.into_iter().take(50) {
                                            if rp.id == ng.client.my_id { continue; }
                                            rp.username = sowa_core::model::sanitize_text(&rp.username, 24);
                                            for i in 0..3 {
                                                if !rp.pos[i].is_finite() { rp.pos[i] = 0.0; }
                                                rp.pos[i] = rp.pos[i].clamp(-500.0, 500.0);
                                            }
                                            if !rp.yaw.is_finite() { rp.yaw = 0.0; }
                                            if !rp.walk_phase.is_finite() { rp.walk_phase = 0.0; }
                                            next.insert(rp.id, rp);
                                        }
                                        ng.remotes = next;
                                    }
                                    Msg::Chat { from, text } => {
                                        ng.chat.push(format!(
                                            "{}: {}",
                                            sowa_core::model::sanitize_text(&from, 24),
                                            sowa_core::model::sanitize_text(&text, 160)
                                        ));
                                    }
                                    Msg::Notice { text } | Msg::Error { text } => {
                                        ng.chat.push(sowa_core::model::sanitize_text(&text, 200));
                                    }
                                    _ => {}
                                }
                            }
                            if ng.chat.len() > 30 {
                                let excess = ng.chat.len() - 30;
                                ng.chat.drain(..excess);
                            }
                        }
                        // Chat input
                        if g.net.is_some() {
                            if chat_typing {
                                if is_key_pressed(KeyCode::Enter) {
                                    let mut sent = chat_input.trim().is_empty();
                                    if !sent {
                                        if let Some(ng) = g.net.as_mut() {
                                            sent = ng.client.send(&Msg::Chat {
                                                from: username.clone(),
                                                text: chat_input.clone(),
                                            });
                                            if !sent && !ng.disconnected {
                                                ng.disconnected = true;
                                                ng.chat.push("Connection lost - message not sent.".into());
                                            }
                                        }
                                    }
                                    if sent {
                                        chat_input.clear();
                                    }
                                    chat_typing = false;
                                } else if is_key_pressed(KeyCode::Escape) {
                                    chat_typing = false;
                                    paused = false;
                                } else {
                                    ui::edit_text(&mut chat_input, 160);
                                }
                            } else if is_key_pressed(KeyCode::Enter) {
                                chat_typing = true;
                            }
                        }
                    }
                    g.cam.target = vec3(g.player.pos[0], g.player.pos[1] + 1.2, g.player.pos[2]);

                    clear_background(sky_color(&g.place));
                    set_camera(&g.cam.camera());
                    draw_place(&g.place, g.time, Some(&g.player.collected), None);
                    draw_dynamic(&g.place, &g.player, g.time);
                    if g.cam.dist > 2.4 {
                        draw_avatar_custom(&g.player, &avatar);
                    }
                    // equipped trail: fading spheres along recent path
                    if let Some(tc) = wallet.trail_color() {
                        trail_hist.push([g.player.pos[0], g.player.pos[1] + 0.6, g.player.pos[2]]);
                        if trail_hist.len() > 42 {
                            trail_hist.remove(0);
                        }
                        let rainbow = wallet.equipped_trail.as_deref() == Some("trail_rainbow");
                        for (i, tp) in trail_hist.iter().enumerate() {
                            let f = i as f32 / trail_hist.len().max(1) as f32;
                            let c = if rainbow {
                                let hue = (g.time * 0.7 + f) % 1.0;
                                let (r, gg, b) = (
                                    (hue * 6.0).sin().abs(),
                                    ((hue + 0.33) * 6.0).sin().abs(),
                                    ((hue + 0.66) * 6.0).sin().abs(),
                                );
                                Color::new(r, gg, b, f * 0.75)
                            } else {
                                Color::from_rgba(tc[0], tc[1], tc[2], (f * 190.0) as u8)
                            };
                            draw_sphere(vec3(tp[0], tp[1], tp[2]), 0.10 + f * 0.22, None, c);
                        }
                    } else if !trail_hist.is_empty() {
                        trail_hist.clear();
                    }
                    if let Some(ng) = &g.net {
                        for rp in ng.remotes.values() {
                            let mut fake = PlayerState::new(&g.place);
                            fake.pos = rp.pos;
                            fake.facing = rp.yaw;
                            fake.walk_phase = rp.walk_phase;
                            fake.on_ground = rp.on_ground;
                            draw_avatar_custom(&fake, &rp.avatar);
                        }
                    }
                    set_default_camera();
                    if g.place.fog {
                        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.85, 0.9, 0.95, 0.18));
                    }
                    // Remote username labels (projected)
                    if let Some(ng) = &g.net {
                        let eye = g.cam.eye();
                        let fwd = (g.cam.target - eye).normalize_or_zero();
                        let right = fwd.cross(vec3(0.0, 1.0, 0.0)).normalize_or_zero();
                        let up = right.cross(fwd);
                        let tan = (62.0f32.to_radians() / 2.0).tan();
                        let aspect = screen_width() / screen_height().max(1.0);
                        for rp in ng.remotes.values() {
                            let head = vec3(rp.pos[0], rp.pos[1] + 1.9, rp.pos[2]) - eye;
                            let z = head.dot(fwd);
                            if z > 0.5 {
                                let sx = screen_width() / 2.0 + (head.dot(right) / z) / (tan * aspect) * screen_width() / 2.0;
                                let sy = screen_height() / 2.0 - (head.dot(up) / z) / tan * screen_height() / 2.0;
                                ui::centered(sx + 1.0, sy + 1.0, &rp.username, 19.0, Color::new(0.0, 0.0, 0.0, 0.7));
                                ui::centered(sx, sy, &rp.username, 19.0, WHITE);
                            }
                        }
                        // Player list top-right, chat top-left (Roblox placement)
                        ui::panel(screen_width() - 252.0, 76.0, 236.0, 44.0 + (ng.remotes.len() + 1) as f32 * 24.0);
                        ui::icon(ui::IconKind::Friends, screen_width() - 226.0, 95.0, 20.0, ui::ACCENT2);
                        ui::label(screen_width() - 208.0, 102.0, &format!("Players ({})", ng.remotes.len() + 1), 19.0, ui::ACCENT2);
                        ui::label(screen_width() - 238.0, 126.0, &format!("{username} (you)"), 18.0, ui::TEXT);
                        for (i, rp) in ng.remotes.values().enumerate() {
                            ui::label(screen_width() - 238.0, 150.0 + i as f32 * 24.0, &rp.username, 18.0, ui::TEXT);
                        }
                        ui::panel(12.0, 112.0, 470.0, 30.0);
                        ui::icon(ui::IconKind::Server, 30.0, 127.0, 17.0, ui::ACCENT2);
                        ui::label(44.0, 133.0, &ng.host_info.clone(), 17.0, ui::TEXT);
                        let chat_y = 176.0;
                        for (i, line) in ng.chat.iter().rev().take(6).enumerate() {
                            let ly = chat_y + (5 - i) as f32 * 22.0;
                            ui::label(17.0, ly + 1.0, line, 18.0, Color::new(0.0, 0.0, 0.0, 0.65));
                            ui::label(16.0, ly, line, 18.0, WHITE);
                        }
                        if chat_typing {
                            ui::panel(14.0, screen_height() - 108.0, 520.0, 40.0);
                            ui::label(24.0, screen_height() - 82.0, &format!("Chat: {chat_input}_"), 19.0, ui::TEXT);
                        } else {
                            ui::label(16.0, screen_height() - 82.0, "ENTER chat", 17.0, WHITE);
                        }
                    }
                    if let Some(msg) = &g.player.message {
                        let w = ui::text_width(msg, 21.0) + 36.0;
                        ui::panel(screen_width() / 2.0 - w / 2.0, screen_height() - 162.0, w, 46.0);
                        ui::centered(screen_width() / 2.0, screen_height() - 132.0, msg, 21.0, ui::TEXT);
                    }

                    // HUD
                    ui::panel(16.0, 16.0, 330.0, 86.0);
                    ui::logo(28.0, 28.0, 34.0);
                    ui::label(74.0, 48.0, &g.place.name, 24.0, ui::TEXT);
                    ui::icon(ui::IconKind::Coin, 44.0, 74.0, 20.0, Color::new(1.0, 0.85, 0.3, 1.0));
                    ui::label(
                        62.0,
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
                    if ui::button_icon_color(screen_width() - 316.0, 16.0, 140.0, 46.0, ui::IconKind::Redo, "Restart", false, Some(ui::CARD)) {
                        g.restart();
                        screen = Screen::Play;
                    }
                    if ui::button_icon_color(screen_width() - 162.0, 16.0, 146.0, 46.0, ui::IconKind::Menu, "Menu", false, Some(ui::CARD)) {
                        sounds.click();
                        paused = false;
                        games = load_library();
                        screen = Screen::Home;
                    }
                    ui::label(
                        16.0,
                        screen_height() - 16.0,
                        "WASD move  |  SPACE jump  |  hold RIGHT MOUSE to orbit  |  wheel zoom  |  ESC pause",
                        18.0,
                        WHITE,
                    );

                    if paused && !won {
                        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.5));
                        let cx = screen_width() / 2.0;
                        let cy = screen_height() / 2.0;
                        ui::panel(cx - 190.0, cy - 190.0, 380.0, 380.0);
                        ui::heading2_centered(cx, cy - 118.0, "Game", "Paused", 44.0);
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
                        ui::heading2_centered(cx, cy - 95.0, "YOU", "WIN!", 58.0);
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
        // Ctrl+K command palette (keyboard-first)
        palette.handle_toggle();
        if palette.open {
            let items: [(&str, &str); 10] = [
                ("Go to Home", ""),
                ("Discover games", ""),
                ("My Games", ""),
                ("Live Servers", ""),
                ("Friends", ""),
                ("Avatar", ""),
                ("Shop - spend Sowas", ""),
                ("Claim daily +50 Sowas", ""),
                ("Multiplayer - host or join", ""),
                ("How to play", ""),
            ];
            if let Some(choice) = palette.draw(&items) {
                sounds.click();
                match choice {
                    0 | 1 => { list_mode = 0; screen = Screen::Home; }
                    2 => { list_mode = 1; screen = Screen::Home; }
                    3 => { list_mode = 2; screen = Screen::Home; }
                    4 => { acct_timer = 99.0; screen = Screen::Friends; }
                    5 => screen = Screen::Avatar,
                    6 => screen = Screen::Shop,
                    7 => {
                        if wallet_server {
                            if let Some(sess) = &session {
                                let (tx, rx) = std::sync::mpsc::channel();
                                let sess2 = sess.clone();
                                std::thread::spawn(move || {
                                    let _ = tx.send(supabase::claim_daily(&sess2));
                                });
                                wallet_rx = Some(rx);
                            }
                        } else {
                            match wallet.claim_daily(wallet::today_day()) {
                                Ok(n) => { status = format!("+{n} Sowas claimed!"); wallet::save_wallet(&wallet); }
                                Err(e) => status = e,
                            }
                        }
                        screen = Screen::Shop;
                    }
                    8 => { games = load_library(); screen = Screen::Multi; }
                    _ => screen = Screen::HowTo,
                }
            }
        }
        if bench.is_some() {
            bench_frames += 1;
            if bench_frames > 60 {
                bench_time += dt as f64;
            }
            if bench_frames >= 360 {
                let avg_ms = bench_time / 300.0 * 1000.0;
                println!("BENCH state={} avg_frame_ms={:.2} fps={:.1}", bench.as_deref().unwrap_or(""), avg_ms, 1000.0 / avg_ms);
                std::process::exit(0);
            }
        }
        recent_timer += dt;
        if recent_timer > 5.0 {
            recent_timer = 0.0;
            recent_names = load_recent();
        }
        if let Some((_, path)) = &shot {
            shot_frames += 1;
            if shot_frames >= 25 {
                get_screen_data().export_png(path);
                std::process::exit(0);
            }
        }
        next_frame().await;
    }
}
