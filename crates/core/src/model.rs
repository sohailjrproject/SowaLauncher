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
}

impl Kind {
    pub const ALL: [Kind; 10] = [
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
        }
    }
    /// Solid kinds collide. Coins/goal/spawn/speed pads/checkpoints are
    /// flush triggers you run over, not walls you bump into.
    pub fn solid(self) -> bool {
        matches!(self, Kind::Normal | Kind::Bounce | Kind::Kill | Kind::Moving | Kind::MegaBounce)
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
            Kind::Moving => [4.0, 0.8, 4.0],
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
}

impl Place {
    pub fn new(name: &str) -> Self {
        Place {
            name: name.to_string(),
            description: String::new(),
            author: String::new(),
            blocks: Vec::new(),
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
        serde_json::from_str(s).map_err(|e| e.to_string())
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
            for e in entries.flatten() {
                let p = e.path();
                let is_place = p
                    .extension()
                    .map(|x| x == "sowaplace" || x == "json")
                    .unwrap_or(false);
                if is_place {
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
