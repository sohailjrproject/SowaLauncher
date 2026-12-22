//! Modern UI primitives shared by Sowa + Sowa Studios.
//! Dark theme, rounded corners, soft shadows, 8px spacing scale,
//! one violet accent + teal secondary. Immediate-mode: call every frame.

use macroquad::prelude::*;
use std::cell::RefCell;

thread_local! {
    static FONTS: RefCell<Option<(Font, Font)>> = const { RefCell::new(None) };
}

/// Load embedded Liberation Sans (regular + bold). Call once at startup.
/// Replaces macroquad's pixel default font everywhere ui text is drawn.
pub fn init() {
    // Fonts embedded base64 (repo push is UTF-8 only), subset to Latin.
    let regular = load_ttf_font_from_bytes(&b64_decode(include_str!(
        "../assets/LiberationSans-Regular.ttf.b64"
    )));
    let bold = load_ttf_font_from_bytes(&b64_decode(include_str!(
        "../assets/LiberationSans-Bold.ttf.b64"
    )));
    if let (Ok(r), Ok(b)) = (regular, bold) {
        FONTS.with(|f| *f.borrow_mut() = Some((r, b)));
    }
}

fn b64_decode(s: &str) -> Vec<u8> {
    let mut table = [255u8; 256];
    for (i, c) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
        .iter()
        .enumerate()
    {
        table[*c as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0;
    for &c in s.as_bytes() {
        if c == b'=' {
            break;
        }
        let v = table[c as usize];
        if v == 255 {
            continue;
        }
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

fn with_font<R>(bold: bool, f: impl FnOnce(Option<&Font>) -> R) -> R {
    FONTS.with(|fonts| {
        let fonts = fonts.borrow();
        match &*fonts {
            Some((r, b)) => f(Some(if bold { b } else { r })),
            None => f(None),
        }
    })
}

pub fn text_width(text: &str, size: f32) -> f32 {
    with_font(size >= 26.0, |font| measure_text(text, font, size as u16, 1.0).width)
}

fn draw_t(text: &str, x: f32, y: f32, size: f32, color: Color) {
    with_font(size >= 26.0, |font| {
        draw_text_ex(
            text,
            x,
            y,
            TextParams {
                font,
                font_size: size as u16,
                font_scale: 1.0,
                font_scale_aspect: 1.0,
                rotation: 0.0,
                color,
            },
        );
    });
}

pub const BG: Color = Color::new(0.043, 0.051, 0.078, 1.0);
pub const INK: Color = Color::new(0.043, 0.051, 0.078, 1.0);
pub const SIDEBAR: Color = Color::new(0.063, 0.071, 0.106, 1.0);
pub const PANEL: Color = Color::new(0.086, 0.102, 0.149, 0.98);
pub const CARD: Color = Color::new(0.110, 0.129, 0.188, 1.0);
pub const PANEL2: Color = Color::new(0.141, 0.161, 0.227, 1.0);
pub const HOVER: Color = Color::new(0.180, 0.204, 0.286, 1.0);
pub const ACCENT: Color = Color::new(0.420, 0.300, 0.940, 1.0); // white text on it >= 4.5:1
pub const ACCENT_HOVER: Color = Color::new(0.486, 0.361, 1.0, 1.0);
pub const ACCENT2: Color = Color::new(0.176, 0.831, 0.749, 1.0);
pub const TEXT: Color = Color::new(0.961, 0.969, 1.0, 1.0);
pub const MUTED: Color = Color::new(0.596, 0.639, 0.741, 1.0);
pub const BORDER: Color = Color::new(1.0, 1.0, 1.0, 0.08);
pub const GREEN: Color = Color::new(0.235, 0.878, 0.471, 1.0);

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}

pub fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r < 0.5 {
        draw_rectangle(x, y, w, h, color);
        return;
    }
    // Single convex polygon (fan from center): no overlapping pieces, so
    // translucent fills blend exactly once everywhere including corners.
    let mut pts: Vec<Vec2> = Vec::with_capacity(40);
    let corners = [
        (x + w - r, y + r, -std::f32::consts::FRAC_PI_2),
        (x + w - r, y + h - r, 0.0),
        (x + r, y + h - r, std::f32::consts::FRAC_PI_2),
        (x + r, y + r, std::f32::consts::PI),
    ];
    for (cx, cy, start) in corners {
        for i in 0..=8 {
            let a = start + (i as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
            pts.push(vec2(cx + a.cos() * r, cy + a.sin() * r));
        }
    }
    let center = vec2(x + w / 2.0, y + h / 2.0);
    for i in 0..pts.len() {
        draw_triangle(center, pts[i], pts[(i + 1) % pts.len()], color);
    }
}

pub fn rounded_lines(x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    draw_line(x + r, y, x + w - r, y, 1.5, color);
    draw_line(x + r, y + h, x + w - r, y + h, 1.5, color);
    draw_line(x, y + r, x, y + h - r, 1.5, color);
    draw_line(x + w, y + r, x + w, y + h - r, 1.5, color);
    // quarter arcs only (full circles read as bubbles at corners)
    let corners = [
        (x + r, y + r, std::f32::consts::PI),
        (x + w - r, y + r, -std::f32::consts::FRAC_PI_2),
        (x + w - r, y + h - r, 0.0),
        (x + r, y + h - r, std::f32::consts::FRAC_PI_2),
    ];
    for (cx, cy, start) in corners {
        let steps = 10;
        for i in 0..steps {
            let a1 = start + (i as f32 / steps as f32) * std::f32::consts::FRAC_PI_2;
            let a2 = start + ((i + 1) as f32 / steps as f32) * std::f32::consts::FRAC_PI_2;
            draw_line(
                cx + a1.cos() * r,
                cy + a1.sin() * r,
                cx + a2.cos() * r,
                cy + a2.sin() * r,
                1.5,
                color,
            );
        }
    }
}

pub fn panel(x: f32, y: f32, w: f32, h: f32) {
    rounded(x, y + 6.0, w, h, 16.0, Color::new(0.0, 0.0, 0.0, 0.35));
    rounded(x, y, w, h, 16.0, PANEL);
    rounded_lines(x, y, w, h, 16.0, BORDER);
}

pub fn card(x: f32, y: f32, w: f32, h: f32) {
    rounded(x, y + 4.0, w, h, 14.0, Color::new(0.0, 0.0, 0.0, 0.30));
    rounded(x, y, w, h, 14.0, CARD);
    rounded_lines(x, y, w, h, 14.0, BORDER);
}

pub fn hovered(x: f32, y: f32, w: f32, h: f32) -> bool {
    let (mx, my) = mouse_position();
    mx >= x && mx <= x + w && my >= y && my <= y + h
}

pub fn button(x: f32, y: f32, w: f32, h: f32, label: &str, accent: bool) -> bool {
    let hov = hovered(x, y, w, h);
    let down = hov && is_mouse_button_down(MouseButton::Left);
    let (ht, pt) = control_anim(x, y, w, h, label, hov, down);
    // press scale 0.97 (never below 0.95); wide surfaces change bg instead
    let scale = if w <= 200.0 { 1.0 - 0.03 * pt } else { 1.0 };
    let (bw, bh) = (w * scale, h * scale);
    let (bx, by) = (x + (w - bw) / 2.0, y + (h - bh) / 2.0);
    let base = if accent { ACCENT } else { PANEL2 };
    let hover_c = if accent { ACCENT_HOVER } else { HOVER };
    let mut bg = lerp_color(base, hover_c, ht);
    if pt > 0.0 {
        bg = lerp_color(bg, INK, 0.16 * pt);
    }
    let r = (bh / 2.0).min(14.0);
    rounded(bx, by + 3.0, bw, bh, r, Color::new(0.0, 0.0, 0.0, 0.32 + 0.13 * ht));
    rounded(bx, by, bw, bh, r, bg);
    if !accent {
        rounded_lines(bx, by, bw, bh, r, BORDER);
    }
    let mut size = if h >= 48.0 { 22.0 } else if h >= 40.0 { 20.0 } else { 17.0 };
    while size > 12.0 && text_width(label, size) > w - 16.0 {
        size -= 1.0;
    }
    let tw = text_width(label, size);
    draw_t(label, x + (w - tw) / 2.0, y + h / 2.0 + size * 0.36, size, TEXT);
    hov && is_mouse_button_released(MouseButton::Left)
}

/// Button with left-aligned label (for rows with a color chip).
pub fn button_left(x: f32, y: f32, w: f32, h: f32, label: &str, accent: bool, pad: f32) -> bool {
    let clicked = button(x, y, w, h, "", accent);
    let mut size = 16.0f32;
    while size > 12.0 && text_width(label, size) > w - pad - 8.0 {
        size -= 1.0;
    }
    draw_t(label, x + pad, y + h / 2.0 + size * 0.36, size, TEXT);
    clicked
}

pub fn nav_item(x: f32, y: f32, w: f32, label: &str, active: bool) -> bool {
    let h = 44.0;
    let hov = hovered(x, y, w, h);
    if active {
        rounded(x, y, w, h, 12.0, Color::new(0.486, 0.361, 1.0, 0.22));
        rounded(x, y + 10.0, 4.0, h - 20.0, 2.0, ACCENT);
    } else if hov {
        rounded(x, y, w, h, 12.0, Color::new(1.0, 1.0, 1.0, 0.05));
    }
    draw_t(label, x + 20.0, y + h / 2.0 + 7.0, 20.0, if active { TEXT } else { MUTED });
    hov && is_mouse_button_released(MouseButton::Left)
}

pub fn label(x: f32, y: f32, text: &str, size: f32, color: Color) {
    draw_t(text, x, y, size, color);
}

pub fn centered(x_center: f32, y: f32, text: &str, size: f32, color: Color) {
    let tw = measure_text(text, None, size as u16, 1.0).width;
    draw_t(text, x_center - tw / 2.0, y, size, color);
}

pub fn centered_fit(x_center: f32, y: f32, text: &str, size: f32, max_w: f32, color: Color) {
    let mut size = size;
    while size > 12.0 && text_width(text, size) > max_w {
        size -= 1.0;
    }
    centered(x_center, y, text, size, color);
}

pub fn chip(x: f32, y: f32, text: &str, fg: Color) -> f32 {
    let tw = text_width(text, 15.0);
    let w = tw + 20.0;
    rounded(x, y, w, 26.0, 13.0, Color::new(0.0, 0.0, 0.0, 0.45));
    draw_t(text, x + 10.0, y + 18.0, 15.0, fg);
    w
}

pub fn avatar_circle(cx: f32, cy: f32, r: f32, initial: char, color: Color, online: Option<bool>) {
    draw_circle(cx, cy + 2.0, r, Color::new(0.0, 0.0, 0.0, 0.35));
    draw_circle(cx, cy, r, color);
    let s = initial.to_string();
    let fs = r * 1.05;
    let tw = text_width(&s, fs);
    draw_t(&s, cx - tw / 2.0, cy + fs * 0.36, fs, TEXT);
    if let Some(on) = online {
        let (dx, dy) = (cx + r * 0.72, cy + r * 0.72);
        draw_circle(dx, dy, r * 0.30, BG);
        draw_circle(dx, dy, r * 0.22, if on { GREEN } else { Color::new(0.45, 0.48, 0.55, 1.0) });
    }
}

fn hash_str(s: &str) -> u32 {
    let mut h = 2166136261u32;
    for b in s.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

/// Generated game thumbnail: deterministic gradient + block pattern.
pub fn game_thumb(x: f32, y: f32, w: f32, h: f32, seed_name: &str) {
    let hash = hash_str(seed_name);
    let palettes: [(Color, Color); 6] = [
        (Color::new(0.486, 0.361, 1.0, 1.0), Color::new(0.176, 0.831, 0.749, 1.0)),
        (Color::new(0.984, 0.573, 0.235, 1.0), Color::new(0.937, 0.267, 0.267, 1.0)),
        (Color::new(0.220, 0.741, 0.973, 1.0), Color::new(0.290, 0.871, 0.502, 1.0)),
        (Color::new(0.925, 0.282, 0.600, 1.0), Color::new(0.486, 0.361, 1.0, 1.0)),
        (Color::new(0.055, 0.647, 0.914, 1.0), Color::new(0.486, 0.361, 1.0, 1.0)),
        (Color::new(0.961, 0.620, 0.043, 1.0), Color::new(0.984, 0.573, 0.235, 1.0)),
    ];
    let (c1, c2) = palettes[(hash % 6) as usize];
    let bands = 12;
    for i in 0..bands {
        let t = i as f32 / bands as f32;
        let bh = h / bands as f32;
        let inset = if i == 0 { 10.0 } else { 0.0 };
        draw_rectangle(x + inset, y + i as f32 * bh, w - inset * 2.0, bh + 1.0, lerp_color(c1, c2, t));
    }
    let mut rng = hash;
    for _ in 0..9 {
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        let bx = x + 12.0 + ((rng >> 8) % 100) as f32 / 100.0 * (w - 48.0).max(10.0);
        rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
        let by = y + 10.0 + ((rng >> 8) % 100) as f32 / 100.0 * (h - 44.0).max(10.0);
        let s = 14.0 + ((rng >> 16) % 22) as f32;
        rounded(bx, by, s, s, 5.0, Color::new(1.0, 1.0, 1.0, 0.20));
        rounded(bx, by, s, s * 0.45, 5.0, Color::new(1.0, 1.0, 1.0, 0.16));
    }
    if let Some(ch) = seed_name.chars().next() {
        let s = ch.to_uppercase().to_string();
        let fs = h * 0.72;
        let tw = text_width(&s, fs);
        draw_t(&s, x + w - tw - 14.0, y + h - 12.0, fs, Color::new(1.0, 1.0, 1.0, 0.28));
    }
}

pub fn progress(x: f32, y: f32, w: f32, frac: f32) {
    rounded(x, y, w, 10.0, 5.0, Color::new(1.0, 1.0, 1.0, 0.10));
    let fw = (w * frac.clamp(0.0, 1.0)).max(10.0);
    rounded(x, y, fw, 10.0, 5.0, ACCENT);
}

pub fn text_field(x: f32, y: f32, w: f32, h: f32, value: &str, hint: &str, focused: bool) -> bool {
    rounded(x, y, w, h, 12.0, Color::new(0.055, 0.063, 0.094, 1.0));
    rounded_lines(x, y, w, h, 12.0, if focused { ACCENT } else { Color::new(1.0, 1.0, 1.0, 0.12) });
    if focused {
        rounded_lines(x - 2.0, y - 2.0, w + 4.0, h + 4.0, 14.0, Color::new(0.486, 0.361, 1.0, 0.45));
    }
    let mut shown = value.to_string();
    while shown.len() > 1 && text_width(&shown, 20.0) > w - 28.0 {
        shown.remove(0);
    }
    if value.is_empty() {
        draw_t(hint, x + 14.0, y + h / 2.0 + 7.0, 20.0, MUTED);
    } else {
        draw_t(&shown, x + 14.0, y + h / 2.0 + 7.0, 20.0, TEXT);
    }
    if focused && (get_time() * 2.0) as i64 % 2 == 0 {
        let tw = text_width(&shown, 20.0);
        draw_rectangle(x + 16.0 + tw, y + 9.0, 2.0, h - 18.0, ACCENT2);
    }
    hovered(x, y, w, h) && is_mouse_button_released(MouseButton::Left)
}

pub fn edit_text(value: &mut String, max_len: usize) {
    while let Some(c) = get_char_pressed() {
        if !c.is_control() && value.chars().count() < max_len {
            value.push(c);
        }
    }
    if is_key_pressed(KeyCode::Backspace) {
        value.pop();
    }
}

// ---------- motion (charles-polish) ----------
// Hover/press 100-150ms ease; entering ease-out cubic-bezier(0.32,0.72,0,1);
// never ease-in; interruptible (state retargets mid-flight).

/// cubic-bezier(0.32, 0.72, 0, 1) approximation.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    // Solve bezier x(u)=t numerically (few Newton steps), return y(u).
    let (x1, y1, x2, y2) = (0.32f32, 0.72f32, 0.0f32, 1.0f32);
    let mut u = t;
    for _ in 0..5 {
        let v = 1.0 - u;
        let x = 3.0 * v * v * u * x1 + 3.0 * v * u * u * x2 + u * u * u;
        let dx = 3.0 * v * v * x1 + 6.0 * v * u * (x2 - x1) + 3.0 * u * u * (1.0 - x2);
        if dx.abs() < 1e-6 { break; }
        u = (u - (x - t) / dx).clamp(0.0, 1.0);
    }
    let v = 1.0 - u;
    3.0 * v * v * u * y1 + 3.0 * v * u * u * y2 + u * u * u
}

use std::collections::HashMap;
thread_local! {
    static ANIM: RefCell<HashMap<u64, (f32, f32, f64)>> = RefCell::new(HashMap::new());
    static ENTER: RefCell<HashMap<u64, f64>> = RefCell::new(HashMap::new());
}

fn key_of(x: f32, y: f32, w: f32, h: f32, label: &str) -> u64 {
    let mut hash = 1469598103934665603u64;
    for v in [x, y, w, h] {
        hash ^= v.to_bits() as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    for b in label.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}

/// (hover_t, press_t) eased 0..1 for a control, 150ms, interruptible.
fn control_anim(x: f32, y: f32, w: f32, h: f32, label: &str, hov: bool, down: bool) -> (f32, f32) {
    let now = get_time();
    ANIM.with(|a| {
        let mut map = a.borrow_mut();
        if map.len() > 512 { map.clear(); }
        let e = map.entry(key_of(x, y, w, h, label)).or_insert((0.0, 0.0, now));
        let dt = ((now - e.2) as f32).clamp(0.0, 0.05);
        e.2 = now;
        let step = dt / 0.15;
        e.0 = if hov { (e.0 + step).min(1.0) } else { (e.0 - step).max(0.0) };
        e.1 = if down { (e.1 + step).min(1.0) } else { (e.1 - step).max(0.0) };
        (ease_out(e.0), ease_out(e.1))
    })
}

/// Entrance progress 0..1 (250ms ease-out) for a modal/panel keyed by id.
/// Resets after the element disappears for >120ms. Scale 0.97 + fade use.
pub fn enter_t(id: u64) -> f32 {
    let now = get_time();
    ENTER.with(|a| {
        let mut map = a.borrow_mut();
        let last_key = id ^ 0x9e3779b97f4a7c15;
        let last = map.get(&last_key).copied().unwrap_or(now);
        let mut start = map.get(&id).copied().unwrap_or(now);
        if now - last > 0.12 {
            start = now;
        }
        map.insert(id, start);
        map.insert(last_key, now);
        let t = ((now - start) / 0.25) as f32;
        ease_out(t.clamp(0.0, 1.0))
    })
}

/// Calm loading spinner (linear rotation; time itself).
pub fn spinner(cx: f32, cy: f32, r: f32) {
    let t = get_time() as f32;
    for i in 0..10 {
        let a = t * 6.0 - i as f32 * 0.32;
        let alpha = 1.0 - i as f32 / 10.0;
        draw_circle(cx + a.cos() * r, cy + a.sin() * r, 3.2, Color::new(1.0, 1.0, 1.0, alpha * 0.9));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn b64_round_trip() {
        assert_eq!(b64_decode("aGVsbG8="), b"hello");
        assert_eq!(b64_decode("U293YQ=="), b"Sowa");
        let font = b64_decode(include_str!("../assets/LiberationSans-Regular.ttf.b64"));
        assert_eq!(&font[0..4], &[0, 1, 0, 0]); // TTF magic
    }

    #[test]
    fn ease_out_curve() {
        assert!(ease_out(0.0).abs() < 0.001);
        assert!((ease_out(1.0) - 1.0).abs() < 0.001);
        // ease-out: most distance covered early, monotonic
        assert!(ease_out(0.25) > 0.45, "{}", ease_out(0.25));
        assert!(ease_out(0.5) > ease_out(0.25));
        assert!(ease_out(0.75) > ease_out(0.5));
    }
}
