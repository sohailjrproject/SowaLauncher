//! Multiplayer: newline-delimited JSON over TCP, std networking only.
//!
//! Host runs a server thread (max 50 players); joiners connect with
//! IP:port, receive the host's place, then exchange state snapshots
//! (~20 Hz) and chat. Coins/enemies/checkpoints stay per-player local
//! for now; positions, avatars, names and chat are shared.

use crate::avatar::Avatar;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const PROTOCOL_VERSION: u32 = 1;
pub const DEFAULT_PORT: u16 = 7777;
pub const MAX_PLAYERS: usize = 50;
/// Wire limits: a peer that never sends '\n' must not grow our memory.
pub const MAX_LINE_BYTES: usize = 64 * 1024; // hello/state/chat/snapshot
pub const MAX_WELCOME_BYTES: usize = 20 * 1024 * 1024; // place JSON
const MAX_PENDING: usize = 64; // half-open connections before Hello

/// Read one newline-delimited message with a hard byte cap.
/// Returns None on EOF, error, or an over-limit line (disconnect).
fn read_line_capped(reader: &mut BufReader<TcpStream>, cap: usize) -> Option<String> {
    let mut buf = Vec::new();
    let mut limited = reader.by_ref().take((cap + 1) as u64);
    // read_until via BufRead on the Take adapter
    match limited.read_until(b'\n', &mut buf) {
        Ok(0) | Err(_) => None,
        Ok(_) => {
            if buf.len() > cap || !buf.ends_with(b"\n") {
                return None; // over limit or truncated: drop the peer
            }
            String::from_utf8(buf).ok()
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Simple per-connection rate limiter (messages per window).
struct RateLimit {
    window_start: Instant,
    count: u32,
    max: u32,
    window: Duration,
}
impl RateLimit {
    fn new(max: u32, window: Duration) -> Self {
        RateLimit { window_start: Instant::now(), count: 0, max, window }
    }
    fn allow(&mut self) -> bool {
        if self.window_start.elapsed() >= self.window {
            self.window_start = Instant::now();
            self.count = 0;
        }
        self.count += 1;
        self.count <= self.max
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemotePlayer {
    pub id: u32,
    pub username: String,
    pub avatar: Avatar,
    pub pos: [f32; 3],
    pub yaw: f32,
    pub walk_phase: f32,
    pub on_ground: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Msg {
    Hello {
        proto: u32,
        username: String,
        avatar: Avatar,
    },
    Welcome {
        id: u32,
        place_json: String,
        players: Vec<RemotePlayer>,
    },
    State {
        pos: [f32; 3],
        yaw: f32,
        walk_phase: f32,
        on_ground: bool,
    },
    Snapshot {
        players: Vec<RemotePlayer>,
    },
    Chat {
        from: String,
        text: String,
    },
    Notice {
        text: String,
    },
    Error {
        text: String,
    },
    StatusQuery,
    StatusReply {
        game: String,
        players: usize,
        max: usize,
        host: String,
    },
}

/// Invite code: SOWA-XXXX-XXXX encoding IPv4:port (base32-ish).
const B32: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
pub fn invite_code(addr: &str) -> Option<String> {
    let sa: std::net::SocketAddr = addr.parse().ok()?;
    let ip = match sa.ip() {
        std::net::IpAddr::V4(v4) => v4.octets(),
        _ => return None,
    };
    let mut bytes = [0u8; 6];
    bytes[..4].copy_from_slice(&ip);
    bytes[4..].copy_from_slice(&sa.port().to_be_bytes());
    // 48 bits -> 10 base32 chars (50 bits, top 2 zero)
    let mut val: u64 = 0;
    for b in bytes {
        val = (val << 8) | b as u64;
    }
    let mut chars = ['A'; 10];
    for i in (0..10).rev() {
        chars[i] = B32[(val & 31) as usize] as char;
        val >>= 5;
    }
    let s: String = chars.iter().collect();
    Some(format!("SOWA-{}-{}", &s[..5], &s[5..]))
}

pub fn decode_invite(code: &str) -> Option<String> {
    let cleaned: String = code
        .trim()
        .to_ascii_uppercase()
        .trim_start_matches("SOWA-")
        .chars()
        .filter(|c| *c != '-')
        .collect();
    if cleaned.len() != 10 {
        return None;
    }
    let mut val: u64 = 0;
    for c in cleaned.chars() {
        let idx = B32.iter().position(|b| *b as char == c)?;
        val = (val << 5) | idx as u64;
    }
    let bytes = val.to_be_bytes();
    let ip = std::net::Ipv4Addr::new(bytes[2], bytes[3], bytes[4], bytes[5]);
    let port = u16::from_be_bytes([bytes[6], bytes[7]]);
    Some(format!("{ip}:{port}"))
}

/// Accept either an invite code or a raw IP:port.
pub fn resolve_address(input: &str) -> Option<String> {
    let t = input.trim();
    if t.to_ascii_uppercase().starts_with("SOWA-") {
        decode_invite(t)
    } else if t.parse::<std::net::SocketAddr>().is_ok() {
        Some(t.to_string())
    } else {
        None
    }
}

/// Ask a server who's online without joining. Blocking with timeout;
/// call from a background thread.
pub fn query_status(addr: &str) -> Option<(String, usize, usize, String)> {
    let sa: std::net::SocketAddr = addr.parse().ok()?;
    let mut stream =
        TcpStream::connect_timeout(&sa, Duration::from_secs(3)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    stream.write_all(encode(&Msg::StatusQuery).as_bytes()).ok()?;
    let mut reader = BufReader::new(stream);
    let line = read_line_capped(&mut reader, MAX_LINE_BYTES)?;
    match decode(&line) {
        Some(Msg::StatusReply {
            game,
            players,
            max,
            host,
        }) => Some((
            // Any LAN server can answer: cap strings before per-frame draw.
            crate::model::sanitize_text(&game, 64),
            players.min(50),
            max.min(50),
            crate::model::sanitize_text(&host, 24),
        )),
        _ => None,
    }
}

pub fn encode(msg: &Msg) -> String {
    let mut s = serde_json::to_string(msg).unwrap_or_default();
    s.push('\n');
    s
}

pub fn decode(line: &str) -> Option<Msg> {
    serde_json::from_str(line.trim()).ok()
}

/// Server-side sanity: clamp position into world bounds and limit how far
/// a player can move in one update (anti-teleport/speed-hack lite).
pub fn validate_pos(old: [f32; 3], new: [f32; 3]) -> [f32; 3] {
    let mut p = new;
    if !p.iter().all(|v| v.is_finite()) {
        return old;
    }
    let d = [p[0] - old[0], p[1] - old[1], p[2] - old[2]];
    let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    // 20 Hz updates; legit max ~ speed-pad + bounce + teleporter.
    // Teleporters jump far, so allow big jumps but cap absurd ones.
    let max_step = 80.0;
    if dist > max_step {
        let f = max_step / dist;
        p = [old[0] + d[0] * f, old[1] + d[1] * f, old[2] + d[2] * f];
    }
    [
        p[0].clamp(-500.0, 500.0),
        p[1].clamp(-50.0, 250.0),
        p[2].clamp(-500.0, 500.0),
    ]
}

/// Time-aware movement cap: ~40 studs/s sustained (speed pad/bounce),
/// plus one 80-stud allowance for teleporters per half second.
pub fn validate_pos_timed(old: [f32; 3], new: [f32; 3], elapsed_secs: f32) -> [f32; 3] {
    if !new.iter().all(|v| v.is_finite()) {
        return old;
    }
    let elapsed = if elapsed_secs.is_finite() { elapsed_secs.clamp(0.0, 1.0) } else { 0.0 };
    let max_step = (40.0 * elapsed + 4.0).min(80.0);
    let d = [new[0] - old[0], new[1] - old[1], new[2] - old[2]];
    let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let mut p = new;
    if dist > max_step && dist > 0.0 {
        let f = max_step / dist;
        p = [old[0] + d[0] * f, old[1] + d[1] * f, old[2] + d[2] * f];
    }
    [
        p[0].clamp(-500.0, 500.0),
        p[1].clamp(-50.0, 250.0),
        p[2].clamp(-500.0, 500.0),
    ]
}

struct ServerState {
    players: HashMap<u32, RemotePlayer>,
    writers: HashMap<u32, TcpStream>,
    next_id: u32,
}

fn broadcast(state: &Arc<Mutex<ServerState>>, msg: &Msg, except: Option<u32>) {
    let line = encode(msg);
    let mut st = lock(&state);
    let mut dead = Vec::new();
    for (id, w) in st.writers.iter_mut() {
        if Some(*id) == except {
            continue;
        }
        if w.write_all(line.as_bytes()).is_err() {
            dead.push(*id);
        }
    }
    for id in dead {
        st.writers.remove(&id);
        if let Some(p) = st.players.remove(&id) {
            drop(st);
            broadcast(
                state,
                &Msg::Notice {
                    text: format!("{} left the game", p.username),
                },
                None,
            );
            return;
        }
    }
}

/// Start a server on `addr` (e.g. "0.0.0.0:7777" or "127.0.0.1:0").
/// Returns the actual bound address. Runs in background threads.
pub fn start_server(addr: &str, place_json: String, host_name: String, game_name: String) -> Result<std::net::SocketAddr, String> {
    let place_json: Arc<str> = Arc::from(place_json.as_str());
    let pending = Arc::new(AtomicUsize::new(0));
    let listener = TcpListener::bind(addr).map_err(|e| e.to_string())?;
    let bound = listener.local_addr().map_err(|e| e.to_string())?;
    let state = Arc::new(Mutex::new(ServerState {
        players: HashMap::new(),
        writers: HashMap::new(),
        next_id: 1,
    }));
    std::thread::spawn(move || {
        // Snapshot broadcaster ~20 Hz.
        {
            let state = Arc::clone(&state);
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(50));
                let players: Vec<RemotePlayer> = {
                    let st = lock(&state);
                    st.players.values().cloned().collect()
                };
                if !players.is_empty() {
                    broadcast(&state, &Msg::Snapshot { players }, None);
                }
            });
        }
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            if pending.fetch_add(1, Ordering::SeqCst) >= MAX_PENDING {
                pending.fetch_sub(1, Ordering::SeqCst);
                continue; // drop: too many half-open connections
            }
            let state = Arc::clone(&state);
            let place_json = Arc::clone(&place_json);
            let host_name = host_name.clone();
            let game_name = game_name.clone();
            let pending = Arc::clone(&pending);
            std::thread::spawn(move || {
                handle_client(stream, state, &place_json, host_name, game_name);
                pending.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    Ok(bound)
}

fn handle_client(stream: TcpStream, state: Arc<Mutex<ServerState>>, place_json: &str, host_name: String, game_name: String) {
    let _ = stream.set_nodelay(true);
    // Handshake must complete quickly; writes must not stall broadcast.
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let Ok(read_half) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(read_half);
    // First message must be Hello (or StatusQuery), size-capped.
    let Some(line) = read_line_capped(&mut reader, MAX_LINE_BYTES) else {
        return;
    };
    if matches!(decode(&line), Some(Msg::StatusQuery)) {
        let players = lock(&state).players.len();
        let mut w = stream;
        let _ = w.write_all(
            encode(&Msg::StatusReply {
                game: game_name,
                players,
                max: MAX_PLAYERS,
                host: host_name,
            })
            .as_bytes(),
        );
        return;
    }
    let (username, avatar) = match decode(&line) {
        Some(Msg::Hello {
            proto,
            username,
            avatar,
        }) => {
            if proto != PROTOCOL_VERSION {
                let mut w = stream;
                let _ = w.write_all(
                    encode(&Msg::Error {
                        text: format!(
                            "Version mismatch: server protocol {PROTOCOL_VERSION}, you sent {proto}. Update Sowa!"
                        ),
                    })
                    .as_bytes(),
                );
                return;
            }
            let name = crate::model::sanitize_text(username.trim(), 24);
            (
                if name.trim().is_empty() {
                    "Player".to_string()
                } else {
                    name
                },
                avatar,
            )
        }
        _ => return,
    };
    let id;
    let username = {
        let mut st = lock(&state);
        if st.players.len() >= MAX_PLAYERS {
            drop(st);
            let mut w = stream;
            let _ = w.write_all(
                encode(&Msg::Error {
                    text: "Server is full (50 players).".into(),
                })
                .as_bytes(),
            );
            return;
        }
        id = st.next_id;
        st.next_id = st.next_id.wrapping_add(1).max(1);
        // No impersonation/duplicates: suffix taken names.
        let mut username = username;
        if st.players.values().any(|p| p.username.eq_ignore_ascii_case(&username)) {
            let mut n = 2;
            while st.players.values().any(|p| p.username.eq_ignore_ascii_case(&format!("{username} ({n})"))) {
                n += 1;
            }
            username = format!("{username} ({n})");
        }
        st.players.insert(
            id,
            RemotePlayer {
                id,
                username: username.clone(),
                avatar,
                pos: [0.0, 3.0, 0.0],
                yaw: 0.0,
                walk_phase: 0.0,
                on_ground: false,
            },
        );
        if let Ok(w) = stream.try_clone() {
            st.writers.insert(id, w);
        }
        let players: Vec<RemotePlayer> = st.players.values().cloned().collect();
        drop(st);
        let mut w = &stream;
        let _ = w.write_all(
            encode(&Msg::Welcome {
                id,
                place_json: place_json.to_string(),
                players,
            })
            .as_bytes(),
        );
        username
    };
    broadcast(
        &state,
        &Msg::Notice {
            text: format!("{username} joined the game"),
        },
        Some(id),
    );
    // Read loop: State + Chat, size-capped and rate-limited.
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let mut state_limit = RateLimit::new(60, Duration::from_secs(1));
    let mut chat_limit = RateLimit::new(5, Duration::from_secs(5));
    let mut last_pos_at = Instant::now().checked_sub(Duration::from_millis(500)).unwrap_or_else(Instant::now);
    loop {
        let Some(line) = read_line_capped(&mut reader, MAX_LINE_BYTES) else { break };
        match decode(&line) {
            Some(Msg::State { pos, yaw, walk_phase, on_ground }) => {
                if state_limit.allow() {
                    let elapsed = last_pos_at.elapsed().as_secs_f32();
                    last_pos_at = Instant::now();
                    let mut st = lock(&state);
                    if let Some(p) = st.players.get_mut(&id) {
                        p.pos = validate_pos_timed(p.pos, pos, elapsed);
                        p.yaw = if yaw.is_finite() { yaw.rem_euclid(std::f32::consts::TAU) } else { p.yaw };
                        p.walk_phase = if walk_phase.is_finite() { walk_phase.rem_euclid(std::f32::consts::TAU) } else { 0.0 };
                        p.on_ground = on_ground;
                    }
                }
            }
            Some(Msg::Chat { text, .. }) => {
                if !chat_limit.allow() {
                    // drop flooded chat
                } else {
                let text = crate::model::sanitize_text(&text, 160);
                    if !text.trim().is_empty() {
                        broadcast(
                            &state,
                            &Msg::Chat {
                                from: username.clone(),
                                text,
                            },
                            None,
                        );
                    }
                }
            }
            _ => {}
        }
    }
    {
        let mut st = lock(&state);
        st.writers.remove(&id);
        st.players.remove(&id);
    }
    broadcast(
        &state,
        &Msg::Notice {
            text: format!("{username} left the game"),
        },
        None,
    );
}

/// This machine's LAN IP (for "friends join at 192.168.x.x:7777").
pub fn local_ip() -> Option<String> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    Some(sock.local_addr().ok()?.ip().to_string())
}

pub struct Client {
    writer: TcpStream,
    pub incoming: Receiver<Msg>,
    pub my_id: u32,
}

impl Client {
    /// Connect and perform the Hello/Welcome handshake (blocking, with
    /// timeout). Returns client + place JSON from the host.
    pub fn connect(
        addr: &str,
        username: &str,
        avatar: Avatar,
    ) -> Result<(Client, String, Vec<RemotePlayer>), String> {
        let sock_addr: std::net::SocketAddr = addr
            .parse()
            .map_err(|_| format!("Bad address '{addr}'. Use IP:port, like 192.168.1.5:7777"))?;
        let mut stream = TcpStream::connect_timeout(&sock_addr, Duration::from_secs(6))
            .map_err(|e| format!("Couldn't connect to {addr}: {e}"))?;
        let _ = stream.set_nodelay(true);
    // Handshake must complete quickly; writes must not stall broadcast.
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_read_timeout(Some(Duration::from_secs(6)));
        stream
            .write_all(
                encode(&Msg::Hello {
                    proto: PROTOCOL_VERSION,
                    username: username.to_string(),
                    avatar,
                })
                .as_bytes(),
            )
            .map_err(|e| e.to_string())?;
        let read_half = stream.try_clone().map_err(|e| e.to_string())?;
        let mut reader = BufReader::new(read_half);
        let line = read_line_capped(&mut reader, MAX_WELCOME_BYTES)
            .ok_or_else(|| "Server didn't answer (or sent too much data).".to_string())?;
        let (my_id, place_json, players) = match decode(&line) {
            Some(Msg::Welcome {
                id,
                place_json,
                players,
            }) => (id, place_json, players),
            Some(Msg::Error { text }) => return Err(text),
            _ => return Err("That server isn't a Sowa server.".into()),
        };
        // Snapshots arrive ~20Hz; 10s of silence = dead/half-open link.
        // Reader then exits and the channel disconnects (detectable).
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let (tx, rx): (SyncSender<Msg>, Receiver<Msg>) = sync_channel(256);
        std::thread::spawn(move || loop {
            let Some(line) = read_line_capped(&mut reader, MAX_LINE_BYTES) else { break };
            if let Some(msg) = decode(&line) {
                // Bounded queue: a flooding server drops messages
                // instead of growing memory / starving the frame loop.
                match tx.try_send(msg) {
                    Ok(()) => {}
                    Err(std::sync::mpsc::TrySendError::Full(_)) => continue,
                    Err(std::sync::mpsc::TrySendError::Disconnected(_)) => break,
                }
            }
        });
        Ok((
            Client {
                writer: stream,
                incoming: rx,
                my_id,
            },
            place_json,
            players,
        ))
    }

    /// False when the connection is dead (chat must not vanish silently).
    pub fn send(&mut self, msg: &Msg) -> bool {
        self.writer.write_all(encode(msg).as_bytes()).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Place;
    use crate::places::demo_place;

    #[test]
    fn protocol_round_trip() {
        let msg = Msg::Hello {
            proto: PROTOCOL_VERSION,
            username: "Sohail".into(),
            avatar: Avatar::default(),
        };
        match decode(&encode(&msg)) {
            Some(Msg::Hello { username, proto, .. }) => {
                assert_eq!(username, "Sohail");
                assert_eq!(proto, PROTOCOL_VERSION);
            }
            other => panic!("bad decode: {other:?}"),
        }
        assert!(decode("not json").is_none());
    }

    #[test]
    fn validation_clamps() {
        assert_eq!(validate_pos([0.0, 3.0, 0.0], [9999.0, 3.0, 0.0])[0], 80.0);
        assert_eq!(
            validate_pos([1.0, 2.0, 3.0], [f32::NAN, 0.0, 0.0]),
            [1.0, 2.0, 3.0]
        );
        assert_eq!(validate_pos([0.0, 3.0, 0.0], [1.0, 3.0, 1.0]), [1.0, 3.0, 1.0]);
    }

    #[test]
    fn timed_validation_caps_speed() {
        // 50ms at 40 studs/s + slack = ~6 studs, not 80 per message.
        let p = validate_pos_timed([0.0, 3.0, 0.0], [80.0, 3.0, 0.0], 0.05);
        assert!(p[0] < 7.0, "{}", p[0]);
        assert_eq!(validate_pos_timed([1.0, 2.0, 3.0], [f32::INFINITY, 0.0, 0.0], 1.0), [1.0, 2.0, 3.0]);
    }

    #[test]
    fn invite_code_round_trip() {
        for addr in ["192.168.1.5:7777", "10.0.0.2:7777", "203.0.113.9:25565"] {
            let code = invite_code(addr).unwrap();
            assert!(code.starts_with("SOWA-"), "{code}");
            assert_eq!(decode_invite(&code).as_deref(), Some(addr));
            assert_eq!(resolve_address(&code).as_deref(), Some(addr));
            assert_eq!(resolve_address(addr).as_deref(), Some(addr));
        }
        assert_eq!(decode_invite("SOWA-XXXX"), None);
        assert_eq!(resolve_address("hello"), None);
    }

    #[test]
    fn server_two_clients() {
        let place = demo_place();
        let addr = start_server("127.0.0.1:0", place.to_json(), "Alice".into(), "Sky Hop Demo".into()).unwrap();
        let addr = addr.to_string();
        let (mut a, place_json, _) =
            Client::connect(&addr, "Alice", Avatar::default()).unwrap();
        let back = Place::from_json(&place_json).unwrap();
        assert_eq!(back.name, "Sky Hop Demo");
        let (b, _, players) = Client::connect(&addr, "Bob", Avatar::default()).unwrap();
        assert!(players.iter().any(|p| p.username == "Alice"));
        a.send(&Msg::State {
            pos: [5.0, 3.0, 5.0],
            yaw: 1.0,
            walk_phase: 0.0,
            on_ground: true,
        });
        a.send(&Msg::Chat {
            from: "Alice".into(),
            text: "hello bob".into(),
        });
        // Bob should receive a snapshot containing Alice near x=5 and the chat.
        let mut saw_snapshot = false;
        let mut saw_chat = false;
        for _ in 0..40 {
            match b.incoming.recv_timeout(Duration::from_millis(250)) {
                Ok(Msg::Snapshot { players }) => {
                    if players
                        .iter()
                        .any(|p| p.username == "Alice" && (p.pos[0] - 5.0).abs() < 0.01)
                    {
                        saw_snapshot = true;
                    }
                }
                Ok(Msg::Chat { from, text }) => {
                    if from == "Alice" && text == "hello bob" {
                        saw_chat = true;
                    }
                }
                Ok(_) => {}
                Err(_) => break,
            }
            if saw_snapshot && saw_chat {
                break;
            }
        }
        let status = query_status(&addr).unwrap();
        assert_eq!(status.0, "Sky Hop Demo");
        assert_eq!(status.1, 2);
        assert_eq!(status.3, "Alice");
        assert!(saw_snapshot, "snapshot with Alice's position");
        assert!(saw_chat, "chat relayed");
        drop(a);
        drop(b);
    }
}
