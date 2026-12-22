//! Friends list: Documents/Sowa/friends.json. Each friend has a
//! username + server address (IP:port or invite code). Presence is
//! checked by pinging that address — no central account server yet.

use crate::model::sowa_dir;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Friend {
    pub username: String,
    /// IP:port or SOWA-XXXXX-XXXXX invite code.
    pub address: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Friends {
    #[serde(default)]
    pub list: Vec<Friend>,
}

impl Friends {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
    pub fn from_json(s: &str) -> Friends {
        if s.len() > 256 * 1024 {
            return Friends::default();
        }
        let mut f: Friends = serde_json::from_str(s).unwrap_or_default();
        f.list.truncate(200);
        f.list.retain(|fr| {
            fr.username.len() <= 24
                && crate::net::resolve_address(&fr.address).is_some()
        });
        for fr in &mut f.list {
            fr.username = crate::model::sanitize_text(&fr.username, 24);
        }
        f
    }
    pub fn add(&mut self, username: &str, address: &str) {
        let username = crate::model::sanitize_text(username.trim(), 24);
        let address = address.trim().to_string();
        if username.is_empty()
            || crate::net::resolve_address(&address).is_none()
            || self.list.len() >= 200
        {
            return;
        }
        if let Some(f) = self
            .list
            .iter_mut()
            .find(|f| f.username.eq_ignore_ascii_case(&username))
        {
            f.address = address;
        } else {
            self.list.push(Friend { username, address });
        }
    }
    pub fn remove(&mut self, username: &str) {
        self.list
            .retain(|f| !f.username.eq_ignore_ascii_case(username));
    }
}

pub fn friends_path() -> PathBuf {
    sowa_dir().join("friends.json")
}

pub fn load_friends() -> Friends {
    std::fs::read_to_string(friends_path())
        .map(|s| Friends::from_json(&s))
        .unwrap_or_default()
}

pub fn save_friends(f: &Friends) -> Result<PathBuf, String> {
    std::fs::create_dir_all(sowa_dir()).map_err(|e| e.to_string())?;
    let path = friends_path();
    std::fs::write(&path, f.to_json()).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friends_round_trip_and_edit() {
        let mut f = Friends::default();
        f.add("Sohail", "192.168.1.5:7777");
        f.add("Alex", "SOWA-ABCDE-FGHJK");
        f.add("sohail", "10.0.0.2:7777"); // updates, no duplicate
        assert_eq!(f.list.len(), 2);
        assert_eq!(f.list[0].address, "10.0.0.2:7777");
        let back = Friends::from_json(&f.to_json());
        assert_eq!(back.list, f.list);
        let mut back = back;
        back.remove("ALEX");
        assert_eq!(back.list.len(), 1);
        assert_eq!(Friends::from_json("junk").list.len(), 0);
    }
}
