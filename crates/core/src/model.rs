use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Kind {
    Normal,
    Bounce,
    Coin,
    Kill,
    Moving,
    Spawn,
    Goal,
    SpeedPad,
    Checkpoint,
    MegaBounce,
    Enemy,
    Button,
    Door,
    Spinner,
    Sign,
    Teleporter,
    Npc,
    Mesh,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Shape {
    #[default]
    Block,
    Wedge,
    Sphere,
    Cylinder,
}
impl Shape {
    pub const ALL: [Shape; 4] = [Shape::Block, Shape::Wedge, Shape::Sphere, Shape::Cylinder];
    pub fn label(self) -> &'static str {
        match self {
            Shape::Block => "Block",
            Shape::Wedge => "Wedge",
            Shape::Sphere => "Sphere",
            Shape::Cylinder => "Cylinder",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Material {
    #[default]
    Plastic,
    Wood,
    Metal,
    Glass,
    Neon,
    Grass,
    Stone,
}
impl Material {
    pub const ALL: [Material; 7] = [
        Material::Plastic, Material::Wood, Material::Metal, Material::Glass,
        Material::Neon, Material::Grass, Material::Stone,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Material::Plastic => "Plastic",
            Material::Wood => "Wood",
            Material::Metal => "Metal",
            Material::Glass => "Glass",
            Material::Neon => "Neon",
            Material::Grass => "Grass",
            Material::Stone => "Stone",
        }
    }
}

impl Kind {
    pub const ALL: [Kind; 18] = [
        Kind::Normal,
        Kind::Bounce,
        Kind::Coin,
        Kind::Kill,
        Kind::Moving,
        Kind::Spawn,
        Kind::Goal,
        Kind::SpeedPad,
        Kind::Checkpoint,
        Kind::MegaBounce,
        Kind::Enemy,
        Kind::Button,
        Kind::Door,
        Kind::Spinner,
        Kind::Sign,
        Kind::Teleporter,
        Kind::Npc,
        Kind::Mesh,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Kind::Normal => "Block",
            Kind::Bounce => "Bounce Pad",
            Kind::Coin => "Coin",
            Kind::Kill => "Kill Brick",
            Kind::Moving => "Moving Platform",
            Kind::Spawn => "Spawn Point",
            Kind::Goal => "Goal Flag",
            Kind::SpeedPad => "Speed Pad",
            Kind::Checkpoint => "Checkpoint",
            Kind::MegaBounce => "Mega Bounce",
            Kind::Enemy => "Enemy",
            Kind::Button => "Button",
            Kind::Door => "Door",
            Kind::Spinner => "Spinner",
            Kind::Sign => "Text Sign",
            Kind::Teleporter => "Teleporter",
            Kind::Npc => "NPC",
            Kind::Mesh => "Imported Mesh",
        }
    }
    /// Solid kinds collide. Coins/goal/spawn/speed pads/checkpoints are
    /// flush triggers you run over, not walls you bump into.
    pub fn solid(self) -> bool {
        matches!(self, Kind::Normal | Kind::Bounce | Kind::Kill | Kind::Moving | Kind::MegaBounce | Kind::Door | Kind::Sign | Kind::Mesh)
    }
    pub fn default_color(self) -> [u8; 3] {
        match self {
            Kind::Normal => [96, 165, 250],
            Kind::Bounce => [74, 222, 128],
            Kind::Coin => [250, 204, 21],
            Kind::Kill => [239, 68, 68],
            Kind::Moving => [192, 132, 252],
            Kind::Spawn => [45, 212, 191],
            Kind::Goal => [251, 146, 60],
            Kind::SpeedPad => [56, 189, 248],
            Kind::Checkpoint => [34, 197, 94],
            Kind::MegaBounce => [217, 70, 239],
            Kind::Enemy => [220, 38, 38],
            Kind::Button => [250, 204, 21],
            Kind::Door => [146, 98, 57],
            Kind::Spinner => [239, 68, 68],
            Kind::Sign => [180, 130, 80],
            Kind::Teleporter => [168, 85, 247],
            Kind::Npc => [74, 222, 128],
            Kind::Mesh => [180, 184, 200],
        }
    }
    pub fn default_size(self) -> [f32; 3] {
        match self {
            Kind::Coin => [1.0, 1.0, 0.3],
            Kind::Spawn => [4.0, 0.5, 4.0],
            Kind::Goal => [2.0, 4.0, 2.0],
            Kind::Bounce => [3.0, 0.6, 3.0],
            Kind::SpeedPad => [4.0, 0.4, 4.0],
            Kind::Checkpoint => [4.0, 0.5, 4.0],
            Kind::MegaBounce => [3.0, 0.6, 3.0],
            Kind::Enemy => [1.6, 2.0, 1.6],
            Kind::Button => [2.0, 0.4, 2.0],
            Kind::Door => [4.0, 6.0, 0.8],
            Kind::Spinner => [8.0, 0.6, 1.0],
            Kind::Sign => [3.0, 2.4, 0.4],
            Kind::Teleporter => [3.0, 0.4, 3.0],
            Kind::Npc => [1.6, 2.2, 1.6],
            Kind::Moving => [4.0, 0.8, 4.0],
            Kind::Mesh => [4.0, 4.0, 4.0],
            _ => [2.0, 2.0, 2.0],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub fn label(self) -> &'static str {
        match self {
            Axis::X => "X (side)",
            Axis::Y => "Y (up)",
            Axis::Z => "Z (front)",
        }
    }
    pub fn next(self) -> Axis {
        match self {
            Axis::X => Axis::Y,
            Axis::Y => Axis::Z,
            Axis::Z => Axis::X,
        }
    }
}

/// Imported 3D mesh (Blender OBJ/glTF, capped + simplified on import).
/// Vertices are local, centered on the block pos; AABB = block size.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MeshData {
    pub verts: Vec<[f32; 3]>,
    pub tris: Vec<[u32; 3]>,
    #[serde(default)]
    pub colors: Vec<[u8; 3]>, // per-vertex, may be empty
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Block {
    /// Center position in studs.
    pub pos: [f32; 3],
    pub size: [f32; 3],
    pub color: [u8; 3],
    pub kind: Kind,
    #[serde(default = "default_axis")]
    pub axis: Axis,
    /// Moving platforms travel +/- range studs along axis.
    #[serde(default = "default_range")]
    pub range: f32,
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub shape: Shape,
    #[serde(default)]
    pub material: Material,
    #[serde(default)]
    pub transparency: f32,
    #[serde(default = "default_true")]
    pub collide: bool,
    #[serde(default = "default_true")]
    pub anchored: bool,
    /// Y rotation in degrees (45/90 steps in Studios).
    #[serde(default)]
    pub rotation: f32,
    /// Sign/NPC text, or button->door link name.
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh: Option<MeshData>,
}

fn default_true() -> bool {
    true
}

fn default_axis() -> Axis {
    Axis::X
}
fn default_range() -> f32 {
    5.0
}
fn default_speed() -> f32 {
    0.8
}

impl Block {
    pub fn new(kind: Kind, pos: [f32; 3]) -> Self {
        Block {
            pos,
            size: kind.default_size(),
            color: kind.default_color(),
            kind,
            axis: Axis::X,
            range: 5.0,
            speed: 0.8,
            name: kind.label().to_string(),
            shape: Shape::Block,
            material: Material::Plastic,
            transparency: 0.0,
            collide: true,
            anchored: true,
            rotation: 0.0,
            mesh: None,
            text: match kind {
                Kind::Sign => "Hello!".to_string(),
                Kind::Npc => "Hi! Welcome to my game!".to_string(),
                _ => String::new(),
            },
        }
    }
    /// Center at time t (moving platforms oscillate).
    pub fn pos_at(&self, t: f32) -> [f32; 3] {
        let mut p = self.pos;
        if self.kind == Kind::Moving {
            let off = (t * self.speed).sin() * self.range;
            match self.axis {
                Axis::X => p[0] += off,
                Axis::Y => p[1] += off,
                Axis::Z => p[2] += off,
            }
        }
        p
    }
    pub fn min_at(&self, t: f32) -> [f32; 3] {
        let p = self.pos_at(t);
        [
            p[0] - self.size[0] / 2.0,
            p[1] - self.size[1] / 2.0,
            p[2] - self.size[2] / 2.0,
        ]
    }
    pub fn max_at(&self, t: f32) -> [f32; 3] {
        let p = self.pos_at(t);
        [
            p[0] + self.size[0] / 2.0,
            p[1] + self.size[1] / 2.0,
            p[2] + self.size[2] / 2.0,
        ]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    pub blocks: Vec<Block>,
    #[serde(default = "default_sky")]
    pub sky: [u8; 3],
    #[serde(default)]
    pub fog: bool,
    /// 0 = midnight, 0.5 = noon, 1 = midnight.
    #[serde(default = "default_time")]
    pub time_of_day: f32,
}

fn default_sky() -> [u8; 3] {
    [135, 206, 250]
}
fn default_time() -> f32 {
    0.5
}

pub const MAX_PLACE_JSON_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_BLOCKS: usize = 20_000;
pub const MAX_MESH_VERTS: usize = 6_000;
pub const MAX_MESH_TRIS: usize = 12_000;
pub const MAX_TOTAL_MESH_TRIS: usize = 120_000;

/// Strip control + bidi-override + zero-width format chars (spoofing /
/// renderer abuse) and cap length in chars.
pub fn sanitize_text(s: &str, max_chars: usize) -> String {
    s.chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(*c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{061C}' | '\u{E0000}'..='\u{E007F}')
        })
        .take(max_chars)
        .collect()
}

impl Place {
    pub fn new(name: &str) -> Self {
        Place {
            name: name.to_string(),
            description: String::new(),
            author: String::new(),
            blocks: Vec::new(),
            sky: default_sky(),
            fog: false,
            time_of_day: 0.5,
        }
    }
    pub fn spawn_pos(&self) -> [f32; 3] {
        for b in &self.blocks {
            if b.kind == Kind::Spawn {
                return [b.pos[0], b.pos[1] + b.size[1] / 2.0 + 1.0, b.pos[2]];
            }
        }
        [0.0, 3.0, 0.0]
    }
    pub fn coin_total(&self) -> usize {
        self.blocks.iter().filter(|b| b.kind == Kind::Coin).count()
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
    pub fn from_json(s: &str) -> Result<Place, String> {
        if s.len() > MAX_PLACE_JSON_BYTES {
            return Err("Place file is too large.".into());
        }
        let mut place: Place = serde_json::from_str(s).map_err(|e| e.to_string())?;
        place.validate();
        Ok(place)
    }

    /// Security choke point: places come from remote hosts, other users'
    /// uploads and local files, so cap counts, clamp numbers to finite
    /// sane ranges and sanitize every string before physics/render see it.
    pub fn validate(&mut self) {
        self.name = sanitize_text(&self.name, 64);
        if self.name.trim().is_empty() { self.name = "Untitled Game".into(); }
        self.description = sanitize_text(&self.description, 256);
        self.author = sanitize_text(&self.author, 32);
        if !self.time_of_day.is_finite() { self.time_of_day = 0.5; }
        self.time_of_day = self.time_of_day.clamp(0.0, 1.0);
        self.blocks.truncate(MAX_BLOCKS);
        let mut mesh_budget = MAX_TOTAL_MESH_TRIS;
        for b in &mut self.blocks {
            for i in 0..3 {
                if !b.pos[i].is_finite() { b.pos[i] = 0.0; }
                b.pos[i] = b.pos[i].clamp(-1000.0, 1000.0);
                if !b.size[i].is_finite() { b.size[i] = 1.0; }
                b.size[i] = b.size[i].clamp(0.05, 512.0);
            }
            if !b.range.is_finite() { b.range = 5.0; }
            b.range = b.range.clamp(0.0, 200.0);
            if !b.speed.is_finite() { b.speed = 0.8; }
            b.speed = b.speed.clamp(0.0, 20.0);
            if !b.rotation.is_finite() { b.rotation = 0.0; }
            b.rotation = b.rotation.rem_euclid(360.0);
            if !b.transparency.is_finite() { b.transparency = 0.0; }
            b.transparency = b.transparency.clamp(0.0, 1.0);
            b.name = sanitize_text(&b.name, 64);
            b.text = sanitize_text(&b.text, 256);
            if let Some(m) = &mut b.mesh {
                m.verts.truncate(MAX_MESH_VERTS);
                for v in &mut m.verts { for c in v.iter_mut() {
                    if !c.is_finite() { *c = 0.0; }
                    *c = c.clamp(-1000.0, 1000.0);
                } }
                let nv = m.verts.len() as u32;
                m.tris.retain(|t| t.iter().all(|&i| i < nv));
                let allowed = mesh_budget.min(MAX_MESH_TRIS);
                m.tris.truncate(allowed);
                mesh_budget = mesh_budget.saturating_sub(m.tris.len());
                m.colors.truncate(m.verts.len());
                if m.verts.is_empty() || m.tris.is_empty() { b.mesh = None; }
            }
        }
    }
}

/// Shared games library: Documents/Sowa/games (no admin needed on Windows).
/// Falls back to ./games next to the working directory.
pub fn library_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile).join("Documents").join("Sowa").join("games");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join("Documents").join("Sowa").join("games");
    }
    PathBuf::from("games")
}

