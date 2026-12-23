//! Sowa accounts backend (Supabase): auth, profiles, friends, presence,
//! online games, server browser. All calls are blocking HTTP - always run
//! them on background threads, never on the UI thread.
//!
//! The publishable key is public by design (Row Level Security guards the
//! data). The secret/service_role key must NEVER ship in the client.

use crate::avatar::Avatar;
use crate::model::sowa_dir;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

pub const SUPABASE_URL: &str = "https://axtcihirwcogyeffclfr.supabase.co";
pub const SUPABASE_KEY: &str = "sb_publishable_p2iEXeEdO39wGcsN_NPjOA_QUstNTFO";

/// Transport failure (airplane mode/timeout) - NOT an auth rejection.
/// Callers must never clear the stored session for this.
pub const OFFLINE_ERR: &str = "Can't reach Sowa servers - check your internet and try again.";
pub fn is_offline_error(e: &str) -> bool { e == OFFLINE_ERR }

pub fn synthetic_email(username: &str) -> String {
    format!("{}@sowa.local", username.trim().to_lowercase())
}

pub fn valid_username(u: &str) -> bool {
    let u = u.trim();
    (3..=20).contains(&u.len())
        && u.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !matches!(
            u.to_ascii_lowercase().as_str(),
            "admin" | "administrator" | "sowa" | "sowastudios" | "moderator" | "mod"
                | "support" | "official" | "system" | "root" | "roblox"
        )
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    pub user_id: String,
    pub username: String,
}

fn session_path() -> PathBuf {
    sowa_dir().join("session.json")
}

pub fn save_session(s: &Session) {
    let _ = std::fs::create_dir_all(sowa_dir());
    if let Ok(j) = serde_json::to_string_pretty(s) {
        // Atomic write (temp + rename) so Player/Studio refreshing at
        // the same time can't leave a half-written token file.
        let tmp = sowa_dir().join(format!("session.json.tmp-{}", std::process::id()));
        if std::fs::write(&tmp, &j).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
            }
            let _ = std::fs::rename(&tmp, session_path());
        }
    }
}

/// IDs interpolated into PostgREST queries must be plain UUIDs.
pub fn valid_uuid(id: &str) -> bool {
    id.len() == 36
        && id.chars().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) { c == '-' } else { c.is_ascii_hexdigit() }
        })
}

pub fn load_session() -> Option<Session> {
    let text = std::fs::read_to_string(session_path()).ok()?;
    parse_session_file(&text)
}

pub fn parse_session_file(text: &str) -> Option<Session> {
    serde_json::from_str(text).ok()
}

pub fn clear_session() {
    let _ = std::fs::remove_file(session_path());
}

// ---------- HTTP plumbing ----------

fn read_capped(resp: ureq::Response) -> String {
    use std::io::Read;
    let mut buf = Vec::new();
    // Place JSON can be a few MB; 20 MB hard cap stops OOM from a bad endpoint.
    let _ = resp.into_reader().take(20 * 1024 * 1024).read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).into_owned()
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(12))
        .build()
}

/// Returns (status, parsed json or Null). Err = network unreachable.
fn call(
    method: &str,
    path: &str,
    body: Option<Value>,
    jwt: Option<&str>,
    prefer: Option<&str>,
) -> Result<(u16, Value), String> {
    let url = format!("{SUPABASE_URL}{path}");
    let mut req = agent()
        .request(method, &url)
        .set("apikey", SUPABASE_KEY)
        .set("Content-Type", "application/json");
    if let Some(j) = jwt {
        req = req.set("Authorization", &format!("Bearer {j}"));
    }
    if let Some(p) = prefer {
        req = req.set("Prefer", p);
    }
    let result = match body {
        Some(b) => req.send_string(&b.to_string()),
        None => req.call(),
    };
    match result {
        Ok(resp) => {
            let status = resp.status();
            let text = read_capped(resp);
            Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
        }
        Err(ureq::Error::Status(status, resp)) => {
            let text = read_capped(resp);
            Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
        }
        Err(_) => Err(OFFLINE_ERR.into()),
    }
}

