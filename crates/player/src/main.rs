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
use sowa_core::places::demo_place;
use sowa_core::render::{draw_avatar_custom, draw_dynamic, draw_place, sky_color, OrbitCam};
use sowa_core::sound::Sounds;
use sowa_core::supabase::{self, FriendsData, LiveServer, OnlineGame, Session};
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
    Login,
    Home,
    HowTo,
    Avatar,
    Multi,
    Friends,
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
    // If a server is already running on the port (previous session),
    // joining it is fine too.
    let _ = net::start_server(
        &format!("0.0.0.0:{}", net::DEFAULT_PORT),
        place.to_json(),
        username.to_string(),
        gname,
    );
    let ip = net::local_ip().unwrap_or_else(|| "127.0.0.1".into());
    let addr = format!("{ip}:{}", net::DEFAULT_PORT);
    let code = net::invite_code(&addr).unwrap_or_default();
    let (client, _json, players) =
        Client::connect(&format!("127.0.0.1:{}", net::DEFAULT_PORT), username, avatar)?;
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
        remotes: players.into_iter().map(|p| (p.id, p)).collect(),
        client,
        chat: vec![format!("Server started! Friends join with code {code} or {addr}")],
        send_timer: 0.0,
        host_info: format!("Invite code: {code}   ({addr})"),
        addr,
        hosting: true,
        server_id: None,
        server_rx,
    });
    Ok(g)
}

/// Join someone else's server by address.
fn join_and_play(addr: &str, username: &str, avatar: Avatar) -> Result<Game, String> {
    let (client, json, players) = Client::connect(addr, username, avatar)?;
    let place = Place::from_json(&json).map_err(|e| format!("Bad place data: {e}"))?;
    let mut g = Game::new(place);
    g.net = Some(NetGame {
        remotes: players.into_iter().map(|p| (p.id, p)).collect(),
        client,
        chat: vec![format!("Joined {addr}")],
        send_timer: 0.0,
        host_info: format!("Connected to {addr}"),
        addr: addr.to_string(),
        hosting: false,
        server_id: None,
        server_rx: None,
    });
    Ok(g)
}

fn fmt_time(s: f32) -> String {
    format!("{}:{:05.2}", (s / 60.0) as i32, s % 60.0)
}

