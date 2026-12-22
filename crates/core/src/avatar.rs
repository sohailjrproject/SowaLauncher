//! Avatar customization: colors + hat style, saved as
//! Documents/Sowa/avatar.json. Missing/partial files fall back to defaults.

use crate::model::sowa_dir;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum HatStyle {
    #[default]
    Cap,
    None,
    Crown,
    Party,
}

impl HatStyle {
    pub const ALL: [HatStyle; 4] = [HatStyle::Cap, HatStyle::None, HatStyle::Crown, HatStyle::Party];
    pub fn label(self) -> &'static str {
        match self {
            HatStyle::Cap => "Cap",
            HatStyle::None => "No hat",
            HatStyle::Crown => "Crown",
            HatStyle::Party => "Party hat",
        }
    }
}

fn d_skin() -> [u8; 3] {
    [245, 205, 150]
}
fn d_shirt() -> [u8; 3] {
    [249, 115, 22]
}
fn d_pants() -> [u8; 3] {
    [37, 99, 235]
}
fn d_hat() -> [u8; 3] {
    [22, 163, 74]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Avatar {
    #[serde(default = "d_skin")]
    pub skin: [u8; 3],
    #[serde(default = "d_shirt")]
    pub shirt: [u8; 3],
    #[serde(default = "d_pants")]
    pub pants: [u8; 3],
    #[serde(default = "d_hat")]
    pub hat_color: [u8; 3],
    #[serde(default)]
    pub hat: HatStyle,
}

impl Default for Avatar {
    fn default() -> Self {
        Avatar {
            skin: d_skin(),
            shirt: d_shirt(),
            pants: d_pants(),
            hat_color: d_hat(),
            hat: HatStyle::Cap,
        }
    }
}

impl Avatar {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
    /// Parse avatar JSON; anything invalid/missing becomes defaults.
    pub fn from_json(s: &str) -> Avatar {
        serde_json::from_str(s).unwrap_or_default()
    }
}

pub fn avatar_path() -> PathBuf {
    sowa_dir().join("avatar.json")
}

pub fn load_avatar() -> Avatar {
    std::fs::read_to_string(avatar_path())
        .map(|s| Avatar::from_json(&s))
        .unwrap_or_default()
}

pub fn save_avatar(a: &Avatar) -> Result<PathBuf, String> {
    let dir = sowa_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = avatar_path();
    std::fs::write(&path, a.to_json()).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_round_trip() {
        let a = Avatar {
            skin: [160, 110, 70],
            shirt: [20, 20, 30],
            pants: [240, 240, 240],
            hat_color: [250, 204, 21],
            hat: HatStyle::Crown,
        };
        assert_eq!(Avatar::from_json(&a.to_json()), a);
    }

    #[test]
    fn avatar_partial_and_bad_json_default() {
        let a = Avatar::from_json(r#"{"shirt":[1,2,3]}"#);
        assert_eq!(a.shirt, [1, 2, 3]);
        assert_eq!(a.skin, Avatar::default().skin);
        assert_eq!(a.hat, HatStyle::Cap);
        assert_eq!(Avatar::from_json("not json"), Avatar::default());
        assert_eq!(Avatar::from_json("{}"), Avatar::default());
    }
}