pub fn error_message(status: u16, v: &Value) -> String {
    let raw = v
        .get("msg")
        .or_else(|| v.get("message"))
        .or_else(|| v.get("error_description"))
        .or_else(|| v.get("error"))
        .and_then(|m| m.as_str())
        .unwrap_or("");
    let low = raw.to_lowercase();
    if low.contains("already registered") || low.contains("already exists") {
        "That username is taken - try another.".into()
    } else if low.contains("invalid login") || low.contains("invalid credentials") {
        "Wrong username or password.".into()
    } else if low.contains("password") && (low.contains("least") || low.contains("short")) {
        "Password too short - use at least 8 characters.".into()
    } else if status == 409 {
        "Already friends or request pending.".into()
    } else if status == 401 || status == 403 {
        "Session expired - log in again.".into()
    } else {
        // Never surface raw server/PostgREST detail (schema/policy leakage).
        let _ = raw;
        format!("Server error ({status}). Try again.")
    }
}

fn session_from(v: &Value, username: &str) -> Result<Session, String> {
    let access = v.get("access_token").and_then(|x| x.as_str());
    let refresh = v.get("refresh_token").and_then(|x| x.as_str());
    let uid = v
        .get("user")
        .and_then(|u| u.get("id"))
        .and_then(|x| x.as_str());
    match (access, refresh, uid) {
        (Some(a), Some(r), Some(id)) => Ok(Session {
            access_token: a.to_string(),
            refresh_token: r.to_string(),
            user_id: id.to_string(),
            username: username.to_string(),
        }),
        // Signup succeeded but no session => Confirm email is still ON.
        _ => Err(
            "Account created but no session returned - the owner must turn OFF \
             \"Confirm email\" in Supabase (Authentication → Sign In/Providers → Email)."
                .into(),
        ),
    }
}

pub fn signup(username: &str, password: &str) -> Result<Session, String> {
    let username = username.trim();
    if !valid_username(username) {
        return Err("Username must be 3-20 letters, numbers or _.".into());
    }
    if password.chars().count() < 8 {
        return Err("Password too short - use at least 8 characters.".into());
    }
    if password.chars().count() > 128 {
        return Err("Password too long - use at most 128 characters.".into());
    }
    // Masked fields hide spaces: an all-space or space-padded password
    // signs up fine then locks the user out at login. Reject at signup
    // only; login stays verbatim for accounts that already exist.
    if password.trim().is_empty() {
        return Err("Password can't be only spaces.".into());
    }
    if password != password.trim() {
        return Err("Password can't start or end with a space.".into());
    }
    let (status, v) = call(
        "POST",
        "/auth/v1/signup",
        Some(json!({
            "email": synthetic_email(username),
            "password": password,
            "data": { "username": username, "display_name": username }
        })),
        None,
        None,
    )?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    let s = session_from(&v, username)?;
    save_session(&s);
    Ok(s)
}

pub fn login(username: &str, password: &str) -> Result<Session, String> {
    if !valid_username(username) || password.is_empty() || password.chars().count() > 128 {
        return Err("Wrong username or password.".into());
    }
    let username = username.trim();
    let (status, v) = call(
        "POST",
        "/auth/v1/token?grant_type=password",
        Some(json!({ "email": synthetic_email(username), "password": password })),
        None,
        None,
    )?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    let s = session_from(&v, username)?;
    save_session(&s);
    Ok(s)
}

/// Refresh using the stored session; returns fresh session (rotated token saved).
pub fn refresh(stored: &Session) -> Result<Session, String> {
    let (status, v) = call(
        "POST",
        "/auth/v1/token?grant_type=refresh_token",
        Some(json!({ "refresh_token": stored.refresh_token })),
        None,
        None,
    )?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    let s = session_from(&v, &stored.username)?;
    save_session(&s);
    Ok(s)
}