#[macroquad::main(window_conf)]
async fn main() {
    if install::wants_uninstall() {
        install::uninstall();
        return;
    }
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
                    clear_background(Color::new(0.07, 0.09, 0.17, 1.0));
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
    let mut install_status = String::new();
    // --- Supabase account state ---
    let mut session: Option<Session> = None;
    let mut auth_rx: Option<Receiver<Result<Session, String>>> = None;
    let mut auth_status = String::new();
    let mut login_user = String::new();
    let mut login_pass = String::new();
    let mut signup_mode = false;
    if let Some(stored) = supabase::load_session() {
        login_user = stored.username.clone();
        auth_status = format!("Signing in as {}...", stored.username);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(supabase::refresh(&stored));
        });
        auth_rx = Some(rx);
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

    loop {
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
                        }
                    }
                    Err(e) => {
                        supabase::clear_session();
                        auth_status = e;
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
            Screen::Login => {
                clear_background(Color::new(0.07, 0.09, 0.17, 1.0));
                let cx = screen_width() / 2.0;
                ui::centered(cx, 120.0, "SOWA", 92.0, ui::TEXT);
                ui::centered(cx, 158.0, "Log in to play with friends", 22.0, ui::MUTED);
                ui::panel(cx - 240.0, 190.0, 480.0, 330.0);
                ui::label(cx - 200.0, 238.0, "Username", 20.0, ui::MUTED);
                if ui::text_field(cx - 200.0, 248.0, 400.0, 48.0, &login_user.clone(), "Username", focus_field == 10) {
                    focus_field = 10;
                }
                ui::label(cx - 200.0, 330.0, "Password", 20.0, ui::MUTED);
                let masked = "*".repeat(login_pass.chars().count());
                if ui::text_field(cx - 200.0, 340.0, 400.0, 48.0, &masked, "Password", focus_field == 11) {
                    focus_field = 11;
                }
                if focus_field == 10 {
                    ui::edit_text(&mut login_user, 20);
                }
                if focus_field == 11 {
                    ui::edit_text(&mut login_pass, 64);
                }
                let busy = auth_rx.is_some();
                let main_label = if busy {
                    "Please wait..."
                } else if signup_mode {
                    "Sign up"
                } else {
                    "Log in"
                };
                if ui::button(cx - 200.0, 408.0, 400.0, 54.0, main_label, true) && !busy {
                    sounds.click();
                    auth_status = if signup_mode { "Creating account...".into() } else { "Logging in...".into() };
                    let (u, pw, su) = (login_user.clone(), login_pass.clone(), signup_mode);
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
                let switch_label = if signup_mode {
                    "Already have an account? Log in"
                } else {
                    "New to Sowa? Sign up"
                };
                if ui::button(cx - 200.0, 472.0, 400.0, 40.0, switch_label, false) {
                    signup_mode = !signup_mode;
                    auth_status.clear();
                }
                if !auth_status.is_empty() {
                    ui::centered(cx, 560.0, &auth_status, 19.0, ui::ACCENT2);
                }
            }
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
                    "Every game is a server - play with friends!",
                    22.0,
                    ui::MUTED,
                );

                // Account header
                ui::label(20.0, 40.0, &format!("{username}"), 22.0, ui::TEXT);
                if ui::button(20.0, 52.0, 120.0, 38.0, "Log out", false) {
                    sounds.click();
                    if let Some(sess) = session.take() {
                        std::thread::spawn(move || supabase::logout(&sess));
                    }
                    login_pass.clear();
                    screen = Screen::Login;
                }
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
                    match host_and_play(demo_place(), &username, avatar, session.clone(), None) {
                        Ok(g) => {
                            paused = false;
                            game = Some(g);
                            screen = Screen::Play;
                        }
                        Err(e) => status = e,
                    }
                }
                // Avatar preview + customize entry
                ui::panel(cx + 360.0, 175.0, 190.0, 300.0);
                ui::centered(cx + 455.0, 208.0, "Your avatar", 21.0, ui::TEXT);
                draw_avatar_preview(cx + 455.0, 245.0, 42.0, &avatar);
                if ui::button(cx + 380.0, 415.0, 150.0, 44.0, "Customize", true) {
                    sounds.click();
                    screen = Screen::Avatar;
                }

                // Tabs: Online Games / My Games / Servers
                for (i, name) in ["Online Games", "My Games", "Servers"].iter().enumerate() {
                    if ui::button(cx - 330.0 + i as f32 * 168.0, 308.0, 160.0, 40.0, name, list_mode == i) {
                        sounds.click();
                        list_mode = i;
                        scroll = 0.0;
                    }
                }
                if ui::button(cx + 190.0, 308.0, 140.0, 40.0, "Refresh", false) {
                    sounds.click();
                    games = load_library();
                    if let Some(sess) = &session {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let sess2 = sess.clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(supabase::fetch_online_games(&sess2));
                        });
                        online_rx = Some(rx);
                        let (tx, rx) = std::sync::mpsc::channel();
                        let sess2 = sess.clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(supabase::fetch_servers(&sess2));
                        });
                        servers_rx = Some(rx);
                    }
                    status = "Refreshing...".into();
                }
                let (_, wy) = mouse_wheel();
                scroll = (scroll - wy * 30.0).max(0.0);
                let mut y = 360.0 - scroll;
                if list_mode == 0 {
                    if online_games.is_empty() {
                        ui::label(cx - 330.0, 392.0, "No online games yet - publish one from Sowa Studios!", 19.0, ui::MUTED);
                    }
                    let mut play_online: Option<String> = None;
                    for g in &online_games {
                        if y > 340.0 && y < screen_height() - 90.0 {
                            ui::panel(cx - 330.0, y, 660.0, 84.0);
                            ui::label(cx - 305.0, y + 36.0, &g.name, 27.0, ui::TEXT);
                            let desc = if g.description.is_empty() {
                                format!("by {}  |  {} plays", g.creator, g.plays)
                            } else {
                                format!("by {}  |  {} plays  |  {}", g.creator, g.plays, g.description)
                            };
                            ui::label(cx - 305.0, y + 64.0, &desc, 18.0, ui::MUTED);
                            if ui::button(cx + 150.0, y + 16.0, 155.0, 52.0, "PLAY", true) {
                                play_online = Some(g.id.clone());
                            }
                        }
                        y += 96.0;
                    }
                    if let Some(gid) = play_online {
                        sounds.click();
                        status = "Downloading game...".into();
                        if let Some(sess) = &session {
                            let sess2 = sess.clone();
                            let (tx, rx) = std::sync::mpsc::channel();
                            std::thread::spawn(move || {
                                let r = supabase::download_game(&sess2, &gid).and_then(|json| {
                                    Place::from_json(&json)
                                        .map(|p| (p, gid.clone()))
                                        .map_err(|e| format!("Bad place data: {e}"))
                                });
                                let _ = tx.send(r);
                            });
                            download_rx = Some(rx);
                        }
                    }
                } else if list_mode == 2 {
                    if live_servers.is_empty() {
                        ui::label(cx - 330.0, 392.0, "No servers running right now - press PLAY on a game to host one!", 19.0, ui::MUTED);
                    }
                    let mut join_addr2: Option<String> = None;
                    for sv in &live_servers {
                        if y > 340.0 && y < screen_height() - 90.0 {
                            ui::panel(cx - 330.0, y, 660.0, 84.0);
                            ui::label(cx - 305.0, y + 36.0, &sv.game_name, 27.0, ui::TEXT);
                            ui::label(
                                cx - 305.0,
                                y + 64.0,
                                &format!("host {}  |  {}/{} players  |  {}", sv.host_name, sv.player_count, sv.max_players, sv.address),
                                18.0,
                                ui::MUTED,
                            );
                            if ui::button(cx + 150.0, y + 16.0, 155.0, 52.0, "JOIN", true) {
                                join_addr2 = Some(sv.address.clone());
                            }
                        }
                        y += 96.0;
                    }
                    if let Some(addr) = join_addr2 {
                        sounds.click();
                        match join_and_play(&addr, &username, avatar) {
                            Ok(g) => {
                                paused = false;
                                game = Some(g);
                                screen = Screen::Play;
                            }
                            Err(e) => status = e,
                        }
                    }
                } else {
                    if games.is_empty() {
                        ui::label(cx - 330.0, 392.0, "Nothing here yet - open Sowa Studios, build a place, press Publish,", 19.0, ui::MUTED);
                        ui::label(cx - 330.0, 418.0, "then come back and hit Refresh. Your game will appear here.", 19.0, ui::MUTED);
                    }
                    let mut start: Option<Place> = None;
                    for g in &games {
                        if y > 340.0 && y < screen_height() - 90.0 {
                            ui::panel(cx - 330.0, y, 660.0, 84.0);
                            ui::label(cx - 305.0, y + 36.0, &g.name, 27.0, ui::TEXT);
                            let desc = if g.description.is_empty() {
                                format!("{} blocks  |  {} coins", g.blocks.len(), g.coin_total())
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
                        match host_and_play(g, &username, avatar, session.clone(), None) {
                            Ok(g) => {
                                paused = false;
                                game = Some(g);
                                screen = Screen::Play;
                            }
                            Err(e) => status = e,
                        }
                    }
                }
                if !status.is_empty() {
                    ui::centered(cx, screen_height() - 78.0, &status, 18.0, ui::ACCENT2);
                }
                if let Some(rel) = &update_info {
                    let label = format!("Update available {} - Update now", rel.tag);
                    if ui::button(cx - 260.0, 148.0, 520.0, 40.0, &label, true) {
                        update_status = "Downloading update...".into();
                        if let Some(url) = rel.asset_url("Sowa.exe").map(|s| s.to_string()) {
                            let tag = rel.tag.clone();
                            std::thread::spawn(move || {
                                if let Ok(path) = update::download_to_temp(&url, "Sowa.exe") {
                                    if update::apply_update(&path).is_ok() {
                                        update::store_tag(&tag);
                                        std::process::exit(0);
                                    }
                                }
                            });
                        }
                    }
                }
                if !update_status.is_empty() {
                    ui::centered(cx, screen_height() - 112.0, &update_status, 17.0, ui::ACCENT2);
                }
                if !install_status.is_empty() {
                    ui::centered(cx, screen_height() - 92.0, &install_status, 17.0, ui::ACCENT2);
                }
                let by = screen_height() - 62.0;
                if ui::button(cx - 520.0, by, 190.0, 44.0, "Multiplayer", true) {
                    sounds.click();
                    games = load_library();
                    screen = Screen::Multi;
                }
                if ui::button(cx - 320.0, by, 150.0, 44.0, "Friends", false) {
                    sounds.click();
                    presence_timer = 99.0;
                    screen = Screen::Friends;
                }
                if ui::button(cx - 160.0, by, 170.0, 44.0, "How to play", false) {
                    screen = Screen::HowTo;
                }
                if ui::button(cx + 20.0, by, 210.0, 44.0, "Check for updates", false) {
                    sounds.click();
                    update_status = "Checking for updates...".into();
                    manual_update_check = true;
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(update::check_in_background().recv().ok().flatten());
                    });
                    update_rx = Some(rx);
                }
                if install::is_installed() {
                    ui::label(cx + 250.0, by + 28.0, "Installed", 19.0, ui::ACCENT2);
                } else if ui::button(cx + 240.0, by, 230.0, 44.0, "Install on this PC", true) {
                    sounds.click();
                    match install::install_self("Sowa.exe", "SowaStudios.exe") {
                        Ok(path) => {
                            install::launch(&path);
                            std::process::exit(0);
                        }
                        Err(e) => install_status = e,
                    }
                }
            }
            Screen::HowTo => {
                clear_background(Color::new(0.07, 0.09, 0.17, 1.0));
                let cx = screen_width() / 2.0;
                ui::centered(cx, 110.0, "How to play", 52.0, ui::TEXT);
                let lines = [
                    "W A S D  -  move your avatar",
                    "SPACE  -  jump",
                    "Hold RIGHT MOUSE + drag  -  orbit camera",
                    "Mouse wheel  -  zoom camera",
                    "R  -  restart the game",
                    "ESC  -  pause menu (resume / restart / menu)",
                    "",
                    "Green pads bounce you, purple Mega Bounce launches you!",
                    "Blue Speed Pads make you run fast. Green Checkpoint",
                    "pads save your respawn spot. Red bricks are deadly.",
                    "Purple platforms move - ride them. Grab every coin,",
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
            Screen::Multi => {
                clear_background(Color::new(0.07, 0.09, 0.17, 1.0));
                let cx = screen_width() / 2.0;
                ui::centered(cx, 70.0, "Multiplayer", 48.0, ui::TEXT);
                ui::centered(cx, 102.0, "Host a server or join a friend's. Same wifi = easy; internet needs port-forward TCP 7777.", 18.0, ui::MUTED);
                ui::label(cx - 330.0, 150.0, "Playing as", 20.0, ui::MUTED);
                ui::label(cx - 330.0, 196.0, &username.clone(), 30.0, ui::TEXT);
                ui::label(cx + 10.0, 150.0, "Join: invite code or IP:port", 20.0, ui::MUTED);
                if ui::text_field(cx + 10.0, 160.0, 320.0, 44.0, &join_addr.clone(), "SOWA-XXXXX-XXXXX", focus_field == 2) {
                    focus_field = 2;
                }
                if focus_field == 2 {
                    ui::edit_text(&mut join_addr, 40);
                }
                // Host options
                ui::label(cx - 330.0, 250.0, "HOST A SERVER", 21.0, ui::ACCENT2);
                let mut host_place: Option<Place> = None;
                if ui::button(cx - 330.0, 262.0, 320.0, 50.0, "Host: Sky Hop Demo", true) {
                    host_place = Some(demo_place());
                }
                for (i, g) in games.iter().take(4).enumerate() {
                    if ui::button(cx - 330.0, 322.0 + i as f32 * 56.0, 320.0, 48.0, &format!("Host: {}", g.name), false) {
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
                ui::label(cx + 10.0, 250.0, "JOIN A SERVER", 21.0, ui::ACCENT2);
                if ui::button(cx + 10.0, 262.0, 320.0, 50.0, "Join server", true) {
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
                ui::label(cx + 10.0, 345.0, "Tip: host shows an invite code in chat.", 18.0, ui::MUTED);
                ui::label(cx + 10.0, 372.0, "Coins/enemies are per-player for now;", 18.0, ui::MUTED);
                ui::label(cx + 10.0, 399.0, "positions, avatars + chat are shared.", 18.0, ui::MUTED);
                if !multi_status.is_empty() {
                    ui::centered(cx, screen_height() - 110.0, &multi_status, 19.0, Color::new(1.0, 0.6, 0.5, 1.0));
                }
                if ui::button(cx - 110.0, screen_height() - 72.0, 220.0, 50.0, "Back", false)
                    || is_key_pressed(KeyCode::Escape)
                {
                    focus_field = 0;
                    screen = Screen::Home;
                }
            }
            Screen::Friends => {
                clear_background(Color::new(0.07, 0.09, 0.17, 1.0));
                let cx = screen_width() / 2.0;
                ui::centered(cx, 52.0, "Friends", 44.0, ui::TEXT);
                // Account friends poll every ~20s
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
                ui::label(lx, 96.0, "Account friends", 24.0, ui::ACCENT2);
                if ui::text_field(lx, 108.0, 340.0, 44.0, &add_username.clone(), "Friend's username", focus_field == 5) {
                    focus_field = 5;
                }
                if focus_field == 5 {
                    ui::edit_text(&mut add_username, 20);
                }
                if ui::button(lx + 352.0, 108.0, 168.0, 44.0, "Add friend", true) {
                    sounds.click();
                    if let Some(sess) = &session {
                        let (sess2, name) = (sess.clone(), add_username.clone());
                        friends_status = format!("Friend request sent to {}!", add_username.trim());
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
                        add_username.clear();
                    }
                }
                let mut y = 168.0;
                // Incoming requests
                let mut respond: Option<(String, bool)> = None;
                for req in acct_friends.incoming.iter().take(2) {
                    ui::panel(lx, y, 520.0, 54.0);
                    ui::label(lx + 16.0, y + 34.0, &format!("{} wants to be friends", req.username), 19.0, ui::TEXT);
                    if ui::button(lx + 330.0, y + 8.0, 88.0, 38.0, "Accept", true) {
                        respond = Some((req.id.clone(), true));
                    }
                    if ui::button(lx + 426.0, y + 8.0, 84.0, 38.0, "Decline", false) {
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
                    ui::label(lx, y + 24.0, "No friends yet - add one by username above!", 19.0, ui::MUTED);
                    y += 40.0;
                }
                let mut join_acct: Option<String> = None;
                let mut remove_acct: Option<String> = None;
                for f in acct_friends.friends.iter().take(5) {
                    ui::panel(lx, y, 520.0, 56.0);
                    ui::label(lx + 16.0, y + 36.0, &f.username, 23.0, ui::TEXT);
                    let online = f.fresh && f.status != "offline";
                    if online && f.status == "in_game" {
                        draw_circle(lx + 190.0, y + 28.0, 8.0, Color::new(0.3, 0.95, 0.45, 1.0));
                        ui::label(
                            lx + 206.0,
                            y + 36.0,
                            &format!("in {} ({})", f.game_name.clone().unwrap_or_default(), f.player_count),
                            18.0,
                            ui::ACCENT2,
                        );
                        if f.server_address.is_some()
                            && ui::button(lx + 356.0, y + 8.0, 84.0, 40.0, "Join", true)
                        {
                            join_acct = f.server_address.clone();
                        }
                    } else if online {
                        draw_circle(lx + 190.0, y + 28.0, 8.0, Color::new(0.3, 0.95, 0.45, 1.0));
                        ui::label(lx + 206.0, y + 36.0, "Online", 18.0, ui::ACCENT2);
                    } else {
                        draw_circle(lx + 190.0, y + 28.0, 8.0, Color::new(0.5, 0.5, 0.55, 1.0));
                        ui::label(lx + 206.0, y + 36.0, "Offline", 18.0, ui::MUTED);
                    }
                    if ui::button(lx + 452.0, y + 8.0, 56.0, 40.0, "X", false) {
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
                        ui::MUTED,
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
                ui::label(rx0, 96.0, "Invite-code friends", 24.0, ui::ACCENT2);
                let mut join_local: Option<String> = None;
                let mut remove_local: Option<String> = None;
                for (i, f) in friends.list.iter().take(4).enumerate() {
                    let y = 108.0 + i as f32 * 62.0;
                    ui::panel(rx0, y, 520.0, 54.0);
                    ui::label(rx0 + 16.0, y + 34.0, &f.username, 22.0, ui::TEXT);
                    match presence.get(&f.username) {
                        Some(Some((game_name, count, max, _host))) => {
                            ui::label(rx0 + 180.0, y + 34.0, &format!("in {game_name} ({count}/{max})"), 17.0, ui::ACCENT2);
                            if ui::button(rx0 + 356.0, y + 7.0, 84.0, 40.0, "Join", true) {
                                join_local = Some(f.address.clone());
                            }
                        }
                        Some(None) => {
                            ui::label(rx0 + 180.0, y + 34.0, "Offline", 17.0, ui::MUTED);
                        }
                        None => {
                            ui::label(rx0 + 180.0, y + 34.0, "Checking...", 17.0, ui::MUTED);
                        }
                    }
                    if ui::button(rx0 + 452.0, y + 7.0, 56.0, 40.0, "X", false) {
                        remove_local = Some(f.username.clone());
                    }
                }
                if friends.list.is_empty() {
                    ui::label(rx0, 140.0, "None - account friends above are the main way now.", 17.0, ui::MUTED);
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
                ui::label(rx0, fy, "Add invite-code friend", 19.0, ui::TEXT);
                if ui::text_field(rx0, fy + 10.0, 200.0, 42.0, &friend_name.clone(), "Username", focus_field == 3) {
                    focus_field = 3;
                }
                if ui::text_field(rx0 + 210.0, fy + 10.0, 200.0, 42.0, &friend_addr.clone(), "Code or IP:port", focus_field == 4) {
                    focus_field = 4;
                }
                if focus_field == 3 {
                    ui::edit_text(&mut friend_name, 24);
                }
                if focus_field == 4 {
                    ui::edit_text(&mut friend_addr, 40);
                }
                if ui::button(rx0 + 420.0, fy + 10.0, 100.0, 42.0, "Add", true) {
                    friends.add(&friend_name, &friend_addr);
                    let _ = save_friends(&friends);
                    friend_name.clear();
                    friend_addr.clear();
                    presence_timer = 99.0;
                    sounds.click();
                }
                if !friends_status.is_empty() {
                    ui::centered(cx, screen_height() - 76.0, &friends_status, 18.0, ui::ACCENT2);
                }
                if ui::button(cx - 110.0, screen_height() - 62.0, 220.0, 46.0, "Back", false)
                    || is_key_pressed(KeyCode::Escape)
                {
                    focus_field = 0;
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
                    if let Some(sess) = &session {
                        let (sess2, av) = (sess.clone(), avatar);
                        std::thread::spawn(move || {
                            let _ = supabase::sync_avatar(&sess2, &av);
                        });
                    }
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
                    if !won && !chat_typing && is_key_pressed(KeyCode::Escape) {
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
                            while let Ok(msg) = ng.client.incoming.try_recv() {
                                match msg {
                                    Msg::Snapshot { players } => {
                                        for rp in players {
                                            if rp.id != ng.client.my_id {
                                                ng.remotes.insert(rp.id, rp);
                                            }
                                        }
                                    }
                                    Msg::Chat { from, text } => {
                                        ng.chat.push(format!("{from}: {text}"));
                                    }
                                    Msg::Notice { text } => ng.chat.push(text),
                                    Msg::Error { text } => ng.chat.push(text),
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
                                    if !chat_input.trim().is_empty() {
                                        if let Some(ng) = g.net.as_mut() {
                                            ng.client.send(&Msg::Chat {
                                                from: username.clone(),
                                                text: chat_input.clone(),
                                            });
                                        }
                                    }
                                    chat_input.clear();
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
                    draw_avatar_custom(&g.player, &avatar);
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
                        // Player list + host info + chat
                        ui::panel(screen_width() - 252.0, 76.0, 236.0, 44.0 + (ng.remotes.len() + 1) as f32 * 24.0);
                        ui::label(screen_width() - 238.0, 102.0, &format!("Players ({})", ng.remotes.len() + 1), 19.0, ui::ACCENT2);
                        ui::label(screen_width() - 238.0, 126.0, &format!("{username} (you)"), 18.0, ui::TEXT);
                        for (i, rp) in ng.remotes.values().enumerate() {
                            ui::label(screen_width() - 238.0, 150.0 + i as f32 * 24.0, &rp.username, 18.0, ui::TEXT);
                        }
                        ui::label(16.0, 122.0, &ng.host_info, 18.0, Color::new(0.1, 0.12, 0.2, 0.9));
                        let chat_y = screen_height() - 150.0;
                        for (i, line) in ng.chat.iter().rev().take(6).enumerate() {
                            ui::label(17.0, chat_y - i as f32 * 22.0 + 1.0, line, 18.0, Color::new(0.0, 0.0, 0.0, 0.65));
                            ui::label(16.0, chat_y - i as f32 * 22.0, line, 18.0, WHITE);
                        }
                        if chat_typing {
                            ui::panel(14.0, screen_height() - 108.0, 520.0, 40.0);
                            ui::label(24.0, screen_height() - 82.0, &format!("Chat: {chat_input}_"), 19.0, ui::TEXT);
                        } else {
                            ui::label(16.0, screen_height() - 82.0, "ENTER chat", 17.0, Color::new(0.1, 0.12, 0.2, 0.85));
                        }
                    }
                    if let Some(msg) = &g.player.message {
                        let w = measure_text(msg, None, 21, 1.0).width + 36.0;
                        ui::panel(screen_width() / 2.0 - w / 2.0, screen_height() - 170.0, w, 46.0);
                        ui::centered(screen_width() / 2.0, screen_height() - 140.0, msg, 21.0, ui::TEXT);
                    }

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
                        "WASD move  |  SPACE jump  |  hold RIGHT MOUSE to orbit  |  wheel zoom  |  ESC pause",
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