/// Documents/Sowa (avatar.json lives here; games/ and places/ below it).
pub fn sowa_dir() -> PathBuf {
    library_dir()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("Sowa"))
}

/// Places the player also scans: ./games next to the exe / working dir.
pub fn local_games_dir() -> PathBuf {
    PathBuf::from("games")
}

pub fn slug(name: &str) -> String {
    let mut s: String = name
        .chars()
        .take(64)
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "my-game".to_string()
    } else {
        s
    }
}

/// Publish a place into the library as <slug>.sowaplace. Returns the file path.
pub fn publish(place: &Place) -> Result<PathBuf, String> {
    let dir = library_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.sowaplace", slug(&place.name)));
    std::fs::write(&path, place.to_json()).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Load every published game from the library + ./games.
pub fn load_library() -> Vec<Place> {
    let mut out = Vec::new();
    for dir in [library_dir(), local_games_dir()] {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for e in entries.flatten().take(200) {
                if out.len() >= 100 { break; }
                let p = e.path();
                let is_place = p
                    .extension()
                    .map(|x| x == "sowaplace" || x == "json")
                    .unwrap_or(false);
                if is_place
                    && e.metadata().map(|m| m.len() as usize <= MAX_PLACE_JSON_BYTES).unwrap_or(false)
                {
                    if let Ok(text) = std::fs::read_to_string(&p) {
                        if let Ok(place) = Place::from_json(&text) {
                            if !out.iter().any(|q: &Place| q.name == place.name) {
                                out.push(place);
                            }
                        }
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostile_place_json_is_sanitized() {
        // 1e30 -> inf, negative/huge sizes, bidi spoofing, OOB mesh tris
        let json = r#"{"name":"Evil\u202EGame","description":"x","author":"a",
          "time_of_day":1e30,
          "blocks":[{"pos":[1e30,0,0],"size":[-5,1e30,2],"color":[1,2,3],
            "kind":"Normal","name":"b\u200B","text":"hi\u202Ethere",
            "mesh":{"verts":[[0,0,0],[1,0,0],[0,1,0]],"tris":[[0,1,99],[0,1,2]],"colors":[]}}]}"#;
        let place = Place::from_json(json).unwrap();
        assert!(!place.name.contains('\u{202E}'));
        assert_eq!(place.time_of_day, 1.0); // clamped
        let b = &place.blocks[0];
        assert!(b.pos.iter().all(|v| v.is_finite()));
        assert!(b.size.iter().all(|v| (0.05..=512.0).contains(v)));
        assert_eq!(b.mesh.as_ref().unwrap().tris.len(), 1);
        assert!(Place::from_json(&"x".repeat(MAX_PLACE_JSON_BYTES + 1)).is_err());
    }

    #[test]
    fn save_load_round_trip() {
        let mut p = Place::new("Test Game");
        p.description = "hi".into();
        let mut m = Block::new(Kind::Moving, [1.0, 2.0, 3.0]);
        m.axis = Axis::Z;
        m.range = 7.0;
        p.blocks.push(Block::new(Kind::Spawn, [0.0, 0.25, 0.0]));
        p.blocks.push(m);
        p.blocks.push(Block::new(Kind::Coin, [0.0, 2.0, -5.0]));
        let back = Place::from_json(&p.to_json()).unwrap();
        assert_eq!(back.name, "Test Game");
        assert_eq!(back.blocks.len(), 3);
        assert_eq!(back.blocks[1].axis, Axis::Z);
        assert_eq!(back.coin_total(), 1);
        assert_eq!(back.spawn_pos(), [0.0, 1.5, 0.0]);
    }

    #[test]
    fn old_v01_place_still_loads() {
        // v0.1 format: only original kinds, no newer fields.
        let json = r#"{"name":"Old","blocks":[
            {"pos":[0,0.25,0],"size":[4,0.5,4],"color":[45,212,191],"kind":"Spawn"},
            {"pos":[0,2,-5],"size":[1,1,0.3],"color":[250,204,21],"kind":"Coin"}
        ]}"#;
        let p = Place::from_json(json).unwrap();
        assert_eq!(p.blocks.len(), 2);
        assert_eq!(p.coin_total(), 1);
    }

    #[test]
    fn new_fields_round_trip() {
        let mut p = Place::new("V3");
        p.sky = [10, 20, 30];
        p.fog = true;
        p.time_of_day = 0.75;
        let mut blk = Block::new(Kind::Sign, [1.0, 2.0, 3.0]);
        blk.name = "Welcome Sign".into();
        blk.shape = Shape::Wedge;
        blk.material = Material::Neon;
        blk.transparency = 0.4;
        blk.collide = false;
        blk.anchored = false;
        blk.rotation = 90.0;
        blk.text = "You made it!".into();
        p.blocks.push(blk);
        p.blocks.push(Block::new(Kind::Enemy, [5.0, 1.0, 0.0]));
        let back = Place::from_json(&p.to_json()).unwrap();
        assert_eq!(back.sky, [10, 20, 30]);
        assert!(back.fog);
        assert_eq!(back.blocks[0].name, "Welcome Sign");
        assert_eq!(back.blocks[0].shape, Shape::Wedge);
        assert_eq!(back.blocks[0].material, Material::Neon);
        assert!(!back.blocks[0].collide);
        assert_eq!(back.blocks[0].text, "You made it!");
        assert_eq!(back.blocks[1].kind, Kind::Enemy);
    }

    #[test]
    fn slug_works() {
        assert_eq!(slug("My Cool Game!"), "my-cool-game");
        assert_eq!(slug("   "), "my-game");
    }

    #[test]
    fn moving_platform_oscillates() {
        let mut b = Block::new(Kind::Moving, [0.0, 0.0, 0.0]);
        b.range = 5.0;
        b.speed = 1.0;
        assert!(b.pos_at(0.0)[0].abs() < 0.001);
        assert!((b.pos_at(std::f32::consts::FRAC_PI_2)[0] - 5.0).abs() < 0.01);
    }
}