pub fn logout(s: &Session) {
    let _ = set_presence(s, "offline", None, None, 0);
    let _ = call("POST", "/auth/v1/logout", None, Some(&s.access_token), None);
    clear_session();
}

// ---------- Profiles / avatar ----------

#[derive(Clone, Debug)]
pub struct Profile {
    pub id: String,
    pub username: String,
    pub avatar: Option<Avatar>,
}

fn parse_profile(v: &Value) -> Option<Profile> {
    Some(Profile {
        id: v.get("id")?.as_str()?.to_string(),
        username: crate::model::sanitize_text(v.get("username")?.as_str()?, 24),
        avatar: v
            .get("avatar")
            .filter(|a| !a.is_null())
            .and_then(|a| serde_json::from_value(a.clone()).ok()),
    })
}

pub fn lookup_username(s: &Session, username: &str) -> Result<Option<Profile>, String> {
    // Accounts are case-insensitively unique (synthetic email lowercases),
    // so lookup must be too. Escape ilike wildcards in the input.
    let esc = username.trim().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    let path = format!(
        "/rest/v1/profiles?username=ilike.{}&select=id,username,display_name,avatar",
        urlencode(&esc)
    );
    let (status, v) = call("GET", &path, None, Some(&s.access_token), None)?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    Ok(v.as_array()
        .and_then(|a| a.first())
        .and_then(parse_profile))
}

pub fn my_profile(s: &Session) -> Result<Option<Profile>, String> {
    let path = format!(
        "/rest/v1/profiles?id=eq.{}&select=id,username,display_name,avatar",
        s.user_id
    );
    let (status, v) = call("GET", &path, None, Some(&s.access_token), None)?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    Ok(v.as_array()
        .and_then(|a| a.first())
        .and_then(parse_profile))
}

pub fn sync_avatar(s: &Session, avatar: &Avatar) -> Result<(), String> {
    let path = format!("/rest/v1/profiles?id=eq.{}", s.user_id);
    let (status, v) = call(
        "PATCH",
        &path,
        Some(json!({ "avatar": serde_json::to_value(avatar).unwrap_or(Value::Null) })),
        Some(&s.access_token),
        None,
    )?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    Ok(())
}

// ---------- Friends + presence ----------

#[derive(Clone, Debug)]
pub struct FriendInfo {
    pub id: String,
    pub username: String,
    pub avatar: Option<Avatar>,
    pub status: String, // online / in_game / offline / unknown
    pub game_name: Option<String>,
    pub server_address: Option<String>,
    pub player_count: i64,
    pub fresh: bool,
}

#[derive(Clone, Debug, Default)]
pub struct FriendsData {
    pub friends: Vec<FriendInfo>,
    pub incoming: Vec<Profile>, // pending requests to me
    pub outgoing: Vec<String>,  // usernames I requested
}

/// "2026-12-22T18:07:11.746648+00:00" -> unix seconds (approx, UTC).
pub fn parse_rfc3339_unix(s: &str) -> Option<i64> {
    let (date, rest) = s.split_once('T')?;
    let mut d = date.split('-');
    let (y, mo, da): (i64, i64, i64) = (
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
    );
    let time = rest.trim_end_matches('Z').split('+').next()?;
    let mut t = time.split(':');
    let (h, mi): (i64, i64) = (t.next()?.parse().ok()?, t.next()?.parse().ok()?);
    let sec: f64 = t.next().unwrap_or("0").parse().ok()?;
    // days since epoch (Howard Hinnant's algorithm)
    let y_adj = if mo <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + da - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + h * 3600 + mi * 60 + sec as i64)
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn is_fresh(updated_at: &str, now: i64) -> bool {
    parse_rfc3339_unix(updated_at)
        .map(|t| now - t < 60 && now - t > -120)
        .unwrap_or(false)
}

