#![windows_subsystem = "windows"]

//! Sowa Studios - the editor. Build places, playtest them, publish them
//! to the Sowa player app.

use macroquad::prelude::*;
use sowa_core::install;
use sowa_core::model::{library_dir, load_library, publish, slug, Axis, Block, Kind, Material, Place, Shape};
use sowa_core::physics::{step_player, PlayerState, WALK_SPEED};
use sowa_core::places::{demo_place, template_baseplate, template_blank, template_castle, template_city, template_obby, template_race, template_tycoon};
use sowa_core::avatar::{load_avatar, Avatar};
use sowa_core::render::{draw_avatar_custom, draw_dynamic, draw_grid, draw_place, ray_aabb, sky_color, OrbitCam};
use sowa_core::update::{self, ReleaseInfo};
use std::sync::mpsc::Receiver;
use sowa_core::sound::Sounds;
use sowa_core::supabase::{self, Session};
use sowa_core::ui;
use std::path::PathBuf;

fn window_conf() -> Conf {
    Conf {
        window_title: "Sowa Studios".to_owned(),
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

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Move,
    Scale,
    Rotate,
    Place,
    Erase,
}

#[derive(Clone, Copy, PartialEq)]
enum Focus {
    None,
    LoginUser,
    LoginPass,
    Name,
    Desc,
    Author,
    ObjName,
    ObjText,
    ImportPath,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Edit,
    Playtest,
}

const PALETTE: [[u8; 3]; 12] = [
    [239, 68, 68],
    [249, 115, 22],
    [250, 204, 21],
    [74, 222, 128],
    [45, 212, 191],
    [96, 165, 250],
    [192, 132, 252],
    [236, 72, 153],
    [245, 245, 244],
    [120, 120, 130],
    [146, 98, 57],
    [35, 40, 55],
];

struct Editor {
    place: Place,
    cam: OrbitCam,
    tool: Tool,
    kind: Kind,
    color: [u8; 3],
    selected: Option<usize>,
    undo: Vec<Place>,
    redo: Vec<Place>,
    clipboard: Option<Block>,
    stamp: bool,
    snap: bool,
    explorer_scroll: f32,
    update_rx: Option<Receiver<Option<ReleaseInfo>>>,
    update_info: Option<ReleaseInfo>,
    status: String,
    mode: Mode,
    show_publish: bool,
    show_load: bool,
    focus: Focus,
    sounds: Option<Sounds>,
    avatar: Avatar,
    session: Option<Session>,
    auth_rx: Option<Receiver<Result<Session, String>>>,
    publish_rx: Option<Receiver<Result<String, String>>>,
    show_login: bool,
    show_import: bool,
    import_path: String,
    palette: ui::Palette,
    login_user: String,
    login_pass: String,
    signup_mode: bool,
    tab: usize, // 0 Home 1 Model 2 Test 3 View (ribbon tabs like Studio)
    toolbox_tab: usize, // 0 Objects 1 Templates
    press_pos: Option<(f32, f32)>,
    drag: Option<(usize, [f32; 3], bool)>, // block idx, grab offset, snapshot taken
    clear_armed: bool,
    // playtest
    player: Option<PlayerState>,
    play_time: f32,
    won: bool,
}

impl Editor {
    fn new() -> Self {
        Editor {
            place: demo_place(),
            cam: OrbitCam {
                yaw: 0.0,
                pitch: 0.55,
                dist: 46.0,
                target: vec3(0.0, 3.0, -24.0),
            },
            tool: Tool::Select,
            kind: Kind::Normal,
            color: Kind::Normal.default_color(),
            selected: None,
            undo: Vec::new(),
            redo: Vec::new(),
            clipboard: None,
            stamp: true,
            snap: true,
            explorer_scroll: 0.0,
            update_rx: None,
            update_info: None,
            status: "Welcome to Sowa Studios! This is the demo place - edit it, playtest it, publish it.".into(),
            mode: Mode::Edit,
            show_publish: false,
            show_load: false,
            focus: Focus::None,
            sounds: None,
            avatar: load_avatar(),
            session: None,
            auth_rx: None,
            publish_rx: None,
            show_login: false,
            show_import: false,
            import_path: String::new(),
            palette: ui::Palette::default(),
            login_user: String::new(),
            login_pass: String::new(),
            signup_mode: false,
            tab: 0,
            toolbox_tab: 0,
            press_pos: None,
            drag: None,
            clear_armed: false,
            player: None,
            play_time: 0.0,
            won: false,
        }
    }
    fn snapshot(&mut self) {
        self.redo.clear();
        self.undo.push(self.place.clone());
        if self.undo.len() > 60 {
            self.undo.remove(0);
        }
    }
    fn do_undo(&mut self) {
        if let Some(p) = self.undo.pop() {
            self.redo.push(self.place.clone());
            self.place = p;
            self.selected = None;
            self.status = "Undone.".into();
        }
    }
    fn do_redo(&mut self) {
        if let Some(p) = self.redo.pop() {
            self.undo.push(self.place.clone());
            self.place = p;
            self.selected = None;
            self.status = "Redone.".into();
        }
    }
    fn do_import(&mut self, path: &std::path::Path) {
        match sowa_core::import::import_file(path) {
            Ok(mut report) => {
                if report.blocks.is_empty() {
                    self.status = format!("Nothing importable found. {}", report.summary());
                    return;
                }
                self.snapshot();
                let first = self.place.blocks.len();
                let summary = report.summary();
                let name = report.place_name.take();
                self.place.blocks.append(&mut report.blocks);
                self.selected = Some(first);
                self.tool = Tool::Select;
                if let Some(n) = name {
                    if self.place.name == "My Game" || self.place.name.is_empty() {
                        self.place.name = sowa_core::model::sanitize_text(&n, 48);
                    }
                }
                // frame camera on imported content
                let b = &self.place.blocks[first];
                self.cam.target = vec3(b.pos[0], b.pos[1] + 2.0, b.pos[2]);
                self.cam.dist = 55.0;
                self.status = format!("{summary} Undo removes them.");
            }
            Err(e) => {
                self.status = format!("Import failed: {e}");
            }
        }
    }
    fn duplicate_selected(&mut self) {
        if let Some(i) = self.selected {
            if i < self.place.blocks.len() {
                self.snapshot();
                let mut b = self.place.blocks[i].clone();
                b.pos[0] += 2.0;
                b.pos[2] += 2.0;
                self.place.blocks.push(b);
                self.selected = Some(self.place.blocks.len() - 1);
                self.status = "Duplicated (Ctrl+D).".into();
            }
        }
    }
    fn drafts_dir(&self) -> PathBuf {
        library_dir()
            .parent()
            .map(|p| p.join("places"))
            .unwrap_or_else(|| PathBuf::from("places"))
    }
    fn save_draft(&mut self) {
        let dir = self.drafts_dir();
        match std::fs::create_dir_all(&dir)
            .and_then(|_| {
                std::fs::write(
                    dir.join(format!("{}.json", slug(&self.place.name))),
                    self.place.to_json(),
                )
            }) {
            Ok(_) => {
                self.status = format!(
                    "Saved draft '{}' to {}",
                    self.place.name,
                    dir.display()
                )
            }
            Err(e) => self.status = format!("Save failed: {e}"),
        }
    }
    fn load_drafts(&self) -> Vec<Place> {
        let mut out = Vec::new();
        if let Ok(entries) = std::fs::read_dir(self.drafts_dir()) {
            for e in entries.flatten() {
                if let Ok(text) = std::fs::read_to_string(e.path()) {
                    if let Ok(p) = Place::from_json(&text) {
                        out.push(p);
                    }
                }
            }
        }
        out
    }
    fn set_place(&mut self, p: Place, msg: &str) {
        self.snapshot();
        self.place = p;
        self.selected = None;
        self.status = msg.into();
        self.show_load = false;
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    ui::init();
    if install::wants_uninstall() {
        install::uninstall();
        return;
    }
    let shot_args: Vec<String> = std::env::args().collect();
    let shot: Option<(String, String)> = shot_args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| Some((shot_args.get(i + 1)?.clone(), shot_args.get(i + 2)?.clone())));
    let mut shot_frames = 0u32;
    let mut ed = Editor::new();
    if let Some((state, _)) = &shot {
        ed.session = Some(Session {
            access_token: "qa".into(),
            refresh_token: "qa".into(),
            user_id: "qa".into(),
            username: "Sohail".into(),
        });
        match state.as_str() {
            "publish" => ed.show_publish = true,
            "import" => ed.show_import = true,
            "palette" => ed.palette.open = true,
            "imported" => {
                // sample Roblox-style import + Blender mesh, for QA shot
                let rbxlx = include_str!("../../core/tests/sample.rbxlx");
                let dir = std::env::temp_dir();
                let f = dir.join("sowa_sample.rbxlx");
                let _ = std::fs::write(&f, rbxlx);
                ed.place = Place::new("Imported Place");
                ed.do_import(&f);
                let obj = "o Crystal\nv 0 3 0\nv -1.4 0.8 0\nv 1.4 0.8 0\nv 0 0.8 -1.4\nv 0 0.8 1.4\nv 0 -1.6 0\nusemtl gem\nf 1 2 3\nf 1 3 5\nf 1 5 4\nf 1 4 2\nf 6 3 2\nf 6 5 3\nf 6 4 5\nf 6 2 4\n";
                let of = dir.join("sowa_crystal.obj");
                let _ = std::fs::write(&of, obj);
                let _ = std::fs::write(dir.join("sowa_crystal.mtl"), "newmtl gem\nKd 0.77 0.91 0.66\n");
                ed.do_import(&of);
                if let Some(b) = ed.place.blocks.last_mut() {
                    b.pos = [10.0, 3.0, -8.0];
                }
                ed.cam = OrbitCam { yaw: 0.55, pitch: 0.52, dist: 78.0, target: vec3(0.0, 2.0, -4.0) };
            }
            "login" => { ed.session = None; ed.show_login = true; }
            "load" => ed.show_load = true,
            "model" => ed.tab = 1,
            "test" => ed.tab = 2,
            "view" => ed.tab = 3,
            "templates" => ed.toolbox_tab = 1,
            "selected" => ed.selected = Some(2),
            "erase" => { ed.tool = Tool::Erase; ed.status = "Erase tool: click ONE object to delete it, then back to Select. ESC cancels.".into(); }
            "playtest" => {
                ed.player = Some(PlayerState::new(&ed.place));
                ed.mode = Mode::Playtest;
                ed.cam.yaw = 0.0; ed.cam.pitch = 0.32; ed.cam.dist = 13.0;
            }
            _ => {}
        }
    }
    ed.sounds = Some(Sounds::load().await);
    ed.update_rx = Some(update::check_in_background());
    if shot.is_none() {
        if let Some(stored) = supabase::load_session() {
        ed.login_user = stored.username.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(supabase::refresh(&stored));
        });
        ed.auth_rx = Some(rx);
        }
    }
    loop {
        if std::env::var("SOWA_WINDOW").is_err()
            && (screen_width() < 1024.0 || screen_height() < 600.0)
        {
            request_new_screen_size(1024.0_f32.max(screen_width()), 600.0_f32.max(screen_height()));
        }
        let dt = get_frame_time().min(0.05);
        if let Some(rx) = &ed.update_rx {
            if let Ok(result) = rx.try_recv() {
                ed.update_rx = None;
                if let Some(rel) = result {
                    if update::update_available(&rel.tag, update::stored_tag().as_deref(), false) {
                        ed.update_info = Some(rel);
                    } else if update::stored_tag().is_none() {
                        update::store_tag(&rel.tag);
                    }
                }
            }
        }
        if let Some(rx) = &ed.auth_rx {
            if let Ok(result) = rx.try_recv() {
                ed.auth_rx = None;
                match result {
                    Ok(sess) => {
                        ed.status = format!("Logged in as {}. Publish online is ready!", sess.username);
                        if ed.place.author.is_empty() {
                            ed.place.author = sess.username.clone();
                        }
                        ed.session = Some(sess);
                        ed.show_login = false;
                        ed.login_pass.clear();
                    }
                    Err(e) => {
                        // Offline != logged out: keep the saved session.
                        if supabase::is_offline_error(&e) {
                            ed.status = "You're offline - your login is saved. Reconnect and reopen Studios.".into();
                        } else {
                            supabase::clear_session();
                            ed.status = e;
                        }
                    }
                }
            }
        }
        if let Some(rx) = &ed.publish_rx {
            if let Ok(result) = rx.try_recv() {
                ed.publish_rx = None;
                match result {
                    Ok(_) => {
                        ed.status = format!(
                            "Published '{}' ONLINE! It now shows in Sowa for everyone.",
                            ed.place.name
                        );
                        // Server earn only - crediting the local wallet too
                        // double-paid, and claiming "+100 earned" before
                        // the server answered was a lie when offline.
                        if let Some(sess) = &ed.session {
                            let sess2 = sess.clone();
                            std::thread::spawn(move || {
                                let _ = supabase::earn_sowas(&sess2, "publish");
                            });
                        }
                        ed.show_publish = false;
                        ed.focus = Focus::None;
                    }
                    Err(e) => ed.status = format!("Online publish failed: {e}"),
                }
            }
        }
        let sw = screen_width();
        let sh = screen_height();

        if ed.mode == Mode::Playtest {
            playtest_frame(&mut ed, dt);
            if let Some((_, path)) = &shot {
                shot_frames += 1;
                if shot_frames >= 25 {
                    get_screen_data().export_png(path);
                    std::process::exit(0);
                }
            }
            next_frame().await;
            continue;
        }

        // ---------- camera ----------
        if is_mouse_button_down(MouseButton::Right) {
            let d = mouse_delta_position();
            ed.cam.yaw -= d.x * 3.2;
            ed.cam.pitch = (ed.cam.pitch + d.y * 3.2).clamp(0.05, 1.45);
        }
        let (mx, my) = mouse_position();
        // Drag & drop import: drop a .rbxlx/.rbxmx/.obj/.gltf/.glb file
        for dropped in get_dropped_files() {
            if let Some(path) = &dropped.path {
                ed.do_import(path);
            }
        }
        let over_viewport = mx > 222.0 && mx < sw - 318.0 && my > 128.0 && my < sh - 86.0
            && !ed.show_publish && !ed.show_load && !ed.show_login;
        if over_viewport {
            let (_, wy) = mouse_wheel();
            ed.cam.dist = (ed.cam.dist - wy * 3.0).clamp(8.0, 110.0);
        }
        if ed.focus == Focus::None {
            let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
            if is_key_pressed(KeyCode::Escape) && ed.tool != Tool::Select {
                ed.tool = Tool::Select;
                ed.status = "Select tool. Click an object to select it.".into();
            }
            let fwd = vec3(-ed.cam.yaw.sin(), 0.0, -ed.cam.yaw.cos());
            let right = vec3(-fwd.z, 0.0, fwd.x);
            let speed = 26.0 * dt;
            if !ctrl && is_key_down(KeyCode::W) {
                ed.cam.target += fwd * speed;
            }
            if !ctrl && is_key_down(KeyCode::S) {
                ed.cam.target -= fwd * speed;
            }
            if !ctrl && is_key_down(KeyCode::A) {
                ed.cam.target -= right * speed;
            }
            if !ctrl && is_key_down(KeyCode::D) {
                ed.cam.target += right * speed;
            }
            if !ctrl && is_key_down(KeyCode::E) {
                ed.cam.target.y += speed;
            }
            if !ctrl && is_key_down(KeyCode::Q) {
                ed.cam.target.y -= speed;
            }
            if is_key_down(KeyCode::LeftControl) && is_key_pressed(KeyCode::Z) {
                ed.do_undo();
            }
            if is_key_down(KeyCode::LeftControl) && is_key_pressed(KeyCode::Y) {
                ed.do_redo();
            }
            if is_key_down(KeyCode::LeftControl) && is_key_pressed(KeyCode::D) {
                ed.duplicate_selected();
            }
            if is_key_down(KeyCode::LeftControl) && is_key_pressed(KeyCode::C) {
                if let Some(i) = ed.selected {
                    ed.clipboard = ed.place.blocks.get(i).cloned();
                    ed.status = "Copied. Ctrl+V pastes.".into();
                }
            }
            if is_key_down(KeyCode::LeftControl) && is_key_pressed(KeyCode::V) {
                if let Some(b) = ed.clipboard.clone() {
                    ed.snapshot();
                    let mut b = b;
                    b.pos[0] += 2.0;
                    ed.place.blocks.push(b);
                    ed.selected = Some(ed.place.blocks.len() - 1);
                    ed.status = "Pasted.".into();
                }
            }
            if is_key_pressed(KeyCode::Delete) {
                if let Some(i) = ed.selected {
                    ed.snapshot();
                    ed.place.blocks.remove(i);
                    ed.selected = None;
                    ed.status = "Block deleted.".into();
                }
            }
            // Arrow keys act by tool: Move / Scale / Rotate
            if ed.tool == Tool::Rotate && is_key_pressed(KeyCode::R) {
                if let Some(i) = ed.selected {
                    ed.place.blocks[i].rotation = (ed.place.blocks[i].rotation + 45.0) % 360.0;
                    ed.status = format!("Rotation {} deg", ed.place.blocks[i].rotation);
                }
            }
            if let Some(i) = ed.selected {
                let step = if is_key_down(KeyCode::LeftShift) { 0.5 } else { 1.0 };
                let mut moved = false;
                if ed.tool == Tool::Scale {
                    let b = &mut ed.place.blocks[i];
                    if is_key_pressed(KeyCode::Right) { b.size[0] = (b.size[0] + step).clamp(0.4, 60.0); }
                    if is_key_pressed(KeyCode::Left) { b.size[0] = (b.size[0] - step).clamp(0.4, 60.0); }
                    if is_key_pressed(KeyCode::Up) { b.size[2] = (b.size[2] + step).clamp(0.4, 60.0); }
                    if is_key_pressed(KeyCode::Down) { b.size[2] = (b.size[2] - step).clamp(0.4, 60.0); }
                    if is_key_pressed(KeyCode::PageUp) { b.size[1] = (b.size[1] + step).clamp(0.4, 60.0); }
                    if is_key_pressed(KeyCode::PageDown) { b.size[1] = (b.size[1] - step).clamp(0.4, 60.0); }
                }
                if ed.tool != Tool::Scale {
                let b = &mut ed.place.blocks[i];
                if is_key_pressed(KeyCode::Left) {
                    b.pos[0] -= step;
                    moved = true;
                }
                if is_key_pressed(KeyCode::Right) {
                    b.pos[0] += step;
                    moved = true;
                }
                if is_key_pressed(KeyCode::Up) {
                    b.pos[2] -= step;
                    moved = true;
                }
                if is_key_pressed(KeyCode::Down) {
                    b.pos[2] += step;
                    moved = true;
                }
                if is_key_pressed(KeyCode::PageUp) {
                    b.pos[1] += step;
                    moved = true;
                }
                if is_key_pressed(KeyCode::PageDown) {
                    b.pos[1] -= step;
                    moved = true;
                }
                let _ = moved;
                }
            }
        }

        // ---------- picking / tools ----------
        let (origin, dir) = ed.cam.ray(mx, my);
        let mut hit: Option<(usize, f32, usize, f32)> = None; // idx, dist, axis, sign
        for (i, b) in ed.place.blocks.iter().enumerate() {
            let mn = b.min_at(0.0);
            let mxv = b.max_at(0.0);
            if let Some((dist, axis, sign)) = ray_aabb(
                origin,
                dir,
                vec3(mn[0], mn[1], mn[2]),
                vec3(mxv[0], mxv[1], mxv[2]),
            ) {
                if hit.map(|h| dist < h.1).unwrap_or(true) {
                    hit = Some((i, dist, axis, sign));
                }
            }
        }
        // Ghost position for placing
        let mut ghost: Option<[f32; 3]> = None;
        if ed.tool == Tool::Place {
            let size = ed.kind.default_size();
            if let Some((i, _, axis, sign)) = hit {
                let b = &ed.place.blocks[i];
                let mut c = b.pos;
                c[axis] += sign * (b.size[axis] / 2.0 + size[axis] / 2.0);
                ghost = Some(c);
            } else if dir.y < -0.01 {
                let t = -origin.y / dir.y;
                if t > 0.0 && t < 220.0 {
                    let (px, pz) = if ed.snap {
                        ((origin.x + dir.x * t).round(), (origin.z + dir.z * t).round())
                    } else {
                        (origin.x + dir.x * t, origin.z + dir.z * t)
                    };
                    if px.abs() < 90.0 && pz.abs() < 90.0 {
                        ghost = Some([px, size[1] / 2.0, pz]);
                    }
                }
            }
        }
        // Tool clicks: press must START in the viewport and release nearby
        // (a drag that ends over a button, or starts on the ribbon, can
        // never delete/place/select). Select NEVER deletes.
        if is_mouse_button_pressed(MouseButton::Left) {
            ed.press_pos = if over_viewport { Some((mx, my)) } else { None };
            if over_viewport && (ed.tool == Tool::Move || ed.tool == Tool::Select) {
                if let Some((i, dist, _, _)) = hit {
                    let p = origin + dir * dist;
                    let b = ed.place.blocks[i].pos;
                    ed.drag = Some((i, [b[0] - p.x, b[1], b[2] - p.z], false));
                    ed.selected = Some(i);
                }
            }
        }
        if is_mouse_button_down(MouseButton::Left) && ed.tool == Tool::Move {
            if let Some((i, off, snapped)) = ed.drag {
                if dir.y.abs() > 0.02 {
                    let t = (off[1] - origin.y) / dir.y;
                    if t > 0.0 {
                        let mut nx = origin.x + dir.x * t + off[0];
                        let mut nz = origin.z + dir.z * t + off[2];
                        if ed.snap { nx = nx.round(); nz = nz.round(); }
                        if (nx - ed.place.blocks[i].pos[0]).abs() > 0.01
                            || (nz - ed.place.blocks[i].pos[2]).abs() > 0.01 {
                            if !snapped {
                                ed.snapshot();
                                ed.drag = Some((i, off, true));
                            }
                            ed.place.blocks[i].pos[0] = nx;
                            ed.place.blocks[i].pos[2] = nz;
                        }
                    }
                }
            }
        }
        if is_mouse_button_released(MouseButton::Left) {
            let press = ed.press_pos.take();
            let was_drag = ed.drag.take().map(|d| d.2).unwrap_or(false);
            let click = over_viewport && !was_drag && press
                .map(|(px, py)| (mx - px).abs() < 8.0 && (my - py).abs() < 8.0)
                .unwrap_or(false);
            if click {
                ed.focus = Focus::None;
                match click_action(ed.tool, hit.map(|h| h.0)) {
                    ToolAction::Select(sel) => {
                        ed.selected = sel;
                        if let Some(i) = sel {
                            ed.color = ed.place.blocks[i].color;
                            ed.status = format!(
                                "Selected {} - Move tool drags it, Delete key removes it.",
                                ed.place.blocks[i].kind.label()
                            );
                        } else {
                            ed.status = "Nothing selected.".into();
                        }
                    }
                    ToolAction::Rotate(i) => {
                        ed.snapshot();
                        ed.selected = Some(i);
                        ed.place.blocks[i].rotation = (ed.place.blocks[i].rotation + 45.0) % 360.0;
                        ed.status = format!("Rotated to {} deg.", ed.place.blocks[i].rotation);
                    }
                    ToolAction::Delete(i) => {
                        ed.snapshot();
                        let k = ed.place.blocks[i].kind.label();
                        ed.place.blocks.remove(i);
                        ed.selected = None;
                        ed.tool = Tool::Select; // one-shot: never sticky-delete
                        ed.status = format!("Removed {k}. Back to Select tool (Ctrl+Z undoes).");
                    }
                    ToolAction::Place => {
                        if let Some(c) = ghost {
                            ed.snapshot();
                            let mut blk = Block::new(ed.kind, c);
                            blk.color = ed.color;
                            if ed.kind == Kind::Coin { blk.pos[1] += 0.7; }
                            if ed.kind == Kind::Spawn {
                                ed.place.blocks.retain(|b| b.kind != Kind::Spawn);
                            }
                            ed.place.blocks.push(blk);
                            if let Some(snd) = &ed.sounds { snd.click(); }
                            ed.selected = Some(ed.place.blocks.len() - 1);
                            ed.status = format!("Placed {}. Click again to stack, ESC for Select.", ed.kind.label());
                            if !ed.stamp { ed.tool = Tool::Select; }
                        }
                    }
                    ToolAction::None => {}
                }
            }
        }

        // ---------- draw world ----------
        clear_background(sky_color(&ed.place));
        set_camera(&ed.cam.camera());
        draw_grid(30);
        draw_place(&ed.place, get_time() as f32, None, ed.selected);
        if let Some(c) = ghost {
            if over_viewport {
                let s = ed.kind.default_size();
                draw_cube_wires(
                    vec3(c[0], c[1], c[2]),
                    vec3(s[0], s[1], s[2]),
                    Color::new(1.0, 1.0, 1.0, 0.85),
                );
            }
        }
        set_default_camera();

        // ---------- floating panels on black: ribbon, toolbox,
        // rounded viewport frame, explorer, bottom bar ----------
        draw_rectangle(212.0, 118.0, 10.0, sh - 118.0, ui::BG);
        draw_rectangle(sw - 318.0, 118.0, 10.0, sh - 118.0, ui::BG);
        draw_rectangle(0.0, sh - 84.0, sw, 84.0, ui::BG);
        ui::corner_cut(220.0, 126.0, sw - 536.0, sh - 210.0, 16.0, ui::BG, ui::BG);
        ui::floating_panel(8.0, 8.0, sw - 16.0, 110.0);
        ui::logo(18.0, 14.0, 38.0);
        ui::heading2(64.0, 38.0, "Sowa", "Studios", 21.0);
        ui::label(64.0, 56.0, &ed.place.name.clone(), 15.0, ui::ACCENT2);
        // menu tabs
        for (i, name) in ["Home", "Model", "Test", "View"].iter().enumerate() {
            let tx = 210.0 + i as f32 * 86.0;
            let active = ed.tab == i;
            if active {
                ui::rounded(tx, 10.0, 78.0, 40.0, 11.0, Color::new(0.145, 0.145, 0.145, 1.0));
                ui::rounded(tx + 14.0, 46.0, 50.0, 3.0, 1.5, ui::ACCENT);
            }
            if ui::button(tx, 10.0, 78.0, 40.0, name, false) {
                ed.tab = i;
            }
        }
        // Play / Stop center-top, like Studio
        if ui::play_button(sw / 2.0 - 70.0, 8.0, 140.0, 44.0, "Play") {
            ed.player = Some(PlayerState::new(&ed.place));
            ed.play_time = 0.0;
            ed.won = false;
            ed.mode = Mode::Playtest;
            ed.cam.yaw = 0.0;
            ed.cam.pitch = 0.32;
            ed.cam.dist = 13.0;
        }
        // right: Publish / Save / Load / account
        if ui::button_icon(sw - 452.0, 10.0, 128.0, 40.0, ui::IconKind::Upload, "Publish", true) {
            ed.show_publish = true;
            ed.focus = Focus::Name;
        }
        if ui::button_icon(sw - 316.0, 10.0, 96.0, 40.0, ui::IconKind::Save, "Save", false) {
            ed.save_draft();
        }
        if ui::button_icon(sw - 212.0, 10.0, 96.0, 40.0, ui::IconKind::Folder, "Load", false) {
            ed.show_load = true;
        }
        match &ed.session {
            Some(sess) => {
                ui::avatar_tile(sw - 108.0, 8.0, 44.0, &ed.avatar, Some(true));
                if ui::click_in(sw - 108.0, 8.0, 44.0, 44.0) {
                    ed.status = format!("Logged in as {}. Publish goes online!", sess.username);
                }
                if ui::button(sw - 58.0, 12.0, 50.0, 36.0, "Out", false) {
                    if let Some(sess) = ed.session.take() {
                        std::thread::spawn(move || supabase::logout(&sess));
                    }
                    ed.status = "Logged out.".into();
                }
            }
            None => {
                if ui::button_icon(sw - 108.0, 10.0, 100.0, 40.0, ui::IconKind::Avatar, "Log in", true) {
                    ed.show_login = true;
                }
            }
        }
        if let Some(rel) = &ed.update_info {
            if ui::button(560.0, 10.0, 190.0, 40.0, &format!("Update {}", rel.tag), true) {
                if rel.asset_url("SowaStudios.exe").is_some() {
                    let tag = rel.tag.clone();
                    let rel = rel.clone();
                    std::thread::spawn(move || {
                        if let Ok(path) = rel.download_asset("SowaStudios.exe") {
                            if update::apply_update(&path).is_ok() {
                                update::store_tag(&tag);
                                std::process::exit(0);
                            }
                        }
                    });
                }
                ed.status = "Downloading update...".into();
            }
        }
        // ribbon row 2: grouped tools per tab
        let ry = 64.0;
        let tool_btn = |ed: &mut Editor, x: f32, tool: Tool, kind: ui::IconKind, name: &str| {
            let active = ed.tool == tool;
            let bg = if tool == Tool::Erase && active { Some(ui::DANGER) } else { None };
            if ui::button_icon_color(x, ry, 104.0, 44.0, kind, name, active, bg) {
                ed.tool = tool;
                ed.status = match tool {
                    Tool::Select => "Select: click an object to select it. Click empty space to deselect.".into(),
                    Tool::Move => "Move: drag an object to slide it. Arrows nudge.".into(),
                    Tool::Scale => "Scale: arrow keys resize the selected object.".into(),
                    Tool::Rotate => "Rotate: click an object to turn it 45 degrees.".into(),
                    Tool::Place => "Place: pick an object in the Toolbox, click to put it down.".into(),
                    Tool::Erase => "Erase: click ONE object to delete it, then back to Select. ESC cancels.".into(),
                };
            }
        };
        match ed.tab {
            1 => {
                // Model: insert + edit
                tool_btn(&mut ed, 12.0, Tool::Place, ui::IconKind::Cube, "Part");
                tool_btn(&mut ed, 124.0, Tool::Erase, ui::IconKind::Trash, "Delete");
                tool_btn(&mut ed, 236.0, Tool::Move, ui::IconKind::Move, "Move");
                tool_btn(&mut ed, 348.0, Tool::Scale, ui::IconKind::Scale, "Scale");
                tool_btn(&mut ed, 460.0, Tool::Rotate, ui::IconKind::Rotate, "Rotate");
                if ui::button_icon(580.0, ry, 122.0, 44.0, ui::IconKind::Copy, "Duplicate", false) {
                    ed.duplicate_selected();
                }
                if ui::button_icon(710.0, ry, 110.0, 44.0, ui::IconKind::Paint, "Color", false) {
                    ed.status = "Pick a color in the Toolbox (left). It paints the selected object.".into();
                }
                if ui::button(828.0, ry, 118.0, 44.0, if ed.stamp { "Stamp: ON" } else { "Stamp: off" }, ed.stamp) {
                    ed.stamp = !ed.stamp;
                }
                if ui::button(954.0, ry, 110.0, 44.0, if ed.snap { "Snap: ON" } else { "Snap: off" }, ed.snap) {
                    ed.snap = !ed.snap;
                }
                if ui::button_icon(1072.0, ry, 150.0, 44.0, ui::IconKind::Upload, "Import 3D", true) {
                    ed.show_import = true;
                    ed.focus = Focus::ImportPath;
                }
            }
            2 => {
                // Test
                if ui::play_button(12.0, ry, 150.0, 44.0, "Playtest") {
                    ed.player = Some(PlayerState::new(&ed.place));
                    ed.play_time = 0.0;
                    ed.won = false;
                    ed.mode = Mode::Playtest;
                    ed.cam.yaw = 0.0; ed.cam.pitch = 0.32; ed.cam.dist = 13.0;
                }
                ui::label(178.0, ry + 28.0, "Play your game right here. ESC or Stop returns to editing.", 18.0, ui::MUTED);
                if ui::button_icon(760.0, ry, 140.0, 44.0, ui::IconKind::Flag, "Spawn here", false) {
                    ed.cam.target = vec3(0.0, 3.0, 0.0);
                    ed.status = "Camera back at the start.".into();
                }
            }
            3 => {
                // View: lighting + panels
                ui::label(14.0, ry + 28.0, "Sky:", 18.0, ui::MUTED);
                let skies: [(&str, [u8; 3], f32); 4] = [
                    ("Day", [135, 206, 250], 0.5),
                    ("Sunset", [250, 160, 110], 0.78),
                    ("Night", [25, 35, 80], 0.02),
                    ("Candy", [250, 180, 230], 0.5),
                ];
                for (i, (name, sky, tod)) in skies.iter().enumerate() {
                    if ui::button_icon(58.0 + i as f32 * 118.0, ry, 110.0, 44.0, ui::IconKind::Sun, name, ed.place.sky == *sky) {
                        ed.place.sky = *sky;
                        ed.place.time_of_day = *tod;
                    }
                }
                if ui::button(540.0, ry, 92.0, 44.0, "Time -", false) {
                    ed.place.time_of_day = (ed.place.time_of_day - 0.08).clamp(0.0, 1.0);
                }
                if ui::button(640.0, ry, 92.0, 44.0, "Time +", false) {
                    ed.place.time_of_day = (ed.place.time_of_day + 0.08).clamp(0.0, 1.0);
                }
                if ui::button_icon(740.0, ry, 110.0, 44.0, ui::IconKind::Eye, if ed.place.fog { "Fog ON" } else { "Fog" }, ed.place.fog) {
                    ed.place.fog = !ed.place.fog;
                }
                if ui::button(858.0, ry, 150.0, 44.0, "Reset camera", false) {
                    ed.cam = OrbitCam { yaw: 0.0, pitch: 0.55, dist: 46.0, target: vec3(0.0, 3.0, -24.0) };
                }
            }
            _ => {
                // Home: select tools + clipboard + history
                tool_btn(&mut ed, 12.0, Tool::Select, ui::IconKind::Cursor, "Select");
                tool_btn(&mut ed, 124.0, Tool::Move, ui::IconKind::Move, "Move");
                tool_btn(&mut ed, 236.0, Tool::Scale, ui::IconKind::Scale, "Scale");
                tool_btn(&mut ed, 348.0, Tool::Rotate, ui::IconKind::Rotate, "Rotate");
                tool_btn(&mut ed, 460.0, Tool::Place, ui::IconKind::Cube, "Place");
                tool_btn(&mut ed, 572.0, Tool::Erase, ui::IconKind::Trash, "Erase");
                if ui::button_icon(692.0, ry, 122.0, 44.0, ui::IconKind::Copy, "Duplicate", false) {
                    ed.duplicate_selected();
                }
                if ui::button_icon(822.0, ry, 92.0, 44.0, ui::IconKind::Undo, "Undo", false) {
                    ed.do_undo();
                }
                if ui::button_icon(922.0, ry, 92.0, 44.0, ui::IconKind::Redo, "Redo", false) {
                    ed.do_redo();
                }
                if ed.clear_armed {
                    if ui::button_icon_color(1022.0, ry, 128.0, 44.0, ui::IconKind::Trash, "Sure?", true, Some(ui::DANGER)) {
                        ed.snapshot();
                        ed.place.blocks.clear();
                        ed.selected = None;
                        ed.clear_armed = false;
                        ed.status = "Cleared. Undo brings it back.".into();
                    }
                } else if ui::button_icon(1022.0, ry, 128.0, 44.0, ui::IconKind::Trash, "Clear", false) {
                    ed.clear_armed = true;
                    ed.status = "Clear deletes EVERY object. Click Sure? to confirm.".into();
                }
            }
        }
        if ed.tool == Tool::Erase {
            ui::rounded(sw / 2.0 - 260.0, 124.0, 520.0, 36.0, 10.0, Color::new(0.55, 0.10, 0.10, 0.92));
            ui::centered(sw / 2.0, 148.0, "ERASE: click one object to delete it  -  ESC cancels", 18.0, WHITE);
        }
        // ---------- left: Toolbox (objects / templates / color) ----------
        ui::panel(8.0, 126.0, 204.0, sh - 210.0);
        ui::icon(ui::IconKind::Wrench, 30.0, 148.0, 20.0, ui::ACCENT2);
        ui::label(46.0, 155.0, "TOOLBOX", 18.0, ui::TEXT);
        for (i, name) in ["Objects", "Templates"].iter().enumerate() {
            if ui::button(16.0 + i as f32 * 94.0, 164.0, 88.0, 34.0, name, ed.toolbox_tab == i) {
                ed.toolbox_tab = i;
            }
        }
        if ed.toolbox_tab == 1 {
            let templates: [(&str, fn() -> Place); 8] = [
                ("Baseplate", template_baseplate),
                ("Obby", template_obby),
                ("Tycoon", template_tycoon),
                ("City", template_city),
                ("Castle", template_castle),
                ("Race", template_race),
                ("Demo", demo_place),
                ("Blank", template_blank),
            ];
            for (i, (name, make)) in templates.iter().enumerate() {
                let y = 208.0 + i as f32 * 52.0;
                if y + 46.0 < sh - 60.0 {
                    ui::game_art(16.0, y, 64.0, 46.0, name);
                    ui::corner_cut(16.0, y, 64.0, 46.0, 8.0, ui::CARD, ui::CARD);
                    if ui::button_left(86.0, y, 118.0, 46.0, name, false, 10.0) {
                        ed.set_place(make(), &format!("{name} template loaded. Undo brings your old place back."));
                    }
                }
            }
        } else {
            for (i, kind) in Kind::ALL.iter().filter(|k| **k != Kind::Mesh).enumerate() {
                let x = 16.0 + (i % 2) as f32 * 96.0;
                let y = 206.0 + (i / 2) as f32 * 34.0;
                let active = ed.tool == Tool::Place && ed.kind == *kind;
                let short = match kind.label() {
                    "Moving Platform" => "Moving",
                    "Mega Bounce" => "Mega",
                    "Checkpoint" => "Checkpt",
                    "Spawn Point" => "Spawn",
                    "Goal Flag" => "Goal",
                    "Bounce Pad" => "Bounce",
                    "Kill Brick" => "Kill",
                    "Speed Pad" => "Speed",
                    "Text Sign" => "Sign",
                    other => other,
                };
                if ui::button_left(x, y, 92.0, 31.0, short, active, 25.0) {
                    ed.kind = *kind;
                    ed.color = kind.default_color();
                    ed.tool = Tool::Place;
                    ed.status = format!("Placing {}. Click in the world to put it down.", kind.label());
                }
                let c = kind.default_color();
                ui::rounded(x + 5.0, y + 8.0, 14.0, 14.0, 4.0, Color::from_rgba(c[0], c[1], c[2], 255));
            }
            let cy = 206.0 + ((Kind::ALL.len()) / 2) as f32 * 34.0 + 14.0;
            ui::icon(ui::IconKind::Paint, 30.0, cy - 6.0, 18.0, ui::ACCENT2);
            ui::label(46.0, cy, "COLOR", 17.0, ui::TEXT);
            for (i, c) in PALETTE.iter().enumerate() {
                let x = 18.0 + (i % 6) as f32 * 31.0;
                let y = cy + 8.0 + (i / 6) as f32 * 31.0;
                ui::rounded(x, y, 27.0, 27.0, 7.0, Color::from_rgba(c[0], c[1], c[2], 255));
                if ed.color == *c {
                    draw_rectangle_lines(x - 2.0, y - 2.0, 31.0, 31.0, 3.0, WHITE);
                }
                if ui::click_in(x, y, 27.0, 27.0) {
                    ed.color = *c;
                    if let Some(i) = ed.selected {
                        ed.snapshot();
                        ed.place.blocks[i].color = *c;
                        ed.status = "Painted selected object.".into();
                    }
                }
            }
        }
        // ---------- right panel: explorer + properties ----------
        let rx = sw - 308.0;
        ui::panel(rx, 126.0, 298.0, sh - 210.0);
        ui::icon(ui::IconKind::Layers, rx + 24.0, 145.0, 19.0, ui::ACCENT2);
        ui::label(rx + 40.0, 152.0, &format!("EXPLORER ({})", ed.place.blocks.len()), 18.0, ui::TEXT);
        // Explorer list (scroll with wheel over panel)
        if mx > rx && my > 160.0 && my < 330.0 {
            let (_, wy) = mouse_wheel();
            ed.explorer_scroll = (ed.explorer_scroll - wy * 26.0).max(0.0);
        }
        let mut explorer_click: Option<usize> = None;
        for (i, b) in ed.place.blocks.iter().enumerate() {
            let y = 160.0 + i as f32 * 26.0 - ed.explorer_scroll;
            if y < 158.0 || y > 306.0 {
                continue;
            }
            let name = if b.name.is_empty() { b.kind.label() } else { &b.name };
            let label = format!("{}  ({})", name, b.kind.label());
            if ui::button_left(rx + 10.0, y, 278.0, 24.0, &label, ed.selected == Some(i), 28.0) {
                explorer_click = Some(i);
            }
            let c = b.color;
            draw_rectangle(rx + 16.0, y + 5.0, 13.0, 13.0, Color::from_rgba(c[0], c[1], c[2], 255));
        }
        if let Some(i) = explorer_click {
            ed.selected = Some(i);
            ed.color = ed.place.blocks[i].color;
            ed.tool = Tool::Select; // picking in Explorer never arms Erase/Place
        }
        draw_rectangle(rx + 10.0, 314.0, 278.0, 2.0, Color::new(1.0, 1.0, 1.0, 0.15));
        ui::icon(ui::IconKind::Gear, rx + 24.0, 330.0, 19.0, ui::ACCENT2);
        ui::label(rx + 40.0, 337.0, "PROPERTIES", 18.0, ui::TEXT);
        if let Some(i) = ed.selected {
            if i < ed.place.blocks.len() {
                // Rename + text fields
                if ui::text_field(rx + 14.0, 344.0, 270.0, 32.0, &ed.place.blocks[i].name.clone(), "Object name", ed.focus == Focus::ObjName) {
                    ed.focus = Focus::ObjName;
                }
                if ed.focus == Focus::ObjName {
                    let mut n = ed.place.blocks[i].name.clone();
                    ui::edit_text(&mut n, 32);
                    ed.place.blocks[i].name = n;
                }
                if ui::text_field(rx + 14.0, 380.0, 270.0, 32.0, &ed.place.blocks[i].text.clone(), "Sign/NPC text or door link", ed.focus == Focus::ObjText) {
                    ed.focus = Focus::ObjText;
                }
                if ed.focus == Focus::ObjText {
                    let mut tx = ed.place.blocks[i].text.clone();
                    ui::edit_text(&mut tx, 90);
                    ed.place.blocks[i].text = tx;
                }
                let (pos, size, kind) = {
                    let b = &ed.place.blocks[i];
                    (b.pos, b.size, b.kind)
                };
                ui::label(rx + 14.0, 430.0, &format!("{}  pos {:.1},{:.1},{:.1}", kind.label(), pos[0], pos[1], pos[2]), 16.0, ui::MUTED);
                ui::label(rx + 14.0, 448.0, &format!("size {:.1} x {:.1} x {:.1}", size[0], size[1], size[2]), 16.0, ui::MUTED);
                // Move / resize mini grids
                let moves: [(&str, usize, f32); 6] = [("X-", 0, -1.0), ("X+", 0, 1.0), ("Y-", 1, -1.0), ("Y+", 1, 1.0), ("Z-", 2, -1.0), ("Z+", 2, 1.0)];
                for (k, (name, axis_i, d)) in moves.iter().enumerate() {
                    if ui::button(rx + 14.0 + k as f32 * 46.0, 456.0, 42.0, 28.0, name, false) {
                        ed.place.blocks[i].pos[*axis_i] += d;
                    }
                }
                let resizes: [(&str, usize, f32); 6] = [("W-", 0, -1.0), ("W+", 0, 1.0), ("H-", 1, -1.0), ("H+", 1, 1.0), ("D-", 2, -1.0), ("D+", 2, 1.0)];
                for (k, (name, axis_i, d)) in resizes.iter().enumerate() {
                    if ui::button(rx + 14.0 + k as f32 * 46.0, 488.0, 42.0, 28.0, name, false) {
                        let b = &mut ed.place.blocks[i];
                        b.size[*axis_i] = (b.size[*axis_i] + d).clamp(0.4, 60.0);
                    }
                }
                // Shape + material cycle buttons
                let shape = ed.place.blocks[i].shape;
                if ui::button(rx + 14.0, 520.0, 132.0, 30.0, &format!("Shape: {}", shape.label()), false) {
                    let idx = Shape::ALL.iter().position(|s| *s == shape).unwrap_or(0);
                    ed.place.blocks[i].shape = Shape::ALL[(idx + 1) % Shape::ALL.len()];
                }
                let mat = ed.place.blocks[i].material;
                if ui::button(rx + 152.0, 520.0, 132.0, 30.0, &format!("{}", mat.label()), false) {
                    let idx = Material::ALL.iter().position(|m| *m == mat).unwrap_or(0);
                    ed.place.blocks[i].material = Material::ALL[(idx + 1) % Material::ALL.len()];
                }
                // Toggles row
                let collide = ed.place.blocks[i].collide;
                if ui::button(rx + 14.0, 554.0, 86.0, 30.0, if collide { "Collide: ON" } else { "No collide" }, collide) {
                    ed.place.blocks[i].collide = !collide;
                }
                let anchored = ed.place.blocks[i].anchored;
                if ui::button(rx + 104.0, 554.0, 86.0, 30.0, if anchored { "Anchored" } else { "Loose" }, anchored) {
                    ed.place.blocks[i].anchored = !anchored;
                }
                if ui::button(rx + 194.0, 554.0, 90.0, 30.0, &format!("Rot {} deg", ed.place.blocks[i].rotation as i32), false) {
                    ed.place.blocks[i].rotation = (ed.place.blocks[i].rotation + 45.0) % 360.0;
                }
                // Transparency + moving platform controls share a row
                if ui::button(rx + 14.0, 588.0, 132.0, 30.0, &format!("Ghost {:.0}%", ed.place.blocks[i].transparency * 100.0), false) {
                    let t = ed.place.blocks[i].transparency + 0.25;
                    ed.place.blocks[i].transparency = if t > 0.76 { 0.0 } else { t };
                }
                if kind == Kind::Moving {
                    let (axis, range, speed) = {
                        let b = &ed.place.blocks[i];
                        (b.axis, b.range, b.speed)
                    };
                    if ui::button(rx + 152.0, 588.0, 132.0, 30.0, &format!("Axis {}", axis.label()), false) {
                        ed.place.blocks[i].axis = axis.next();
                    }
                    if ui::button(rx + 14.0, sh - 98.0, 86.0, 28.0, "Range-", false) {
                        ed.place.blocks[i].range = (range - 1.0).clamp(1.0, 30.0);
                    }
                    if ui::button(rx + 104.0, sh - 98.0, 86.0, 28.0, "Range+", false) {
                        ed.place.blocks[i].range = (range + 1.0).clamp(1.0, 30.0);
                    }
                    if ui::button(rx + 194.0, sh - 98.0, 90.0, 28.0, &format!("Spd {speed:.1}+"), false) {
                        let s = ed.place.blocks[i].speed + 0.2;
                        ed.place.blocks[i].speed = if s > 3.0 { 0.2 } else { s };
                    }
                }
            }
        } else {
            ui::label(rx + 14.0, 388.0, "Click an object in Explorer", 18.0, ui::MUTED);
            ui::label(rx + 14.0, 412.0, "or in the world to edit it.", 18.0, ui::MUTED);
            ui::label(rx + 14.0, 448.0, "QUICK TEMPLATES", 18.0, ui::TEXT);
            let templates: [(&str, fn() -> Place); 8] = [
                ("Baseplate", template_baseplate),
                ("Obby", template_obby),
                ("Tycoon", template_tycoon),
                ("City", template_city),
                ("Castle", template_castle),
                ("Race", template_race),
                ("Demo", demo_place),
                ("Blank", template_blank),
            ];
            for (i, (name, make)) in templates.iter().enumerate() {
                let x = rx + 14.0 + (i % 2) as f32 * 140.0;
                let y = 458.0 + (i / 2) as f32 * 42.0;
                if ui::button(x, y, 132.0, 36.0, name, false) {
                    ed.set_place(make(), &format!("{name} template loaded."));
                }
            }
        }

        // ---------- floating bottom bar: Output + Play circle ----------
        ui::bottom_bar(10.0, sh - 74.0, sw - 20.0, 64.0);
        ui::label(26.0, sh - 50.0, "OUTPUT", 13.0, ui::FAINT);
        let mut status_shown = ed.status.clone();
        let mut truncated = false;
        while status_shown.len() > 8 && ui::text_width(&status_shown, 16.0) > sw / 2.0 - 130.0 {
            status_shown.pop();
            truncated = true;
        }
        if truncated {
            status_shown.push_str("...");
        }
        ui::label(26.0, sh - 26.0, &status_shown, 16.0, ui::TEXT);
        if ui::circle_primary(sw / 2.0, sh - 42.0, 26.0, ui::IconKind::Play) {
            ed.player = Some(PlayerState::new(&ed.place));
            ed.play_time = 0.0;
            ed.won = false;
            ed.mode = Mode::Playtest;
            ed.cam.yaw = 0.0;
            ed.cam.pitch = 0.32;
            ed.cam.dist = 13.0;
        }
        ui::label(sw / 2.0 + 40.0, sh - 36.0, "Playtest", 16.0, ui::TEXT);
        let tool_name = match ed.tool {
            Tool::Select => "Select", Tool::Move => "Move", Tool::Scale => "Scale",
            Tool::Rotate => "Rotate", Tool::Place => "Place", Tool::Erase => "ERASE",
        };
        let info = format!("Tool: {}   Objects: {}   Ctrl+K commands", tool_name, ed.place.blocks.len());
        let iw = ui::text_width(&info, 15.0);
        ui::label(sw - iw - 26.0, sh - 36.0, &info, 15.0, if ed.tool == Tool::Erase { Color::new(1.0, 0.55, 0.5, 1.0) } else { ui::MUTED });

        // ---------- publish dialog ----------
        if ed.show_publish {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
            let cx = sw / 2.0;
            let cy = sh / 2.0;
            ui::panel(cx - 300.0, cy - 240.0, 600.0, 480.0);
            ui::heading2_centered(cx, cy - 185.0, "Publish", "Game", 38.0);
            ui::centered(
                cx,
                cy - 150.0,
                "Online = everyone sees it in Sowa > Online Games.",
                19.0,
                ui::MUTED,
            );
            ui::label(cx - 260.0, cy - 108.0, "Game name", 19.0, ui::MUTED);
            if ui::text_field(cx - 260.0, cy - 98.0, 520.0, 44.0, &ed.place.name.clone(), "My Awesome Game", ed.focus == Focus::Name) {
                ed.focus = Focus::Name;
            }
            ui::label(cx - 260.0, cy - 28.0, "Description", 19.0, ui::MUTED);
            if ui::text_field(cx - 260.0, cy - 18.0, 520.0, 44.0, &ed.place.description.clone(), "What is your game about?", ed.focus == Focus::Desc) {
                ed.focus = Focus::Desc;
            }
            ui::label(cx - 260.0, cy + 52.0, "Your name (author)", 19.0, ui::MUTED);
            if ui::text_field(cx - 260.0, cy + 62.0, 520.0, 44.0, &ed.place.author.clone(), "Your username", ed.focus == Focus::Author) {
                ed.focus = Focus::Author;
            }
            match ed.focus {
                Focus::Name => ui::edit_text(&mut ed.place.name, 48),
                Focus::Desc => ui::edit_text(&mut ed.place.description, 90),
                Focus::Author => ui::edit_text(&mut ed.place.author, 32),
                _ => {}
            }
            if ui::button(cx - 260.0, cy + 128.0, 520.0, 54.0, "PUBLISH ONLINE (everyone can play)", true) {
                if ed.place.name.trim().is_empty() {
                    ed.status = "Give your game a name first!".into();
                } else if ed.session.is_none() {
                    ed.show_publish = false;
                    ed.show_login = true;
                    ed.status = "Log in first to publish online.".into();
                } else if ed.publish_rx.is_none() {
                    // also save a local copy
                    let _ = publish(&ed.place);
                    let sess = ed.session.clone().unwrap();
                    let (name, desc, json) = (
                        ed.place.name.clone(),
                        ed.place.description.clone(),
                        ed.place.to_json(),
                    );
                    ed.status = "Publishing online...".into();
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(supabase::publish_game_online(&sess, &name, &desc, &json));
                    });
                    ed.publish_rx = Some(rx);
                }
            }
            if ui::button(cx - 260.0, cy + 192.0, 250.0, 44.0, "Publish local only", false) {
                if ed.place.name.trim().is_empty() {
                    ed.status = "Give your game a name first!".into();
                } else {
                    match publish(&ed.place) {
                        Ok(path) => {
                            ed.status = format!(
                                "Published '{}' locally! Open Sowa > My Games. ({})",
                                ed.place.name,
                                path.display()
                            );
                            ed.show_publish = false;
                            ed.focus = Focus::None;
                        }
                        Err(e) => ed.status = format!("Publish failed: {e}"),
                    }
                }
            }
            if ui::button(cx + 10.0, cy + 192.0, 250.0, 44.0, "Cancel", false)
                || is_key_pressed(KeyCode::Escape)
            {
                ed.show_publish = false;
                ed.focus = Focus::None;
            }
        }

        // ---------- login dialog ----------
        if ed.show_login {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
            let cx = sw / 2.0;
            let cy = sh / 2.0;
            ui::panel(cx - 260.0, cy - 220.0, 520.0, 440.0);
            ui::heading2_centered(cx, cy - 165.0, "Sowa", "Account", 38.0);
            ui::centered(cx, cy - 132.0, "Same account as the Sowa player app.", 18.0, ui::MUTED);
            ui::label(cx - 210.0, cy - 92.0, "Username", 19.0, ui::MUTED);
            if ui::text_field(cx - 210.0, cy - 82.0, 420.0, 46.0, &ed.login_user.clone(), "Username", ed.focus == Focus::LoginUser) {
                ed.focus = Focus::LoginUser;
            }
            ui::label(cx - 210.0, cy - 8.0, "Password", 19.0, ui::MUTED);
            let masked = "*".repeat(ed.login_pass.chars().count());
            if ui::text_field(cx - 210.0, cy + 2.0, 420.0, 46.0, &masked, "Password", ed.focus == Focus::LoginPass) {
                ed.focus = Focus::LoginPass;
            }
            match ed.focus {
                Focus::LoginUser => ui::edit_text(&mut ed.login_user, 20),
                Focus::LoginPass => ui::edit_text(&mut ed.login_pass, 64),
                _ => {}
            }
            let busy = ed.auth_rx.is_some();
            let main_label = if busy {
                "Please wait..."
            } else if ed.signup_mode {
                "Sign up"
            } else {
                "Log in"
            };
            if busy {
                ui::spinner(cx + 176.0, cy + 92.0, 11.0);
            }
            if (ui::button(cx - 210.0, cy + 66.0, 420.0, 52.0, main_label, true)
                || is_key_pressed(KeyCode::Enter))
                && !busy
            {
                let (u, pw, su) = (ed.login_user.clone(), ed.login_pass.clone(), ed.signup_mode);
                ed.status = if su { "Creating account...".into() } else { "Logging in...".into() };
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(if su {
                        supabase::signup(&u, &pw)
                    } else {
                        supabase::login(&u, &pw)
                    });
                });
                ed.auth_rx = Some(rx);
            }
            let switch_label = if ed.signup_mode {
                "Already have an account? Log in"
            } else {
                "New to Sowa? Sign up"
            };
            if ui::button(cx - 210.0, cy + 128.0, 420.0, 40.0, switch_label, false) {
                ed.signup_mode = !ed.signup_mode;
            }
            if ui::button(cx - 110.0, cy + 178.0, 220.0, 40.0, "Cancel", false)
                || is_key_pressed(KeyCode::Escape)
            {
                ed.show_login = false;
                ed.focus = Focus::None;
            }
        }

        // ---------- load dialog ----------
        if ed.show_load {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
            let cx = sw / 2.0;
            let cy = sh / 2.0;
            ui::panel(cx - 320.0, cy - 280.0, 640.0, 560.0);
            ui::heading2_centered(cx, cy - 228.0, "Load a", "Place", 36.0);
            let mut items: Vec<(String, Place)> = Vec::new();
            for p in ed.load_drafts() {
                items.push((format!("Draft: {}", p.name), p));
            }
            for p in load_library() {
                items.push((format!("Published: {}", p.name), p));
            }
            if items.is_empty() {
                ui::centered(cx, cy - 160.0, "No saved places yet.", 21.0, ui::MUTED);
                ui::centered(cx, cy - 128.0, "Build something and press Save.", 19.0, ui::MUTED);
            }
            let mut chosen: Option<Place> = None;
            for (i, (label, p)) in items.iter().take(8).enumerate() {
                let y = cy - 190.0 + i as f32 * 52.0;
                if ui::button(cx - 280.0, y, 560.0, 44.0, label, false) {
                    chosen = Some(p.clone());
                }
            }
            if let Some(p) = chosen {
                let name = p.name.clone();
                ed.set_place(p, &format!("Loaded '{name}'."));
            }
            if ui::button(cx - 110.0, cy + 205.0, 220.0, 48.0, "Cancel", false)
                || is_key_pressed(KeyCode::Escape)
            {
                ed.show_load = false;
            }
        }

        // ---------- import dialog ----------
        if ed.show_import {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
            let cx = sw / 2.0;
            let cy = sh / 2.0;
            ui::panel(cx - 340.0, cy - 210.0, 680.0, 420.0);
            ui::heading2_centered(cx, cy - 158.0, "Import", "3D", 38.0);
            ui::centered(cx, cy - 124.0, "Roblox place/model (.rbxlx / .rbxmx) or Blender mesh (.obj / .gltf / .glb)", 17.0, ui::MUTED);
            ui::centered(cx, cy - 100.0, "Tip: you can also drag & drop the file straight onto this window.", 16.0, ui::MUTED);
            ui::label(cx - 300.0, cy - 58.0, "File path", 17.0, ui::MUTED);
            if ui::text_field(cx - 300.0, cy - 48.0, 600.0, 46.0, &ed.import_path.clone(),
                "C:\\Users\\you\\Downloads\\myplace.rbxlx", ed.focus == Focus::ImportPath)
            {
                ed.focus = Focus::ImportPath;
            }
            if ed.focus == Focus::ImportPath {
                ui::edit_text(&mut ed.import_path, 260);
            }
            ui::label(cx - 300.0, cy + 34.0, "Parts, wedges, colors, materials and spawn import. Scripts are never", 16.0, ui::FAINT);
            ui::label(cx - 300.0, cy + 56.0, "imported or run. MeshParts/decals are skipped and counted in Output.", 16.0, ui::FAINT);
            ui::label(cx - 300.0, cy + 78.0, "Binary .rbxl? In Roblox Studio: File > Save to File As > .rbxlx first.", 16.0, ui::FAINT);
            let do_it = ui::button(cx - 300.0, cy + 104.0, 290.0, 52.0, "IMPORT", true)
                || (ed.focus == Focus::ImportPath && is_key_pressed(KeyCode::Enter));
            if do_it {
                let path = ed.import_path.trim().trim_matches('"').to_string();
                if path.is_empty() {
                    ed.status = "Paste a file path first, or drag & drop the file.".into();
                } else {
                    ed.do_import(std::path::Path::new(&path));
                    ed.show_import = false;
                }
            }
            if ui::button(cx + 10.0, cy + 104.0, 290.0, 52.0, "Cancel", false)
                || is_key_pressed(KeyCode::Escape)
            {
                ed.show_import = false;
            }
        }
        // Ctrl+K command palette
        ed.palette.handle_toggle();
        if ed.palette.open {
            let items: [(&str, &str); 12] = [
                ("Select tool", "V"), ("Move tool", "M"), ("Scale tool", ""),
                ("Rotate tool", "R"), ("Place part", ""), ("Erase one object", ""),
                ("Import 3D (Roblox / Blender)", ""), ("Playtest", "F5"),
                ("Publish game (+100 Sowas)", ""), ("Save draft", "Ctrl S"),
                ("Duplicate selected", "Ctrl D"), ("Undo", "Ctrl Z"),
            ];
            if let Some(choice) = ed.palette.draw(&items) {
                match choice {
                    0 => ed.tool = Tool::Select,
                    1 => ed.tool = Tool::Move,
                    2 => ed.tool = Tool::Scale,
                    3 => ed.tool = Tool::Rotate,
                    4 => ed.tool = Tool::Place,
                    5 => ed.tool = Tool::Erase,
                    6 => { ed.show_import = true; ed.focus = Focus::ImportPath; }
                    7 => {
                        ed.player = Some(PlayerState::new(&ed.place));
                        ed.play_time = 0.0;
                        ed.won = false;
                        ed.mode = Mode::Playtest;
                        ed.cam.yaw = 0.0; ed.cam.pitch = 0.32; ed.cam.dist = 13.0;
                    }
                    8 => { ed.show_publish = true; ed.focus = Focus::Name; }
                    9 => ed.save_draft(),
                    10 => ed.duplicate_selected(),
                    _ => ed.do_undo(),
                }
            }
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

fn playtest_frame(ed: &mut Editor, dt: f32) {
    let sw = screen_width();
    let sh = screen_height();
    if ed.player.is_none() {
        ed.player = Some(PlayerState::new(&ed.place));
    }
    ed.play_time += dt;
    if is_mouse_button_down(MouseButton::Right) {
        let d = mouse_delta_position();
        ed.cam.yaw -= d.x * 3.2;
        ed.cam.pitch = (ed.cam.pitch + d.y * 3.2).clamp(-0.15, 1.35);
    }
    let (_, wy) = mouse_wheel();
    ed.cam.dist = (ed.cam.dist - wy * 1.6).clamp(6.0, 26.0);

    if !ed.won {
        let fwd = vec3(-ed.cam.yaw.sin(), 0.0, -ed.cam.yaw.cos());
        let right = vec3(-fwd.z, 0.0, fwd.x);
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
        let place = ed.place.clone();
        if let Some(p) = ed.player.as_mut() {
            let ev = step_player(p, &place, [wish.x, wish.z], is_key_pressed(KeyCode::Space), ed.play_time, dt);
            if let Some(s) = &ed.sounds {
                if ev.jumped {
                    s.jump();
                }
                if ev.coin {
                    s.coin();
                }
                if ev.bounced {
                    s.bounce();
                }
                if ev.checkpoint {
                    s.checkpoint();
                }
                if ev.speed_pad {
                    s.speed();
                }
                if ev.died {
                    s.death();
                }
                if ev.won {
                    s.win();
                }
            }
            if ev.won {
                ed.won = true;
            }
        }
    }
    let ppos = ed.player.as_ref().unwrap().pos;
    ed.cam.target = vec3(ppos[0], ppos[1] + 1.2, ppos[2]);

    clear_background(sky_color(&ed.place));
    set_camera(&ed.cam.camera());
    draw_place(
        &ed.place,
        ed.play_time,
        ed.player.as_ref().map(|p| p.collected.as_slice()),
        None,
    );
    draw_dynamic(&ed.place, ed.player.as_ref().unwrap(), ed.play_time);
    draw_avatar_custom(ed.player.as_ref().unwrap(), &ed.avatar);
    set_default_camera();

    let p = ed.player.as_ref().unwrap();
    ui::panel(16.0, 16.0, 360.0, 86.0);
    ui::icon(ui::IconKind::Play, 44.0, 40.0, 22.0, ui::ACCENT2);
    ui::heading2(62.0, 48.0, "Play", "Test", 24.0);
    ui::label(
        32.0,
        82.0,
        &format!("Coins {} / {}", p.coins, ed.place.coin_total()),
        21.0,
        Color::new(1.0, 0.85, 0.3, 1.0),
    );
    // floating bottom bar: status left, Stop circle center, restart right
    ui::bottom_bar(10.0, sh - 74.0, sw - 20.0, 64.0);
    ui::label(26.0, sh - 50.0, "OUTPUT", 13.0, ui::FAINT);
    ui::label(26.0, sh - 26.0, "WASD move  |  SPACE jump  |  hold RIGHT MOUSE to orbit", 15.0, ui::TEXT);
    if ui::circle_stop(sw / 2.0, sh - 42.0, 26.0) || is_key_pressed(KeyCode::Escape) {
        ed.mode = Mode::Edit;
        ed.status = "Playtest done. Keep building!".into();
    }
    ui::label(sw / 2.0 + 40.0, sh - 36.0, "Stop", 16.0, ui::TEXT);
    if ui::button_icon_color(sw - 230.0, sh - 64.0, 204.0, 44.0, ui::IconKind::Redo, "Restart test", false, Some(ui::CARD)) {
        ed.player = Some(PlayerState::new(&ed.place));
        ed.play_time = 0.0;
        ed.won = false;
    }
    if let Some(msg) = &ed.player.as_ref().unwrap().message {
        ui::centered(sw / 2.0, sh - 96.0, msg, 22.0, WHITE);
    }
    if ed.won {
        ui::heading2_centered(sw / 2.0, 130.0, "YOU WIN!", "Your game works!", 40.0);
    }
    let _ = Axis::X; // keep import used in all cfgs
}

/// What a viewport click does. Pure + unit-tested: the regression guard
/// for "clicking anything deletes it". Select/Move/Scale can NEVER
/// delete; only the Erase tool deletes, and only the clicked object.
#[derive(Clone, Copy, PartialEq, Debug)]
enum ToolAction {
    Select(Option<usize>),
    Rotate(usize),
    Delete(usize),
    Place,
    None,
}

fn click_action(tool: Tool, hit: Option<usize>) -> ToolAction {
    match tool {
        Tool::Select | Tool::Move | Tool::Scale => ToolAction::Select(hit),
        Tool::Rotate => hit.map(ToolAction::Rotate).unwrap_or(ToolAction::Select(None)),
        Tool::Erase => hit.map(ToolAction::Delete).unwrap_or(ToolAction::None),
        Tool::Place => ToolAction::Place,
    }
}

#[cfg(test)]
mod tool_tests {
    use super::*;

    #[test]
    fn select_click_never_deletes() {
        for tool in [Tool::Select, Tool::Move, Tool::Scale] {
            assert_eq!(click_action(tool, Some(3)), ToolAction::Select(Some(3)));
            assert_eq!(click_action(tool, None), ToolAction::Select(None));
        }
    }

    #[test]
    fn only_erase_deletes_and_only_clicked() {
        assert_eq!(click_action(Tool::Erase, Some(5)), ToolAction::Delete(5));
        assert_eq!(click_action(Tool::Erase, None), ToolAction::None);
        assert_eq!(click_action(Tool::Place, Some(1)), ToolAction::Place);
        assert_eq!(click_action(Tool::Rotate, Some(2)), ToolAction::Rotate(2));
        assert_eq!(click_action(Tool::Rotate, None), ToolAction::Select(None));
    }
}
