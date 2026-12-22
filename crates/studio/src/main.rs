//! Sowa Studios — the editor. Build places, playtest them, publish them
//! to the Sowa player app.

use macroquad::prelude::*;
use sowa_core::model::{library_dir, load_library, publish, slug, Axis, Block, Kind, Place};
use sowa_core::physics::{step_player, PlayerState, WALK_SPEED};
use sowa_core::places::{demo_place, template_baseplate, template_blank, template_obby};
use sowa_core::avatar::{load_avatar, Avatar};
use sowa_core::render::{draw_avatar_custom, draw_grid, draw_place, ray_aabb, OrbitCam};
use sowa_core::sound::Sounds;
use sowa_core::ui;
use std::path::PathBuf;

fn window_conf() -> Conf {
    Conf {
        window_title: "Sowa Studios".to_owned(),
        window_width: 1280,
        window_height: 720,
        ..Default::default()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Place,
    Erase,
}

#[derive(Clone, Copy, PartialEq)]
enum Focus {
    None,
    Name,
    Desc,
    Author,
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
    status: String,
    mode: Mode,
    show_publish: bool,
    show_load: bool,
    focus: Focus,
    sounds: Option<Sounds>,
    avatar: Avatar,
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
            status: "Welcome to Sowa Studios! This is the demo place — edit it, playtest it, publish it.".into(),
            mode: Mode::Edit,
            show_publish: false,
            show_load: false,
            focus: Focus::None,
            sounds: None,
            avatar: load_avatar(),
            player: None,
            play_time: 0.0,
            won: false,
        }
    }
    fn snapshot(&mut self) {
        self.undo.push(self.place.clone());
        if self.undo.len() > 60 {
            self.undo.remove(0);
        }
    }
    fn do_undo(&mut self) {
        if let Some(p) = self.undo.pop() {
            self.place = p;
            self.selected = None;
            self.status = "Undone.".into();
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

fn in_rect(mx: f32, my: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    mx >= x && mx <= x + w && my >= y && my <= y + h
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut ed = Editor::new();
    ed.sounds = Some(Sounds::load().await);
    loop {
        let dt = get_frame_time().min(0.05);
        let sw = screen_width();
        let sh = screen_height();

        if ed.mode == Mode::Playtest {
            playtest_frame(&mut ed, dt);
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
        let over_viewport = mx > 218.0 && mx < sw - 258.0 && my > 58.0 && my < sh - 40.0
            && !ed.show_publish && !ed.show_load;
        if over_viewport {
            let (_, wy) = mouse_wheel();
            ed.cam.dist = (ed.cam.dist - wy * 3.0).clamp(8.0, 110.0);
        }
        if ed.focus == Focus::None {
            let fwd = vec3(-ed.cam.yaw.sin(), 0.0, -ed.cam.yaw.cos());
            let right = vec3(-fwd.z, 0.0, fwd.x);
            let speed = 26.0 * dt;
            if is_key_down(KeyCode::W) {
                ed.cam.target += fwd * speed;
            }
            if is_key_down(KeyCode::S) {
                ed.cam.target -= fwd * speed;
            }
            if is_key_down(KeyCode::A) {
                ed.cam.target -= right * speed;
            }
            if is_key_down(KeyCode::D) {
                ed.cam.target += right * speed;
            }
            if is_key_down(KeyCode::E) {
                ed.cam.target.y += speed;
            }
            if is_key_down(KeyCode::Q) {
                ed.cam.target.y -= speed;
            }
            if is_key_down(KeyCode::LeftControl) && is_key_pressed(KeyCode::Z) {
                ed.do_undo();
            }
            if is_key_pressed(KeyCode::Delete) || is_key_pressed(KeyCode::Backspace) {
                if let Some(i) = ed.selected {
                    ed.snapshot();
                    ed.place.blocks.remove(i);
                    ed.selected = None;
                    ed.status = "Block deleted.".into();
                }
            }
            // Arrow keys nudge selected block
            if let Some(i) = ed.selected {
                let step = if is_key_down(KeyCode::LeftShift) { 0.5 } else { 1.0 };
                let mut moved = false;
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
                    let px = (origin.x + dir.x * t).round();
                    let pz = (origin.z + dir.z * t).round();
                    if px.abs() < 90.0 && pz.abs() < 90.0 {
                        ghost = Some([px, size[1] / 2.0, pz]);
                    }
                }
            }
        }
        if over_viewport && is_mouse_button_released(MouseButton::Left) {
            match ed.tool {
                Tool::Select => {
                    ed.selected = hit.map(|h| h.0);
                    if let Some(i) = ed.selected {
                        ed.color = ed.place.blocks[i].color;
                        ed.status = format!(
                            "Selected {} — arrows move it, right panel edits it.",
                            ed.place.blocks[i].kind.label()
                        );
                    }
                }
                Tool::Erase => {
                    if let Some((i, _, _, _)) = hit {
                        ed.snapshot();
                        let k = ed.place.blocks[i].kind.label();
                        ed.place.blocks.remove(i);
                        ed.selected = None;
                        ed.status = format!("Removed {k}.");
                    }
                }
                Tool::Place => {
                    if let Some(c) = ghost {
                        ed.snapshot();
                        let mut blk = Block::new(ed.kind, c);
                        blk.color = ed.color;
                        if ed.kind == Kind::Coin {
                            blk.pos[1] += 0.7;
                        }
                        // Only one spawn: replace old
                        if ed.kind == Kind::Spawn {
                            ed.place.blocks.retain(|b| b.kind != Kind::Spawn);
                        }
                        ed.place.blocks.push(blk);
                        if let Some(s) = &ed.sounds {
                            s.click();
                        }
                        ed.selected = Some(ed.place.blocks.len() - 1);
                        ed.status = format!("Placed {}. Click again to stack more!", ed.kind.label());
                    }
                }
            }
        }

        // ---------- draw world ----------
        clear_background(Color::new(0.53, 0.81, 0.98, 1.0));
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

        // ---------- top bar ----------
        draw_rectangle(0.0, 0.0, sw, 58.0, ui::PANEL);
        ui::label(16.0, 38.0, "SOWA STUDIOS", 27.0, ui::TEXT);
        ui::label(205.0, 38.0, &ed.place.name, 21.0, ui::ACCENT2);
        let mut bx = sw - 760.0;
        if ui::button(bx, 10.0, 104.0, 38.0, "Playtest", true) {
            ed.player = Some(PlayerState::new(&ed.place));
            ed.play_time = 0.0;
            ed.won = false;
            ed.mode = Mode::Playtest;
            ed.cam.yaw = 0.0;
            ed.cam.pitch = 0.32;
            ed.cam.dist = 13.0;
        }
        bx += 112.0;
        if ui::button(bx, 10.0, 104.0, 38.0, "Publish", true) {
            ed.show_publish = true;
            ed.focus = Focus::Name;
        }
        bx += 112.0;
        if ui::button(bx, 10.0, 84.0, 38.0, "Save", false) {
            ed.save_draft();
        }
        bx += 92.0;
        if ui::button(bx, 10.0, 84.0, 38.0, "Load", false) {
            ed.show_load = true;
        }
        bx += 92.0;
        if ui::button(bx, 10.0, 84.0, 38.0, "Undo", false) {
            ed.do_undo();
        }
        bx += 92.0;
        if ui::button(bx, 10.0, 84.0, 38.0, "Clear", false) {
            ed.snapshot();
            ed.place.blocks.clear();
            ed.selected = None;
            ed.status = "Cleared. Undo brings it back.".into();
        }

        // ---------- left panel: tools ----------
        ui::panel(10.0, 68.0, 198.0, sh - 118.0);
        ui::label(24.0, 98.0, "TOOLS", 19.0, ui::MUTED);
        for (i, (tool, name)) in [
            (Tool::Select, "Select"),
            (Tool::Place, "Place"),
            (Tool::Erase, "Erase"),
        ]
        .iter()
        .enumerate()
        {
            let y = 106.0 + i as f32 * 40.0;
            if ui::button(22.0, y, 174.0, 35.0, name, ed.tool == *tool) {
                ed.tool = *tool;
            }
        }
        ui::label(24.0, 240.0, "BLOCKS", 19.0, ui::MUTED);
        for (i, kind) in Kind::ALL.iter().enumerate() {
            let y = 250.0 + i as f32 * 36.0;
            let active = ed.tool == Tool::Place && ed.kind == *kind;
            if ui::button(22.0, y, 174.0, 32.0, kind.label(), active) {
                ed.kind = *kind;
                ed.color = kind.default_color();
                ed.tool = Tool::Place;
            }
            let c = kind.default_color();
            draw_rectangle(
                30.0,
                y + 8.0,
                16.0,
                16.0,
                Color::from_rgba(c[0], c[1], c[2], 255),
            );
        }
        let cy = 250.0 + Kind::ALL.len() as f32 * 36.0 + 12.0;
        ui::label(24.0, cy, "COLOR", 19.0, ui::MUTED);
        for (i, c) in PALETTE.iter().enumerate() {
            let x = 24.0 + (i % 6) as f32 * 30.0;
            let y = cy + 10.0 + (i / 6) as f32 * 30.0;
            draw_rectangle(x, y, 26.0, 26.0, Color::from_rgba(c[0], c[1], c[2], 255));
            if ed.color == *c {
                draw_rectangle_lines(x - 2.0, y - 2.0, 30.0, 30.0, 3.0, WHITE);
            }
            if in_rect(mx, my, x, y, 26.0, 26.0) && is_mouse_button_released(MouseButton::Left) {
                ed.color = *c;
                if let Some(i) = ed.selected {
                    ed.snapshot();
                    ed.place.blocks[i].color = *c;
                }
            }
        }

        // ---------- right panel: properties ----------
        let rx = sw - 248.0;
        ui::panel(rx, 68.0, 238.0, sh - 118.0);
        ui::label(rx + 14.0, 98.0, "PROPERTIES", 19.0, ui::MUTED);
        if let Some(i) = ed.selected {
            if i < ed.place.blocks.len() {
                let (kind_label, pos, size, axis, range, speed) = {
                    let b = &ed.place.blocks[i];
                    (b.kind.label(), b.pos, b.size, b.axis, b.range, b.speed)
                };
                ui::label(rx + 14.0, 130.0, kind_label, 24.0, ui::TEXT);
                ui::label(
                    rx + 14.0,
                    156.0,
                    &format!("Pos  {:.1}, {:.1}, {:.1}", pos[0], pos[1], pos[2]),
                    18.0,
                    ui::MUTED,
                );
                ui::label(
                    rx + 14.0,
                    180.0,
                    &format!("Size {:.1} x {:.1} x {:.1}", size[0], size[1], size[2]),
                    18.0,
                    ui::MUTED,
                );
                // Move buttons
                ui::label(rx + 14.0, 214.0, "Move", 19.0, ui::TEXT);
                let moves: [(&str, usize, f32); 6] = [
                    ("X-", 0, -1.0),
                    ("X+", 0, 1.0),
                    ("Y-", 1, -1.0),
                    ("Y+", 1, 1.0),
                    ("Z-", 2, -1.0),
                    ("Z+", 2, 1.0),
                ];
                for (k, (name, axis_i, d)) in moves.iter().enumerate() {
                    let x = rx + 14.0 + (k % 3) as f32 * 72.0;
                    let y = 224.0 + (k / 3) as f32 * 42.0;
                    if ui::button(x, y, 64.0, 36.0, name, false) {
                        ed.place.blocks[i].pos[*axis_i] += d;
                    }
                }
                ui::label(rx + 14.0, 330.0, "Resize", 19.0, ui::TEXT);
                let resizes: [(&str, usize, f32); 6] = [
                    ("W-", 0, -1.0),
                    ("W+", 0, 1.0),
                    ("H-", 1, -1.0),
                    ("H+", 1, 1.0),
                    ("D-", 2, -1.0),
                    ("D+", 2, 1.0),
                ];
                for (k, (name, axis_i, d)) in resizes.iter().enumerate() {
                    let x = rx + 14.0 + (k % 3) as f32 * 72.0;
                    let y = 340.0 + (k / 3) as f32 * 42.0;
                    if ui::button(x, y, 64.0, 36.0, name, false) {
                        let b = &mut ed.place.blocks[i];
                        b.size[*axis_i] = (b.size[*axis_i] + d).clamp(0.4, 60.0);
                    }
                }
                if ed.place.blocks[i].kind == Kind::Moving {
                    ui::label(rx + 14.0, 452.0, "Moving platform", 19.0, ui::TEXT);
                    if ui::button(rx + 14.0, 462.0, 210.0, 36.0, &format!("Axis: {}", axis.label()), false) {
                        ed.place.blocks[i].axis = axis.next();
                    }
                    ui::label(rx + 14.0, 526.0, &format!("Range {:.0} studs", range), 18.0, ui::MUTED);
                    if ui::button(rx + 14.0, 534.0, 100.0, 34.0, "Range -", false) {
                        ed.place.blocks[i].range = (range - 1.0).clamp(1.0, 30.0);
                    }
                    if ui::button(rx + 124.0, 534.0, 100.0, 34.0, "Range +", false) {
                        ed.place.blocks[i].range = (range + 1.0).clamp(1.0, 30.0);
                    }
                    ui::label(rx + 14.0, 596.0, &format!("Speed {:.1}", speed), 18.0, ui::MUTED);
                    if ui::button(rx + 14.0, 604.0, 100.0, 34.0, "Slower", false) {
                        ed.place.blocks[i].speed = (speed - 0.2).clamp(0.2, 3.0);
                    }
                    if ui::button(rx + 124.0, 604.0, 100.0, 34.0, "Faster", false) {
                        ed.place.blocks[i].speed = (speed + 0.2).clamp(0.2, 3.0);
                    }
                }
                if ui::button(rx + 14.0, sh - 108.0, 210.0, 40.0, "Delete block", false) {
                    ed.snapshot();
                    ed.place.blocks.remove(i);
                    ed.selected = None;
                    ed.status = "Block deleted.".into();
                }
            }
        } else {
            ui::label(rx + 14.0, 132.0, "Nothing selected.", 19.0, ui::MUTED);
            ui::label(rx + 14.0, 160.0, "Pick a block type on the", 18.0, ui::MUTED);
            ui::label(rx + 14.0, 184.0, "left, then click in the", 18.0, ui::MUTED);
            ui::label(rx + 14.0, 208.0, "world to place it.", 18.0, ui::MUTED);
            ui::label(rx + 14.0, 248.0, "Templates", 19.0, ui::TEXT);
            if ui::button(rx + 14.0, 258.0, 210.0, 38.0, "Baseplate", false) {
                ed.set_place(template_baseplate(), "Baseplate template loaded.");
            }
            if ui::button(rx + 14.0, 304.0, 210.0, 38.0, "Obby course", false) {
                ed.set_place(template_obby(), "Obby template loaded — make it yours!");
            }
            if ui::button(rx + 14.0, 350.0, 210.0, 38.0, "Blank place", false) {
                ed.set_place(template_blank(), "Blank place. Build anything!");
            }
            if ui::button(rx + 14.0, 396.0, 210.0, 38.0, "Demo place", false) {
                ed.set_place(demo_place(), "Demo place loaded.");
            }
        }

        // ---------- status bar ----------
        draw_rectangle(0.0, sh - 40.0, sw, 40.0, ui::PANEL);
        ui::label(14.0, sh - 14.0, &ed.status, 18.0, ui::TEXT);
        ui::label(
            sw - 620.0,
            sh - 14.0,
            "Right-drag orbit • wheel zoom • WASD/QE pan • Ctrl+Z undo",
            17.0,
            ui::MUTED,
        );

        // ---------- publish dialog ----------
        if ed.show_publish {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
            let cx = sw / 2.0;
            let cy = sh / 2.0;
            ui::panel(cx - 300.0, cy - 240.0, 600.0, 480.0);
            ui::centered(cx, cy - 185.0, "Publish your game", 36.0, ui::TEXT);
            ui::centered(
                cx,
                cy - 150.0,
                "It will appear in the Sowa player app.",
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
                Focus::None => {}
            }
            if ui::button(cx - 260.0, cy + 140.0, 250.0, 56.0, "PUBLISH", true) {
                if ed.place.name.trim().is_empty() {
                    ed.status = "Give your game a name first!".into();
                } else {
                    match publish(&ed.place) {
                        Ok(path) => {
                            ed.status = format!(
                                "Published '{}'! Open Sowa and hit Refresh. ({})",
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
            if ui::button(cx + 10.0, cy + 140.0, 250.0, 56.0, "Cancel", false)
                || is_key_pressed(KeyCode::Escape)
            {
                ed.show_publish = false;
                ed.focus = Focus::None;
            }
        }

        // ---------- load dialog ----------
        if ed.show_load {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
            let cx = sw / 2.0;
            let cy = sh / 2.0;
            ui::panel(cx - 320.0, cy - 280.0, 640.0, 560.0);
            ui::centered(cx, cy - 228.0, "Load a place", 34.0, ui::TEXT);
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

    clear_background(Color::new(0.53, 0.81, 0.98, 1.0));
    set_camera(&ed.cam.camera());
    draw_place(
        &ed.place,
        ed.play_time,
        ed.player.as_ref().map(|p| p.collected.as_slice()),
        None,
    );
    draw_avatar_custom(ed.player.as_ref().unwrap(), &ed.avatar);
    set_default_camera();

    let p = ed.player.as_ref().unwrap();
    ui::panel(16.0, 16.0, 360.0, 86.0);
    ui::label(32.0, 48.0, "PLAYTEST", 24.0, ui::ACCENT2);
    ui::label(
        32.0,
        82.0,
        &format!("Coins {} / {}", p.coins, ed.place.coin_total()),
        21.0,
        Color::new(1.0, 0.85, 0.3, 1.0),
    );
    if ui::button(sw - 220.0, 16.0, 204.0, 50.0, "Back to Studio", true)
        || is_key_pressed(KeyCode::Escape)
    {
        ed.mode = Mode::Edit;
        ed.status = "Playtest done. Keep building!".into();
    }
    if ui::button(sw - 220.0, 76.0, 204.0, 44.0, "Restart test", false) {
        ed.player = Some(PlayerState::new(&ed.place));
        ed.play_time = 0.0;
        ed.won = false;
    }
    ui::label(
        16.0,
        sh - 16.0,
        "WASD move  •  SPACE jump  •  hold RIGHT MOUSE to orbit  •  ESC back to Studio",
        18.0,
        Color::new(0.1, 0.12, 0.2, 0.85),
    );
    if ed.won {
        ui::centered(sw / 2.0, 130.0, "YOU WIN! Your game works!", 44.0, Color::new(1.0, 0.85, 0.3, 1.0));
    }
    let _ = Axis::X; // keep import used in all cfgs
}