pub fn fetch_friends(s: &Session) -> Result<FriendsData, String> {
    let path = format!(
        "/rest/v1/friendships?or=(requester.eq.{0},addressee.eq.{0})&select=requester,addressee,status&limit=500",
        s.user_id
    );
    let (status, v) = call("GET", &path, None, Some(&s.access_token), None)?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    let rows = v.as_array().cloned().unwrap_or_default();
    let mut friend_ids: Vec<String> = Vec::new();
    let mut incoming_ids: Vec<String> = Vec::new();
    let mut outgoing_ids: Vec<String> = Vec::new();
    for r in &rows {
        let req = r.get("requester").and_then(|x| x.as_str()).unwrap_or("");
        let addr = r.get("addressee").and_then(|x| x.as_str()).unwrap_or("");
        let st = r.get("status").and_then(|x| x.as_str()).unwrap_or("");
        match st {
            "accepted" => friend_ids.push(if req == s.user_id { addr } else { req }.into()),
            "pending" if addr == s.user_id => incoming_ids.push(req.into()),
            "pending" => outgoing_ids.push(addr.into()),
            _ => {}
        }
    }
    let all_ids: Vec<&String> = friend_ids
        .iter()
        .chain(incoming_ids.iter())
        .chain(outgoing_ids.iter())
        .collect();
    let mut profiles: std::collections::HashMap<String, Profile> = Default::default();
    if !all_ids.is_empty() {
        let list = all_ids
            .iter()
            .map(|i| i.as_str())
            .collect::<Vec<_>>()
            .join(",");
        let path = format!("/rest/v1/profiles?id=in.({list})&select=id,username,avatar");
        let (status, v) = call("GET", &path, None, Some(&s.access_token), None)?;
        if status < 300 {
            if let Some(arr) = v.as_array() {
                for p in arr.iter().filter_map(parse_profile) {
                    profiles.insert(p.id.clone(), p);
                }
            }
        }
    }
    // Presence for accepted friends
    let mut presence: std::collections::HashMap<String, Value> = Default::default();
    if !friend_ids.is_empty() {
        let path = format!(
            "/rest/v1/presence?user_id=in.({})&select=user_id,status,game_name,server_address,player_count,updated_at",
            friend_ids.join(",")
        );
        let (status, v) = call("GET", &path, None, Some(&s.access_token), None)?;
        if status < 300 {
            if let Some(arr) = v.as_array() {
                for row in arr {
                    if let Some(id) = row.get("user_id").and_then(|x| x.as_str()) {
                        presence.insert(id.to_string(), row.clone());
                    }
                }
            }
        }
    }
    let now = now_unix();
    let mut data = FriendsData::default();
    for id in &friend_ids {
        let prof = profiles.get(id);
        let pres = presence.get(id);
        data.friends.push(FriendInfo {
            id: id.clone(),
            username: prof.map(|p| p.username.clone()).unwrap_or_else(|| "?".into()),
            avatar: prof.and_then(|p| p.avatar),
            status: pres
                .and_then(|p| p.get("status"))
                .and_then(|x| x.as_str())
                .unwrap_or("offline")
                .to_string(),
            game_name: pres
                .and_then(|p| p.get("game_name"))
                .and_then(|x| x.as_str())
                .map(|x| crate::model::sanitize_text(x, 64)),
            server_address: pres
                .and_then(|p| p.get("server_address"))
                .and_then(|x| x.as_str())
                .map(|x| x.to_string()),
            player_count: pres
                .and_then(|p| p.get("player_count"))
                .and_then(|x| x.as_i64())
                .unwrap_or(0),
            fresh: pres
                .and_then(|p| p.get("updated_at"))
                .and_then(|x| x.as_str())
                .map(|t| is_fresh(t, now))
                .unwrap_or(false),
        });
    }
    data.friends.sort_by(|a, b| a.username.cmp(&b.username));
    for id in &incoming_ids {
        if let Some(p) = profiles.get(id) {
            data.incoming.push(p.clone());
        }
    }
    for id in &outgoing_ids {
        if let Some(p) = profiles.get(id) {
            data.outgoing.push(p.username.clone());
        }
    }
    Ok(data)
}

pub fn send_friend_request(s: &Session, username: &str) -> Result<String, String> {
    let target = lookup_username(s, username)?
        .ok_or_else(|| format!("No player named '{}'.", username.trim()))?;
    if target.id == s.user_id {
        return Err("That's you!".into());
    }
    let (status, v) = call(
        "POST",
        "/rest/v1/friendships",
        Some(json!({ "requester": s.user_id, "addressee": target.id, "status": "pending" })),
        Some(&s.access_token),
        Some("return=representation"),
    )?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    Ok(format!("Friend request sent to {}!", target.username))
}

pub fn respond_friend_request(s: &Session, requester_id: &str, accept: bool) -> Result<(), String> {
    let path = format!(
        "/rest/v1/friendships?requester=eq.{requester_id}&addressee=eq.{}",
        s.user_id
    );
    let (status, v) = if accept {
        call(
            "PATCH",
            &path,
            Some(json!({ "status": "accepted" })),
            Some(&s.access_token),
            Some("return=representation"),
        )?
    } else {
        call("DELETE", &path, None, Some(&s.access_token), None)?
    };
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    Ok(())
}

pub fn remove_friend(s: &Session, other_id: &str) -> Result<(), String> {
    // Try both directions; RLS allows unfriend from either side.
    for (a, b) in [(&s.user_id, &other_id.to_string()), (&other_id.to_string(), &s.user_id)] {
        let path = format!("/rest/v1/friendships?requester=eq.{a}&addressee=eq.{b}");
        let _ = call("DELETE", &path, None, Some(&s.access_token), None);
    }
    Ok(())
}

pub fn set_presence(
    s: &Session,
    status: &str,
    game_name: Option<&str>,
    server_address: Option<&str>,
    player_count: i64,
) -> Result<(), String> {
    let (code, v) = call(
        "POST",
        "/rest/v1/presence?on_conflict=user_id",
        Some(json!({
            "user_id": s.user_id,
            "status": status,
            "game_name": game_name,
            "server_address": server_address,
            "player_count": player_count
        })),
        Some(&s.access_token),
        Some("resolution=merge-duplicates"),
    )?;
    if code >= 300 {
        return Err(error_message(code, &v));
    }
    Ok(())
}

// ---------- Online games ----------

#[derive(Clone, Debug)]
pub struct OnlineGame {
    pub id: String,
    pub name: String,
    pub description: String,
    pub plays: i64,
    pub creator: String,
}

pub fn fetch_online_games(s: &Session) -> Result<Vec<OnlineGame>, String> {
    let (status, v) = call(
        "GET",
        "/rest/v1/games?select=id,name,description,plays,profiles!games_owner_fkey(username)&order=plays.desc,created_at.desc&limit=50",
        None,
        Some(&s.access_token),
        None,
    )?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    Ok(v.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|g| {
                    Some(OnlineGame {
                        id: g.get("id")?.as_str()?.to_string(),
                        name: crate::model::sanitize_text(g.get("name")?.as_str()?, 64),
                        description: crate::model::sanitize_text(
                            g.get("description").and_then(|x| x.as_str()).unwrap_or(""),
                            256,
                        ),
                        plays: g.get("plays").and_then(|x| x.as_i64()).unwrap_or(0),
                        creator: g
                            .get("profiles")
                            .and_then(|p| p.get("username"))
                            .and_then(|x| x.as_str())
                            .map(|x| crate::model::sanitize_text(x, 24))
                            .unwrap_or_else(|| "?".to_string()),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Download place JSON for an online game; also counts the play.
pub fn download_game(s: &Session, game_id: &str) -> Result<String, String> {
    if !valid_uuid(game_id) {
        return Err("Bad game id.".into());
    }
    let path = format!("/rest/v1/games?id=eq.{game_id}&select=id,name,place_json");
    let (status, v) = call("GET", &path, None, Some(&s.access_token), None)?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    let row = v
        .as_array()
        .and_then(|a| a.first())
        .ok_or("Game not found (deleted?).")?;
    let place = row
        .get("place_json")
        .filter(|p| !p.is_null())
        .ok_or("Game has no place data.")?;
    let text = place.to_string();
    if text.len() > crate::model::MAX_PLACE_JSON_BYTES {
        return Err("That game is too big to load.".into());
    }
    // Count the play only for a game that can actually load.
    let _ = call(
        "POST",
        "/rest/v1/rpc/increment_game_plays",
        Some(json!({ "p_game_id": game_id })),
        Some(&s.access_token),
        None,
    );
    Ok(text)
}

pub fn publish_game_online(
    s: &Session,
    name: &str,
    description: &str,
    place_json: &str,
) -> Result<String, String> {
    if place_json.len() > crate::model::MAX_PLACE_JSON_BYTES {
        return Err("Game is too big to publish (over 16 MB).".into());
    }
    let name = crate::model::sanitize_text(name, 48);
    let description = crate::model::sanitize_text(description, 256);
    if name.trim().is_empty() {
        return Err("Give your game a name first.".into());
    }
    // Re-validate/sanitize the place itself before it reaches others.
    let mut parsed = crate::model::Place::from_json(place_json)?;
    parsed.name = name.clone();
    parsed.description = description.clone();
    let place: Value = serde_json::from_str(&parsed.to_json()).unwrap_or(Value::Null);
    // Idempotent publish: deterministic row id from owner+name, upserted.
    // A retry after a lost response updates the same row instead of
    // creating a duplicate game; republishing the same name updates it.
    let game_id = publish_row_id(&s.user_id, &name);
    let (status, v) = call(
        "POST",
        "/rest/v1/games?on_conflict=id",
        Some(json!({
            "id": game_id,
            "owner": s.user_id,
            "name": name,
            "description": description,
            "place_json": place
        })),
        Some(&s.access_token),
        Some("resolution=merge-duplicates,return=representation"),
    )?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    Ok(v.as_array()
        .and_then(|a| a.first())
        .and_then(|g| g.get("id"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string())
}

// ---------- Server browser ----------

#[derive(Clone, Debug)]
pub struct LiveServer {
    pub id: String,
    pub address: String,
    pub player_count: i64,
    pub max_players: i64,
    pub game_name: String,
    pub host_name: String,
}

pub fn fetch_servers(s: &Session) -> Result<Vec<LiveServer>, String> {
    let (status, v) = call(
        "GET",
        "/rest/v1/servers_live?select=id,address,player_count,max_players,games(name),profiles!servers_host_fkey(username)&order=player_count.desc&limit=100",
        None,
        Some(&s.access_token),
        None,
    )?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    Ok(v.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|r| {
                    Some(LiveServer {
                        id: r.get("id")?.as_str()?.to_string(),
                        address: {
                            let a = r.get("address")?.as_str()?;
                            // Only plain IP:port may be connected to.
                            if a.parse::<std::net::SocketAddr>().is_err() { return None; }
                            a.to_string()
                        },
                        player_count: r.get("player_count").and_then(|x| x.as_i64()).unwrap_or(0).clamp(0, 50),
                        max_players: r.get("max_players").and_then(|x| x.as_i64()).unwrap_or(50),
                        game_name: r
                            .get("games")
                            .and_then(|g| g.get("name"))
                            .and_then(|x| x.as_str())
                            .map(|x| crate::model::sanitize_text(x, 64))
                            .unwrap_or_else(|| "Sowa game".to_string()),
                        host_name: r
                            .get("profiles")
                            .and_then(|p| p.get("username"))
                            .and_then(|x| x.as_str())
                            .map(|x| crate::model::sanitize_text(x, 24))
                            .unwrap_or_else(|| "?".to_string()),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

pub fn register_server(
    s: &Session,
    game_id: Option<&str>,
    address: &str,
    player_count: i64,
) -> Result<String, String> {
    if address.parse::<std::net::SocketAddr>().is_err() {
        return Err("Bad server address.".into());
    }
    let player_count = player_count.clamp(0, 50);
    let (status, v) = call(
        "POST",
        "/rest/v1/servers",
        Some(json!({
            "host": s.user_id,
            "game_id": game_id,
            "address": address,
            "player_count": player_count,
            "max_players": 50
        })),
        Some(&s.access_token),
        Some("return=representation"),
    )?;
    if status >= 300 {
        return Err(error_message(status, &v));
    }
    Ok(v.as_array()
        .and_then(|a| a.first())
        .and_then(|r| r.get("id"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string())
}

pub fn heartbeat_server(s: &Session, server_id: &str, player_count: i64) {
    if !valid_uuid(server_id) { return; }
    let player_count = player_count.clamp(0, 50);
    let path = format!("/rest/v1/servers?id=eq.{server_id}");
    let _ = call(
        "PATCH",
        &path,
        Some(json!({ "player_count": player_count })),
        Some(&s.access_token),
        None,
    );
}

pub fn unregister_server(s: &Session, server_id: &str) {
    if !valid_uuid(server_id) { return; }
    let path = format!("/rest/v1/servers?id=eq.{server_id}");
    let _ = call("DELETE", &path, None, Some(&s.access_token), None);
}

/// Stable UUID-shaped id for (owner, game name): FNV-1a 128-bit-ish
/// (two 64-bit lanes). Same owner republishing the same name = same row.
pub fn publish_row_id(owner: &str, name: &str) -> String {
    fn lane(seed: u64, bytes: &[u8]) -> u64 {
        let mut h = seed;
        for b in bytes {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }
    let key = format!("{owner}\u{1}{}", name.trim().to_lowercase());
    let a = lane(0xcbf29ce484222325, key.as_bytes());
    let b = lane(0x84222325cbf29ce4, key.as_bytes());
    format!(
        "{:08x}-{:04x}-4{:03x}-a{:03x}-{:012x}",
        (a >> 32) as u32, (a >> 16) as u16, (a & 0xfff) as u16,
        (b >> 48) as u16 & 0xfff, b & 0xffffffffffff
    )
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_and_username_rules() {
        assert_eq!(synthetic_email("Sohail"), "sohail@sowa.local");
        assert_eq!(synthetic_email("  Player_1 "), "player_1@sowa.local");
        assert!(valid_username("abc"));
        assert!(valid_username("Sowa_Test99"));
        assert!(!valid_username("ab"));
        assert!(!valid_username("has space"));
        assert!(!valid_username("bad-name!"));
        assert!(!valid_username(&"x".repeat(21)));
    }

    #[test]
    fn session_round_trip() {
        let s = Session {
            access_token: "a".into(),
            refresh_token: "r".into(),
            user_id: "uuid-1".into(),
            username: "Sohail".into(),
        };
        let j = serde_json::to_string(&s).unwrap();
        let back = parse_session_file(&j).unwrap();
        assert_eq!(back.refresh_token, "r");
        assert_eq!(back.username, "Sohail");
        assert!(parse_session_file("not json").is_none());
    }

    #[test]
    fn session_from_signup_and_confirm_email_detection() {
        let ok = json!({"access_token":"a","refresh_token":"r","user":{"id":"u1"}});
        assert_eq!(session_from(&ok, "Sohail").unwrap().user_id, "u1");
        // Confirm-email-ON shape: user only, no tokens.
        let no_session = json!({"id":"u1","email":"sohail@sowa.local"});
        let err = session_from(&no_session, "Sohail").unwrap_err();
        assert!(err.contains("Confirm email"), "{err}");
    }

    #[test]
    fn error_mapping() {
        assert!(error_message(400, &json!({"msg":"User already registered"})).contains("taken"));
        assert!(error_message(400, &json!({"error_description":"Invalid login credentials"})).contains("Wrong"));
        assert!(error_message(409, &json!({})).contains("Already friends"));
    }

    #[test]
    fn adversarial_inputs() {
        // emoji / RTL / blank usernames rejected with no network call
        assert!(!valid_username(""));
        assert!(!valid_username("   "));
        assert!(!valid_username("😀😀😀"));
        assert!(!valid_username("abc😀"));
        assert!(!valid_username("مرحبا"));
        // space passwords rejected at signup (before network)
        assert!(signup("valid_name", "        ").unwrap_err().contains("only spaces"));
        assert!(signup("valid_name", " hunter22").unwrap_err().contains("start or end"));
        assert!(signup("valid_name", "hunter22 ").unwrap_err().contains("start or end"));
        assert!(signup("valid_name", "short").unwrap_err().contains("too short"));
        // offline marker round-trip
        assert!(is_offline_error(OFFLINE_ERR));
        assert!(!is_offline_error("Wrong username or password."));
    }

    #[test]
    fn publish_id_is_stable_and_valid() {
        let id = publish_row_id("user-1", "My Game");
        assert_eq!(id, publish_row_id("user-1", "my game"));
        assert_ne!(id, publish_row_id("user-1", "Other"));
        assert_ne!(id, publish_row_id("user-2", "My Game"));
        assert!(valid_uuid(&id), "{id}");
    }

    #[test]
    fn freshness_parsing() {
        // 2026-12-22T18:07:11Z
        let t = parse_rfc3339_unix("2026-12-22T18:07:11.746648+00:00").unwrap();
        assert_eq!(t, 1797962831);
        assert!(is_fresh("2026-12-22T18:07:11+00:00", t + 30));
        assert!(!is_fresh("2026-12-22T18:07:11+00:00", t + 300));
        assert!(parse_rfc3339_unix("garbage").is_none());
    }
}

// ---------- Sowas currency (needs currency.sql migration; graceful 404) ----------

#[derive(Clone, Debug, Default)]
pub struct ServerWallet {
    pub balance: i64,
    pub owned: Vec<String>,
    pub equipped_trail: Option<String>,
}

fn wallet_from(v: &Value) -> Option<ServerWallet> {
    Some(ServerWallet {
        balance: v.get("balance")?.as_i64()?,
        owned: v
            .get("owned")
            .and_then(|o| o.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default(),
        equipped_trail: v
            .get("equipped_trail")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string()),
    })
}

fn rpc_wallet(s: &Session, name: &str, body: Value) -> Result<ServerWallet, String> {
    let (status, v) = call(
        "POST",
        &format!("/rest/v1/rpc/{name}"),
        Some(body),
        Some(&s.access_token),
        None,
    )?;
    if status == 404 {
        return Err("currency_not_installed".into());
    }
    if !(200..300).contains(&status) {
        return Err(error_message(status, &v));
    }
    wallet_from(&v).ok_or_else(|| "Bad wallet response.".into())
}

pub fn fetch_wallet(s: &Session) -> Result<ServerWallet, String> {
    rpc_wallet(s, "get_wallet", json!({}))
}
pub fn claim_daily(s: &Session) -> Result<ServerWallet, String> {
    rpc_wallet(s, "claim_daily", json!({}))
}
pub fn buy_item(s: &Session, item_id: &str) -> Result<ServerWallet, String> {
    rpc_wallet(s, "buy_item", json!({ "p_item_id": item_id }))
}
pub fn equip_trail(s: &Session, item_id: Option<&str>) -> Result<ServerWallet, String> {
    rpc_wallet(s, "equip_trail", json!({ "p_item_id": item_id }))
}
/// Server-validated earn (daily/play/win/publish kinds, rate-limited in SQL).
pub fn earn_sowas(s: &Session, kind: &str) -> Result<ServerWallet, String> {
    rpc_wallet(s, "earn_sowas", json!({ "p_kind": kind }))
}
