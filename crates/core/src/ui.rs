//! Liner-style UI primitives shared by Sowa + Sowa Studios (v0.7):
//! pure-black canvas, floating rounded panels, slim icon rail, a
//! floating bottom bar with a big pistachio circular primary button,
//! huge two-tone headings, halftone-dot art, glassy secondary buttons.
//! Design language adapted from the Liner music app; original Sowa
//! mark, names and artwork only.

use macroquad::prelude::*;
use std::cell::RefCell;

thread_local! {
    static FONTS: RefCell<Option<(Font, Font)>> = const { RefCell::new(None) };
}

/// Load embedded Inter (regular + semibold, OFL, Latin subset).
/// Replaces macroquad's pixel default font everywhere ui text is drawn.
pub fn init() {
    // Fonts embedded base64 (repo push is UTF-8 only), subset to Latin.
    let regular = load_ttf_font_from_bytes(&b64_decode(include_str!(
        "../assets/Inter-Regular.ttf.b64"
    )));
    let bold = load_ttf_font_from_bytes(&b64_decode(include_str!(
        "../assets/Inter-SemiBold.ttf.b64"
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
    with_font(size >= 20.0, |font| measure_text(text, font, size as u16, 1.0).width)
}

fn draw_t(text: &str, x: f32, y: f32, size: f32, color: Color) {
    with_font(size >= 20.0, |font| {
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

// Liner tokens: pure black canvas, floating #0a0a0a panel, elevated
// #141414, panel #1a1a1a, pistachio accent, white 70%/45% text.
pub const BG: Color = Color::new(0.0, 0.0, 0.0, 1.0); // #000000
pub const INK: Color = Color::new(0.063, 0.078, 0.051, 1.0); // #10140d on pistachio
pub const ON_ACCENT: Color = INK;
pub const SIDEBAR: Color = Color::new(0.0, 0.0, 0.0, 1.0); // rail sits on black
pub const PANEL: Color = Color::new(0.039, 0.039, 0.039, 1.0); // #0a0a0a floating
pub const CARD: Color = Color::new(0.078, 0.078, 0.078, 1.0); // #141414 elevated
pub const PANEL2: Color = Color::new(0.102, 0.102, 0.102, 1.0); // #1a1a1a
pub const GLASS: Color = Color::new(1.0, 1.0, 1.0, 0.08); // glassy secondary
pub const GLASS_HOVER: Color = Color::new(1.0, 1.0, 1.0, 0.14);
pub const HOVER: Color = Color::new(0.149, 0.149, 0.149, 1.0); // #262626
pub const ACCENT: Color = Color::new(0.863, 0.957, 0.792, 1.0); // #dcf4ca pistachio
pub const ACCENT_HOVER: Color = Color::new(0.933, 0.984, 0.875, 1.0); // #eefbdf
pub const ACCENT2: Color = Color::new(0.769, 0.910, 0.659, 1.0); // #c4e8a8
pub const TEXT: Color = Color::new(1.0, 1.0, 1.0, 1.0);
pub const MUTED: Color = Color::new(0.70, 0.70, 0.70, 1.0); // white 70%
pub const FAINT: Color = Color::new(0.45, 0.45, 0.45, 1.0); // white 45%
pub const BORDER: Color = Color::new(1.0, 1.0, 1.0, 0.08); // white 8%
pub const GREEN: Color = Color::new(0.494, 0.910, 0.537, 1.0);
pub const GOLD: Color = Color::new(0.984, 0.749, 0.141, 1.0); // Sowas coin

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
    rounded(x, y, w, h, 16.0, CARD);
    rounded_lines(x, y, w, h, 16.0, BORDER);
}

/// The big floating content panel inset from the window edges.
pub fn floating_panel(x: f32, y: f32, w: f32, h: f32) {
    rounded(x, y, w, h, 18.0, PANEL);
    rounded_lines(x, y, w, h, 18.0, BORDER);
}

/// Floating bottom player-bar style bar.
pub fn bottom_bar(x: f32, y: f32, w: f32, h: f32) {
    rounded(x, y, w, h, 16.0, Color::new(0.051, 0.051, 0.051, 1.0));
    rounded_lines(x, y, w, h, 16.0, BORDER);
}

pub fn card(x: f32, y: f32, w: f32, h: f32) {
    rounded(x, y, w, h, 14.0, PANEL2);
    rounded_lines(x, y, w, h, 14.0, BORDER);
}

/// Huge two-tone heading: first part white, second part pistachio.
/// Returns total width. Tight tracking via slight overlap of the gap.
pub fn heading2(x: f32, y: f32, first: &str, second: &str, size: f32) -> f32 {
    draw_t(first, x, y, size, TEXT);
    let w1 = text_width(first, size);
    if second.is_empty() {
        return w1;
    }
    let gap = size * 0.28;
    draw_t(second, x + w1 + gap, y, size, ACCENT);
    w1 + gap + text_width(second, size)
}

pub fn heading2_width(first: &str, second: &str, size: f32) -> f32 {
    let w1 = text_width(first, size);
    if second.is_empty() { w1 } else { w1 + size * 0.28 + text_width(second, size) }
}

pub fn heading2_centered(cx: f32, y: f32, first: &str, second: &str, size: f32) {
    let w = heading2_width(first, second, size);
    heading2(cx - w / 2.0, y, first, second, size);
}

/// Soft radial glow (layered translucent discs, no blur available).
pub fn glow(cx: f32, cy: f32, r: f32, color: Color) {
    for i in (1..=28).rev() {
        let t = i as f32 / 28.0;
        let a = 0.011 * (1.0 - t) + 0.0012;
        draw_circle(cx, cy, r * t, Color::new(color.r, color.g, color.b, a));
    }
}

/// Halftone dot field: dots grow toward the middle of the ellipse and
/// fade at the edges, like printed halftone art.
pub fn halftone(cx: f32, cy: f32, rx: f32, ry: f32, color: Color) {
    let step = 13.0;
    let mut yy = cy - ry;
    let mut row = 0;
    while yy <= cy + ry {
        let mut xx = cx - rx + if row % 2 == 0 { 0.0 } else { step / 2.0 };
        while xx <= cx + rx {
            let dx = (xx - cx) / rx;
            let dy = (yy - cy) / ry;
            let d = (dx * dx + dy * dy).sqrt();
            if d < 1.0 {
                let wave = 0.72 + 0.28 * ((xx * 0.021) + (yy * 0.017)).sin();
                let r = (1.0 - d).powf(0.65) * 4.4 * wave;
                if r > 0.45 {
                    draw_circle(xx, yy, r, Color::new(color.r, color.g, color.b, 0.85));
                }
            }
            xx += step;
        }
        yy += step * 0.92;
        row += 1;
    }
}

/// Halftone overlay clipped to a rect (dot grid, fading diagonally).
pub fn halftone_rect(x: f32, y: f32, w: f32, h: f32, color: Color, alpha: f32) {
    let step = 11.0;
    let mut yy = y + 6.0;
    let mut row = 0;
    while yy < y + h - 4.0 {
        let mut xx = x + 6.0 + if row % 2 == 0 { 0.0 } else { step / 2.0 };
        while xx < x + w - 4.0 {
            let t = ((xx - x) / w + (yy - y) / h) / 2.0;
            let r = 0.7 + t * 2.5;
            draw_circle(xx, yy, r, Color::new(color.r, color.g, color.b, alpha * (0.35 + 0.65 * t)));
            xx += step;
        }
        yy += step * 0.92;
        row += 1;
    }
}

/// Cut the four corners of a square-art rect to radius r by painting
/// the background color over the corner squares outside the arc.
pub fn corner_cut(x: f32, y: f32, w: f32, h: f32, r: f32, top: Color, bottom: Color) {
    let corners = [
        (x, y, x + r, y + r, std::f32::consts::PI, top),
        (x + w, y, x + w - r, y + r, -std::f32::consts::FRAC_PI_2, top),
        (x + w, y + h, x + w - r, y + h - r, 0.0, bottom),
        (x, y + h, x + r, y + h - r, std::f32::consts::FRAC_PI_2, bottom),
    ];
    for (sx, sy, cx, cy, start, color) in corners {
        // polygon: corner square outline minus quarter arc
        let mut pts = vec![vec2(sx, sy)];
        // walk the two outer edges to the arc ends
        let steps = 8;
        for i in 0..=steps {
            let a = start + (i as f32 / steps as f32) * std::f32::consts::FRAC_PI_2;
            pts.push(vec2(cx + a.cos() * r, cy + a.sin() * r));
        }
        // fan from the square corner
        for i in 1..pts.len() - 1 {
            draw_triangle(pts[0], pts[i], pts[i + 1], color);
        }
    }
    rounded_lines(x, y, w, h, r, Color::new(1.0, 1.0, 1.0, 0.10));
}

/// Big pistachio circular primary button (bottom-bar center).
pub fn circle_primary(cx: f32, cy: f32, r: f32, kind: IconKind) -> bool {
    let hov = hovered(cx - r, cy - r, r * 2.0, r * 2.0);
    let down = hov && is_mouse_button_down(MouseButton::Left);
    let (ht, pt) = control_anim(cx - r, cy - r, r * 2.0, r * 2.0, "circle-primary", hov, down);
    let rr = r * (1.0 - 0.04 * pt) * (1.0 + 0.03 * ht);
    draw_circle(cx, cy + 3.0, rr, Color::new(0.0, 0.0, 0.0, 0.45));
    draw_circle(cx, cy, rr, lerp_color(ACCENT, ACCENT_HOVER, ht));
    icon(kind, cx + if kind == IconKind::Play { 2.0 } else { 0.0 }, cy, rr * 0.92, ON_ACCENT);
    click_in(cx - r, cy - r, r * 2.0, r * 2.0)
}

/// Red circular Stop button (Studios playtest bottom bar).
pub fn circle_stop(cx: f32, cy: f32, r: f32) -> bool {
    let hov = hovered(cx - r, cy - r, r * 2.0, r * 2.0);
    draw_circle(cx, cy + 3.0, r, Color::new(0.0, 0.0, 0.0, 0.45));
    draw_circle(cx, cy, r, if hov { Color::new(0.86, 0.24, 0.24, 1.0) } else { DANGER });
    icon(IconKind::Stop, cx, cy, r * 0.85, TEXT);
    click_in(cx - r, cy - r, r * 2.0, r * 2.0)
}

/// Glassy circular icon button for the bottom bar / rail.
pub fn circle_glass(cx: f32, cy: f32, r: f32, kind: IconKind, active: bool) -> bool {
    let hov = hovered(cx - r, cy - r, r * 2.0, r * 2.0);
    let bg = if active { Color::new(1.0, 1.0, 1.0, 0.16) } else if hov { GLASS_HOVER } else { GLASS };
    draw_circle(cx, cy, r, bg);
    icon(kind, cx, cy, r * 1.05, if active { TEXT } else { MUTED });
    click_in(cx - r, cy - r, r * 2.0, r * 2.0)
}

/// Slim-rail nav button: active = filled dark rounded square, white
/// icon; inactive = gray icon on black.
pub fn rail_button(cx: f32, cy: f32, kind: IconKind, active: bool) -> bool {
    let (x, y, w, h) = (cx - 22.0, cy - 22.0, 44.0, 44.0);
    if active {
        rounded(x, y, w, h, 12.0, Color::new(0.122, 0.122, 0.122, 1.0));
    } else if hovered(x, y, w, h) {
        rounded(x, y, w, h, 12.0, GLASS);
    }
    icon(kind, cx, cy, 25.0, if active { TEXT } else { FAINT });
    click_in(x, y, w, h)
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
    let base = if accent { ACCENT } else { GLASS };
    let hover_c = if accent { ACCENT_HOVER } else { GLASS_HOVER };
    let mut bg = lerp_color(base, hover_c, ht);
    if pt > 0.0 {
        bg = lerp_color(bg, INK, 0.14 * pt);
    }
    let r = (bh / 2.0).min(11.0);
    rounded(bx, by, bw, bh, r, bg);
    if !accent {
        rounded_lines(bx, by, bw, bh, r, BORDER);
    }
    let mut size = if h >= 48.0 { 22.0 } else if h >= 40.0 { 20.0 } else { 17.0 };
    while size > 12.0 && text_width(label, size) > w - 16.0 {
        size -= 1.0;
    }
    let tw = text_width(label, size);
    draw_t(label, x + (w - tw) / 2.0, y + h / 2.0 + size * 0.36, size, if accent { ON_ACCENT } else { TEXT });
    click_in(x, y, w, h)
}

/// A click only counts if the press STARTED inside the rect and the
/// release also lands inside. (Release-only clicks meant dragging in the
/// Studio viewport and letting go over Delete/Clear fired those buttons -
/// the "clicking deletes things" bug.)
pub fn click_in(x: f32, y: f32, w: f32, h: f32) -> bool {
    track_press();
    if !is_mouse_button_released(MouseButton::Left) {
        return false;
    }
    let (mx, my) = mouse_position();
    let inside = |px: f32, py: f32| px >= x && px <= x + w && py >= y && py <= y + h;
    inside(mx, my) && press_origin().map(|(px, py)| inside(px, py)).unwrap_or(false)
}

thread_local! {
    static PRESS: RefCell<Option<(f32, f32)>> = const { RefCell::new(None) };
}

fn track_press() {
    if is_mouse_button_pressed(MouseButton::Left) {
        PRESS.with(|p| *p.borrow_mut() = Some(mouse_position()));
    }
}

pub fn press_origin() -> Option<(f32, f32)> {
    track_press();
    PRESS.with(|p| *p.borrow())
}

/// Button with left-aligned label (for rows with a color chip).
pub fn button_left(x: f32, y: f32, w: f32, h: f32, label: &str, accent: bool, pad: f32) -> bool {
    let clicked = button(x, y, w, h, "", accent);
    let mut size = 16.0f32;
    while size > 12.0 && text_width(label, size) > w - pad - 8.0 {
        size -= 1.0;
    }
    draw_t(label, x + pad, y + h / 2.0 + size * 0.36, size, if accent { ON_ACCENT } else { TEXT });
    clicked
}

pub fn nav_item(x: f32, y: f32, w: f32, label: &str, active: bool) -> bool {
    let h = 44.0;
    let hov = hovered(x, y, w, h);
    if active {
        rounded(x, y, w, h, 12.0, Color::new(0.122, 0.122, 0.122, 1.0));
    } else if hov {
        rounded(x, y, w, h, 12.0, GLASS);
    }
    draw_t(label, x + 20.0, y + h / 2.0 + 7.0, 20.0, if active { TEXT } else { MUTED });
    click_in(x, y, w, h)
}

pub fn label(x: f32, y: f32, text: &str, size: f32, color: Color) {
    draw_t(text, x, y, size, color);
}

pub fn centered(x_center: f32, y: f32, text: &str, size: f32, color: Color) {
    // Measure with the SAME embedded font we draw with (measuring with the
    // pixel default font made every centered label sit off-center).
    let tw = text_width(text, size);
    draw_t(text, x_center - tw / 2.0, y, size, color);
}

pub fn centered_fit(x_center: f32, y: f32, text: &str, size: f32, max_w: f32, color: Color) {
    let mut size = size;
    while size > 12.0 && text_width(text, size) > max_w {
        size -= 1.0;
    }
    centered(x_center, y, text, size, color);
}

/// Left-aligned label truncated with … to fit max_w (chat/HUD/status).
pub fn label_fit(x: f32, y: f32, text: &str, size: f32, max_w: f32, color: Color) {
    if text_width(text, size) <= max_w {
        label(x, y, text, size, color);
        return;
    }
    let mut shown = String::new();
    for c in text.chars() {
        if text_width(&format!("{shown}{c}..."), size) > max_w { break; }
        shown.push(c);
    }
    label(x, y, &format!("{shown}..."), size, color);
}

pub fn chip(x: f32, y: f32, text: &str, fg: Color) -> f32 {
    let tw = text_width(text, 15.0);
    let w = tw + 20.0;
    rounded(x, y, w, 26.0, 13.0, Color::new(0.0, 0.0, 0.0, 0.55));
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
        (Color::new(0.145, 0.220, 0.110, 1.0), Color::new(0.769, 0.910, 0.659, 1.0)),
        (Color::new(0.984, 0.573, 0.235, 1.0), Color::new(0.937, 0.267, 0.267, 1.0)),
        (Color::new(0.220, 0.741, 0.973, 1.0), Color::new(0.290, 0.871, 0.502, 1.0)),
        (Color::new(0.925, 0.282, 0.600, 1.0), Color::new(0.984, 0.573, 0.235, 1.0)),
        (Color::new(0.055, 0.420, 0.640, 1.0), Color::new(0.220, 0.741, 0.973, 1.0)),
        (Color::new(0.961, 0.620, 0.043, 1.0), Color::new(0.863, 0.957, 0.792, 1.0)),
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
    halftone_rect(x, y, w, h, Color::new(0.0, 0.0, 0.0, 1.0), 0.30);
    if let Some(ch) = seed_name.chars().next() {
        let s = ch.to_uppercase().to_string();
        let fs = h * 0.72;
        let tw = text_width(&s, fs);
        draw_t(&s, x + w - tw - 14.0, y + h - 12.0, fs, Color::new(1.0, 1.0, 1.0, 0.30));
    }
}

/// Dominant art color for a game name (detail-page color wash).
pub fn art_color(seed_name: &str) -> Color {
    let hash = hash_str(seed_name);
    let cols = [
        Color::new(0.16, 0.42, 0.62, 1.0),
        Color::new(0.62, 0.30, 0.12, 1.0),
        Color::new(0.12, 0.38, 0.28, 1.0),
        Color::new(0.10, 0.45, 0.50, 1.0),
        Color::new(0.45, 0.22, 0.35, 1.0),
    ];
    cols[(hash % 5) as usize]
}

/// Color-washed header gradient fading into the floating panel.
pub fn wash_header(x: f32, y: f32, w: f32, h: f32, color: Color) {
    let bands = 28;
    for i in 0..bands {
        let t = i as f32 / bands as f32;
        let c = lerp_color(color, PANEL, (t * 1.15).min(1.0).powf(1.25));
        draw_rectangle(x, y + t * h, w, h / bands as f32 + 1.0, c);
    }
    glow(x + w * 0.78, y + h * 0.30, h * 0.85, color);
    halftone(x + w * 0.82, y + h * 0.42, w * 0.20, h * 0.42, ACCENT);
}

pub fn progress(x: f32, y: f32, w: f32, frac: f32) {
    rounded(x, y, w, 10.0, 5.0, Color::new(1.0, 1.0, 1.0, 0.10));
    let fw = (w * frac.clamp(0.0, 1.0)).max(10.0);
    rounded(x, y, fw, 10.0, 5.0, ACCENT);
}

pub fn text_field(x: f32, y: f32, w: f32, h: f32, value: &str, hint: &str, focused: bool) -> bool {
    rounded(x, y, w, h, 11.0, CARD);
    rounded_lines(x, y, w, h, 11.0, if focused { ACCENT2 } else { BORDER });
    if focused {
        rounded_lines(x - 2.0, y - 2.0, w + 4.0, h + 4.0, 13.0, Color::new(0.769, 0.910, 0.659, 0.45));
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
        draw_rectangle(x + 16.0 + tw, y + 9.0, 2.0, h - 18.0, ACCENT);
    }
    click_in(x, y, w, h)
}

pub fn edit_text(value: &mut String, max_len: usize) {
    // Ctrl+V paste (import paths, join codes, passwords from a manager).
    if (is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl))
        && is_key_pressed(KeyCode::V)
    {
        if let Some(text) = macroquad::miniquad::window::clipboard_get() {
            for c in text.chars() {
                if !c.is_control() && value.chars().count() < max_len {
                    value.push(c);
                }
            }
        }
    }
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
        draw_circle(cx + a.cos() * r, cy + a.sin() * r, 3.2, Color::new(ACCENT.r, ACCENT.g, ACCENT.b, alpha * 0.95));
    }
}

// ---------- logo, icons, real thumbnails (v0.5) ----------

pub const PLAY_GREEN: Color = ACCENT; // pistachio play pill, near-black text
pub const PLAY_GREEN_HOVER: Color = ACCENT_HOVER;
pub const DANGER: Color = Color::new(0.780, 0.161, 0.161, 1.0);

/// Original Sowa mark recolored for the Liner look: pistachio rounded
/// square, near-black geometric "S" (three bars + two stems, shape
/// unchanged from v0.5). Reads at 16px, no borrowed shapes.
pub fn logo(x: f32, y: f32, size: f32) {
    let s = size;
    rounded(x, y, s, s, s * 0.26, ACCENT);
    rounded_lines(x, y, s, s, s * 0.26, Color::new(0.0, 0.0, 0.0, 0.18));
    // geometric S: top bar, upper stem, mid bar, lower stem, bottom bar
    let (lx, rx) = (x + s * 0.28, x + s * 0.72);
    let t = s * 0.13;
    let bar = |bx: f32, by: f32, bw: f32, bh: f32| {
        rounded(bx, by, bw, bh, t * 0.45, ON_ACCENT);
    };
    bar(lx, y + s * 0.24, rx - lx, t); // top
    bar(lx, y + s * 0.24, t, s * 0.26); // upper-left stem
    bar(lx, y + s * 0.435, rx - lx, t); // middle
    bar(rx - t, y + s * 0.50, t, s * 0.26); // lower-right stem
    bar(lx, y + s * 0.63, rx - lx, t); // bottom
}

/// Window/taskbar icon pixels (16/32/64) matching `logo`.
pub fn window_icon() -> macroquad::miniquad::conf::Icon {
    fn px<const N: usize>() -> [u8; N] {
        let n = (N as f32).sqrt() as usize / 2;
        let mut out = [0u8; N];
        for y in 0..n {
            for x in 0..n {
                let (fx, fy) = (x as f32 / n as f32, y as f32 / n as f32);
                let r = 0.24f32;
                let dx = (fx - 0.5).abs() - (0.5 - r);
                let dy = (fy - 0.5).abs() - (0.5 - r);
                if dx > 0.0 && dy > 0.0 && dx * dx + dy * dy > r * r {
                    continue;
                }
                let mut c = [220u8, 244, 202, 255]; // pistachio
                let in_s = ((0.24..0.37).contains(&fy) && (0.28..0.72).contains(&fx))
                    || ((0.435..0.565).contains(&fy) && (0.28..0.72).contains(&fx))
                    || ((0.63..0.76).contains(&fy) && (0.28..0.72).contains(&fx))
                    || ((0.24..0.50).contains(&fy) && (0.28..0.41).contains(&fx))
                    || ((0.50..0.76).contains(&fy) && (0.59..0.72).contains(&fx));
                if in_s {
                    c = [16, 20, 13, 255]; // near-black S
                }
                let i = (y * n + x) * 4;
                out[i..i + 4].copy_from_slice(&c);
            }
        }
        out
    }
    macroquad::miniquad::conf::Icon { small: px::<{ 16 * 16 * 4 }>(), medium: px::<{ 32 * 32 * 4 }>(), big: px::<{ 64 * 64 * 4 }>() }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconKind {
    Home, Compass, Grid, Server, Friends, Avatar, Play, Stop, Search, Gear,
    Plus, Trash, Copy, Undo, Redo, Move, Scale, Rotate, Cursor, Paint, Cube,
    Flag, Coin, Save, Folder, Close, Check, Chat, Menu, Pause, Star, Clock,
    Gamepad, Wrench, Layers, Sun, Eye, ChevronRight, ChevronLeft, Upload, Download, Bell, ThumbsUp,
}

/// One consistent icon set: 24-unit grid, rounded stroke style, drawn as
/// vector lines/shapes (no emoji, no font glyphs, no copied assets).
pub fn icon(kind: IconKind, cx: f32, cy: f32, size: f32, color: Color) {
    let u = size / 24.0;
    let t = (size * 0.095).max(1.7);
    let p = |x: f32, y: f32| vec2(cx + (x - 12.0) * u, cy + (y - 12.0) * u);
    let line = |a: (f32, f32), b: (f32, f32)| {
        let (a, b) = (p(a.0, a.1), p(b.0, b.1));
        draw_line(a.x, a.y, b.x, b.y, t, color);
        draw_circle(a.x, a.y, t / 2.0, color);
        draw_circle(b.x, b.y, t / 2.0, color);
    };
    let ring = |x: f32, y: f32, r: f32| {
        let c = p(x, y);
        draw_circle_lines(c.x, c.y, r * u, t, color);
    };
    let dot = |x: f32, y: f32, r: f32| {
        let c = p(x, y);
        draw_circle(c.x, c.y, r * u, color);
    };
    let tri = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
        draw_triangle(p(a.0, a.1), p(b.0, b.1), p(c.0, c.1), color);
    };
    match kind {
        IconKind::Home => { line((4.0, 11.0), (12.0, 4.0)); line((12.0, 4.0), (20.0, 11.0)); line((6.5, 9.5), (6.5, 20.0)); line((17.5, 9.5), (17.5, 20.0)); line((6.5, 20.0), (17.5, 20.0)); line((10.0, 20.0), (10.0, 14.5)); line((14.0, 20.0), (14.0, 14.5)); line((10.0, 14.5), (14.0, 14.5)); }
        IconKind::Compass => { ring(12.0, 12.0, 8.5); tri((15.5, 8.5), (13.2, 13.2), (8.5, 15.5)); dot(12.0, 12.0, 1.1); }
        IconKind::Grid => { for (x, y) in [(4.5, 4.5), (13.5, 4.5), (4.5, 13.5), (13.5, 13.5)] { rounded(cx + (x - 12.0) * u, cy + (y - 12.0) * u, 6.0 * u, 6.0 * u, 1.6 * u, color); } }
        IconKind::Server => { rounded_lines(cx - 8.0 * u, cy - 8.5 * u, 16.0 * u, 7.0 * u, 2.0 * u, color); rounded_lines(cx - 8.0 * u, cy + 1.5 * u, 16.0 * u, 7.0 * u, 2.0 * u, color); dot(7.0, 8.0, 1.3); dot(7.0, 18.0, 1.3); }
        IconKind::Friends => { ring(9.0, 8.5, 3.4); line((3.5, 20.0), (4.2, 15.5)); line((4.2, 15.5), (9.0, 13.8)); line((9.0, 13.8), (13.8, 15.5)); line((13.8, 15.5), (14.5, 20.0)); ring(17.0, 9.5, 2.6); line((16.5, 14.2), (20.0, 15.8)); line((20.0, 15.8), (20.5, 20.0)); }
        IconKind::Avatar => { ring(12.0, 8.0, 3.8); line((5.0, 20.5), (6.0, 15.8)); line((6.0, 15.8), (12.0, 14.2)); line((12.0, 14.2), (18.0, 15.8)); line((18.0, 15.8), (19.0, 20.5)); }
        IconKind::Play => { tri((8.0, 5.0), (8.0, 19.0), (19.5, 12.0)); }
        IconKind::Stop => { rounded(cx - 6.5 * u, cy - 6.5 * u, 13.0 * u, 13.0 * u, 2.0 * u, color); }
        IconKind::Search => { ring(10.5, 10.5, 6.0); line((15.0, 15.0), (20.5, 20.5)); }
        IconKind::Gear => { ring(12.0, 12.0, 3.2); for i in 0..8 { let a = i as f32 * std::f32::consts::FRAC_PI_4; line((12.0 + a.cos() * 5.6, 12.0 + a.sin() * 5.6), (12.0 + a.cos() * 8.6, 12.0 + a.sin() * 8.6)); } }
        IconKind::Plus => { line((12.0, 5.0), (12.0, 19.0)); line((5.0, 12.0), (19.0, 12.0)); }
        IconKind::Trash => { line((4.5, 6.5), (19.5, 6.5)); line((9.5, 6.5), (9.5, 4.0)); line((14.5, 6.5), (14.5, 4.0)); line((9.5, 4.0), (14.5, 4.0)); line((6.5, 6.5), (7.5, 20.0)); line((17.5, 6.5), (16.5, 20.0)); line((7.5, 20.0), (16.5, 20.0)); line((10.2, 10.0), (10.5, 16.5)); line((13.8, 10.0), (13.5, 16.5)); }
        IconKind::Copy => { rounded_lines(cx - 3.0 * u, cy - 8.5 * u, 11.5 * u, 13.0 * u, 2.0 * u, color); line((8.5, 8.5), (5.5, 8.5)); line((5.5, 8.5), (5.5, 18.0)); line((5.5, 18.0), (15.5, 18.0)); }
        IconKind::Undo => { line((8.5, 5.5), (4.5, 9.5)); line((4.5, 9.5), (8.5, 13.5)); line((4.5, 9.5), (14.0, 9.5)); line((14.0, 9.5), (18.5, 12.5)); line((18.5, 12.5), (18.5, 18.0)); line((18.5, 18.0), (10.0, 18.0)); }
        IconKind::Redo => { line((15.5, 5.5), (19.5, 9.5)); line((19.5, 9.5), (15.5, 13.5)); line((19.5, 9.5), (10.0, 9.5)); line((10.0, 9.5), (5.5, 12.5)); line((5.5, 12.5), (5.5, 18.0)); line((5.5, 18.0), (14.0, 18.0)); }
        IconKind::Move => { line((12.0, 3.5), (12.0, 20.5)); line((3.5, 12.0), (20.5, 12.0)); tri((12.0, 2.5), (9.2, 6.0), (14.8, 6.0)); tri((12.0, 21.5), (9.2, 18.0), (14.8, 18.0)); tri((2.5, 12.0), (6.0, 9.2), (6.0, 14.8)); tri((21.5, 12.0), (18.0, 9.2), (18.0, 14.8)); }
        IconKind::Scale => { line((9.0, 4.5), (4.5, 4.5)); line((4.5, 4.5), (4.5, 9.0)); line((15.0, 19.5), (19.5, 19.5)); line((19.5, 19.5), (19.5, 15.0)); line((4.5, 4.5), (19.5, 19.5)); }
        IconKind::Rotate => { for i in 0..14 { let a1 = -0.6 + i as f32 * 0.36; let a2 = a1 + 0.36; line((12.0 + a1.cos() * 7.6, 12.0 + a1.sin() * 7.6), (12.0 + a2.cos() * 7.6, 12.0 + a2.sin() * 7.6)); } tri((19.8, 5.2), (15.6, 5.8), (18.4, 9.2)); }
        IconKind::Cursor => { tri((6.5, 3.5), (6.5, 19.0), (11.0, 14.8)); tri((11.0, 14.8), (18.5, 14.8), (6.5, 3.5)); line((13.0, 15.5), (16.5, 20.5)); }
        IconKind::Paint => { line((15.5, 4.0), (20.0, 8.5)); line((14.0, 5.5), (8.0, 11.5)); line((16.0, 3.5), (20.5, 8.0)); tri((8.0, 11.5), (5.0, 18.5), (11.5, 15.0)); dot(5.2, 19.8, 1.5); }
        IconKind::Cube => { line((12.0, 3.5), (20.0, 8.0)); line((20.0, 8.0), (20.0, 16.5)); line((20.0, 16.5), (12.0, 21.0)); line((12.0, 21.0), (4.0, 16.5)); line((4.0, 16.5), (4.0, 8.0)); line((4.0, 8.0), (12.0, 3.5)); line((4.0, 8.0), (12.0, 12.2)); line((20.0, 8.0), (12.0, 12.2)); line((12.0, 12.2), (12.0, 21.0)); }
        IconKind::Flag => { line((6.0, 21.5), (6.0, 3.5)); tri((6.0, 4.0), (6.0, 12.0), (18.5, 8.0)); }
        IconKind::Coin => { ring(12.0, 12.0, 8.2); ring(12.0, 12.0, 4.6); }
        IconKind::Save => { line((5.0, 4.0), (16.0, 4.0)); line((16.0, 4.0), (19.5, 7.5)); line((19.5, 7.5), (19.5, 20.0)); line((19.5, 20.0), (5.0, 20.0)); line((5.0, 20.0), (5.0, 4.0)); rounded(cx - 4.5 * u, cy - 8.0 * u, 9.0 * u, 6.0 * u, 1.0 * u, color); rounded_lines(cx - 5.5 * u, cy + 2.5 * u, 11.0 * u, 6.0 * u, 1.0 * u, color); }
        IconKind::Folder => { line((3.5, 7.0), (9.5, 7.0)); line((9.5, 7.0), (12.0, 9.5)); line((12.0, 9.5), (20.5, 9.5)); line((20.5, 9.5), (20.5, 18.5)); line((20.5, 18.5), (3.5, 18.5)); line((3.5, 18.5), (3.5, 7.0)); }
        IconKind::Close => { line((6.0, 6.0), (18.0, 18.0)); line((18.0, 6.0), (6.0, 18.0)); }
        IconKind::Check => { line((4.5, 12.5), (9.5, 17.5)); line((9.5, 17.5), (19.5, 6.5)); }
        IconKind::Chat => { rounded_lines(cx - 8.5 * u, cy - 7.5 * u, 17.0 * u, 12.0 * u, 3.5 * u, color); tri((8.0, 16.0), (8.0, 20.5), (13.0, 16.0)); dot(8.5, 10.5, 1.2); dot(12.0, 10.5, 1.2); dot(15.5, 10.5, 1.2); }
        IconKind::Menu => { line((4.5, 7.0), (19.5, 7.0)); line((4.5, 12.0), (19.5, 12.0)); line((4.5, 17.0), (19.5, 17.0)); }
        IconKind::Pause => { rounded(cx - 6.0 * u, cy - 7.5 * u, 4.2 * u, 15.0 * u, 1.4 * u, color); rounded(cx + 1.8 * u, cy - 7.5 * u, 4.2 * u, 15.0 * u, 1.4 * u, color); }
        IconKind::Star => { for i in 0..5 { let a1 = -std::f32::consts::FRAC_PI_2 + i as f32 * 1.2566; let a2 = a1 + 0.6283; let a3 = a1 + 1.2566; line((12.0 + a1.cos() * 8.6, 12.0 + a1.sin() * 8.6), (12.0 + a2.cos() * 3.7, 12.0 + a2.sin() * 3.7)); line((12.0 + a2.cos() * 3.7, 12.0 + a2.sin() * 3.7), (12.0 + a3.cos() * 8.6, 12.0 + a3.sin() * 8.6)); } }
        IconKind::Clock => { ring(12.0, 12.0, 8.5); line((12.0, 7.0), (12.0, 12.5)); line((12.0, 12.5), (16.0, 14.5)); }
        IconKind::Gamepad => { rounded_lines(cx - 9.5 * u, cy - 5.5 * u, 19.0 * u, 11.5 * u, 5.5 * u, color); line((7.5, 9.5), (7.5, 14.5)); line((5.0, 12.0), (10.0, 12.0)); dot(15.8, 10.0, 1.25); dot(18.2, 13.2, 1.25); }
        IconKind::Wrench => { ring(15.5, 8.5, 4.6); line((12.2, 11.8), (4.5, 19.5)); line((6.5, 21.0), (3.5, 18.0)); }
        IconKind::Layers => { line((12.0, 4.0), (20.5, 8.5)); line((20.5, 8.5), (12.0, 13.0)); line((12.0, 13.0), (3.5, 8.5)); line((3.5, 8.5), (12.0, 4.0)); line((4.5, 13.0), (12.0, 17.0)); line((12.0, 17.0), (19.5, 13.0)); line((4.5, 17.0), (12.0, 21.0)); line((12.0, 21.0), (19.5, 17.0)); }
        IconKind::Sun => { ring(12.0, 12.0, 4.2); for i in 0..8 { let a = i as f32 * std::f32::consts::FRAC_PI_4; line((12.0 + a.cos() * 6.4, 12.0 + a.sin() * 6.4), (12.0 + a.cos() * 9.0, 12.0 + a.sin() * 9.0)); } }
        IconKind::Eye => { line((3.0, 12.0), (7.5, 6.5)); line((7.5, 6.5), (16.5, 6.5)); line((16.5, 6.5), (21.0, 12.0)); line((21.0, 12.0), (16.5, 17.5)); line((16.5, 17.5), (7.5, 17.5)); line((7.5, 17.5), (3.0, 12.0)); ring(12.0, 12.0, 3.2); }
        IconKind::ChevronRight => { line((9.0, 5.0), (16.0, 12.0)); line((16.0, 12.0), (9.0, 19.0)); }
        IconKind::ChevronLeft => { line((15.0, 5.0), (8.0, 12.0)); line((8.0, 12.0), (15.0, 19.0)); }
        IconKind::Upload => { line((12.0, 16.5), (12.0, 5.0)); line((6.5, 10.5), (12.0, 5.0)); line((12.0, 5.0), (17.5, 10.5)); line((4.5, 20.0), (19.5, 20.0)); }
        IconKind::Bell => { line((6.0, 16.5), (6.0, 10.0)); line((6.0, 10.0), (9.0, 5.5)); line((9.0, 5.5), (15.0, 5.5)); line((15.0, 5.5), (18.0, 10.0)); line((18.0, 10.0), (18.0, 16.5)); line((4.5, 16.5), (19.5, 16.5)); line((10.0, 19.5), (14.0, 19.5)); }
        IconKind::ThumbsUp => { line((7.0, 11.0), (7.0, 20.0)); line((7.0, 20.0), (17.5, 20.0)); line((17.5, 20.0), (19.5, 11.5)); line((19.5, 11.5), (12.5, 11.5)); line((12.5, 11.5), (13.5, 5.0)); line((13.5, 5.0), (10.5, 5.5)); line((10.5, 5.5), (7.0, 11.0)); rounded(cx - 8.5 * u, cy - 1.0 * u, 3.4 * u, 9.0 * u, 1.0 * u, color); }
        IconKind::Download => { line((12.0, 4.5), (12.0, 15.5)); line((6.5, 10.5), (12.0, 15.5)); line((12.0, 15.5), (17.5, 10.5)); line((4.5, 20.0), (19.5, 20.0)); }
    }
}

/// Button with icon + label (icon left of centered label group).
pub fn button_icon(x: f32, y: f32, w: f32, h: f32, kind: IconKind, label: &str, accent: bool) -> bool {
    button_icon_color(x, y, w, h, kind, label, accent, None)
}

pub fn button_icon_color(x: f32, y: f32, w: f32, h: f32, kind: IconKind, label: &str, accent: bool, bg_override: Option<Color>) -> bool {
    let hov = hovered(x, y, w, h);
    let down = hov && is_mouse_button_down(MouseButton::Left);
    let (ht, pt) = control_anim(x, y, w, h, label, hov, down);
    let scale = if w <= 220.0 { 1.0 - 0.03 * pt } else { 1.0 };
    let (bw, bh) = (w * scale, h * scale);
    let (bx, by) = (x + (w - bw) / 2.0, y + (h - bh) / 2.0);
    let base = bg_override.unwrap_or(if accent { ACCENT } else { GLASS });
    let hover_c = if bg_override == Some(PLAY_GREEN) { PLAY_GREEN_HOVER } else if bg_override == Some(DANGER) { Color::new(0.86, 0.24, 0.24, 1.0) } else if accent { ACCENT_HOVER } else { GLASS_HOVER };
    let mut bg = lerp_color(base, hover_c, ht);
    if pt > 0.0 { bg = lerp_color(bg, INK, 0.16 * pt); }
    let r = (bh / 2.0).min(11.0);
    rounded(bx, by, bw, bh, r, bg);
    if !accent && bg_override.is_none() { rounded_lines(bx, by, bw, bh, r, BORDER); }
    let fg = if bg_override == Some(PLAY_GREEN) || (accent && bg_override.is_none()) { ON_ACCENT } else { TEXT };
    let mut size = if h >= 48.0 { 22.0 } else if h >= 40.0 { 20.0 } else { 17.0 };
    let icon_s = (h * 0.52).min(26.0);
    while size > 12.0 && text_width(label, size) + icon_s + 22.0 > w {
        size -= 1.0;
    }
    let tw = text_width(label, size);
    let group = icon_s + 8.0 + tw;
    let gx = x + (w - group) / 2.0;
    icon(kind, gx + icon_s / 2.0, y + h / 2.0, icon_s, fg);
    draw_t(label, gx + icon_s + 8.0, y + h / 2.0 + size * 0.36, size, fg);
    click_in(x, y, w, h)
}

/// Big pistachio Play pill with near-black text.
pub fn play_button(x: f32, y: f32, w: f32, h: f32, label: &str) -> bool {
    button_icon_color(x, y, w, h, IconKind::Play, label, true, Some(PLAY_GREEN))
}

pub fn nav_item_icon(x: f32, y: f32, w: f32, kind: IconKind, label: &str, active: bool) -> bool {
    let h = 46.0;
    let hov = hovered(x, y, w, h);
    if active {
        rounded(x, y, w, h, 12.0, Color::new(0.122, 0.122, 0.122, 1.0));
    } else if hov {
        rounded(x, y, w, h, 12.0, GLASS);
    }
    let c = if active { TEXT } else { MUTED };
    icon(kind, x + 26.0, y + h / 2.0, 23.0, c);
    draw_t(label, x + 46.0, y + h / 2.0 + 7.0, 20.0, c);
    click_in(x, y, w, h)
}

/// Mini blocky avatar (head/torso/arms/legs + hat) in the player's colors.
pub fn avatar_mini(cx: f32, top: f32, scale: f32, av: &crate::avatar::Avatar) {
    let c = |rgb: [u8; 3]| Color::from_rgba(rgb[0], rgb[1], rgb[2], 255);
    let u = scale;
    let shade = |rgb: [u8; 3], f: f32| Color::from_rgba((rgb[0] as f32 * f) as u8, (rgb[1] as f32 * f) as u8, (rgb[2] as f32 * f) as u8, 255);
    // legs (right leg shaded for depth)
    rounded(cx - 0.52 * u, top + 2.62 * u, 0.46 * u, 1.0 * u, 0.08 * u, c(av.pants));
    rounded(cx + 0.06 * u, top + 2.62 * u, 0.46 * u, 1.0 * u, 0.08 * u, shade(av.pants, 0.78));
    // torso + arms
    rounded(cx - 0.58 * u, top + 1.52 * u, 1.16 * u, 1.14 * u, 0.10 * u, c(av.shirt));
    rounded(cx + 0.20 * u, top + 1.52 * u, 0.38 * u, 1.14 * u, 0.10 * u, shade(av.shirt, 0.80));
    rounded(cx - 0.98 * u, top + 1.52 * u, 0.36 * u, 1.08 * u, 0.09 * u, c(av.skin));
    rounded(cx + 0.62 * u, top + 1.52 * u, 0.36 * u, 1.08 * u, 0.09 * u, shade(av.skin, 0.82));
    // head + face
    rounded(cx - 0.47 * u, top + 0.52 * u, 0.94 * u, 0.98 * u, 0.14 * u, c(av.skin));
    rounded(cx + 0.16 * u, top + 0.52 * u, 0.31 * u, 0.98 * u, 0.14 * u, shade(av.skin, 0.86));
    let ink = Color::from_rgba(25, 25, 35, 255);
    draw_circle(cx - 0.20 * u, top + 0.98 * u, 0.075 * u, ink);
    draw_circle(cx + 0.20 * u, top + 0.98 * u, 0.075 * u, ink);
    draw_line(cx - 0.16 * u, top + 1.28 * u, cx + 0.16 * u, top + 1.28 * u, (0.07 * u).max(1.5), ink);
    match av.hat {
        crate::avatar::HatStyle::Cap => {
            rounded(cx - 0.52 * u, top + 0.30 * u, 1.04 * u, 0.28 * u, 0.10 * u, c(av.hat_color));
            rounded(cx - 0.52 * u, top + 0.52 * u, 1.30 * u, 0.11 * u, 0.05 * u, shade(av.hat_color, 0.85));
        }
        crate::avatar::HatStyle::None => {}
        crate::avatar::HatStyle::Crown => {
            rounded(cx - 0.52 * u, top + 0.28 * u, 1.04 * u, 0.30 * u, 0.06 * u, c(av.hat_color));
            for i in 0..3 {
                draw_triangle(vec2(cx - 0.52 * u + i as f32 * 0.36 * u, top + 0.30 * u), vec2(cx - 0.16 * u + i as f32 * 0.36 * u, top + 0.30 * u), vec2(cx - 0.34 * u + i as f32 * 0.36 * u, top - 0.02 * u), c(av.hat_color));
            }
        }
        crate::avatar::HatStyle::Party => {
            draw_triangle(vec2(cx - 0.47 * u, top + 0.56 * u), vec2(cx + 0.47 * u, top + 0.56 * u), vec2(cx, top - 0.52 * u), c(av.hat_color));
            draw_circle(cx, top - 0.52 * u, 0.14 * u, WHITE);
        }
    }
}

/// Avatar in a rounded tile (friends/profile rows) with online dot.
pub fn avatar_tile(x: f32, y: f32, size: f32, av: &crate::avatar::Avatar, online: Option<bool>) {
    rounded(x, y, size, size, size * 0.24, PANEL2);
    halftone_rect(x + 3.0, y + 3.0, size - 6.0, size - 6.0, ACCENT, 0.10);
    rounded_lines(x, y, size, size, size * 0.24, BORDER);
    avatar_mini(x + size / 2.0, y + size * 0.10, size * 0.24, av);
    if let Some(on) = online {
        draw_circle(x + size - 5.0, y + size - 5.0, 7.0, BG);
        draw_circle(x + size - 5.0, y + size - 5.0, 5.0, if on { GREEN } else { Color::new(0.45, 0.48, 0.55, 1.0) });
    }
}

/// Rich generated game art: sky, sun, clouds, floating blocky islands,
/// trees, coins, flag, avatar. Deterministic per game name. Used when we
/// don't have the place data (online games); local games get a real 3D
/// preview via `place_thumb`.
pub fn game_art(x: f32, y: f32, w: f32, h: f32, seed_name: &str) {
    let hash = hash_str(seed_name);
    let skies: [(Color, Color, Color); 5] = [
        (Color::new(0.35, 0.65, 0.98, 1.0), Color::new(0.65, 0.85, 1.0, 1.0), Color::new(0.37, 0.78, 0.43, 1.0)),
        (Color::new(0.98, 0.55, 0.30, 1.0), Color::new(0.99, 0.80, 0.45, 1.0), Color::new(0.45, 0.72, 0.38, 1.0)),
        (Color::new(0.16, 0.20, 0.45, 1.0), Color::new(0.38, 0.35, 0.72, 1.0), Color::new(0.30, 0.62, 0.45, 1.0)),
        (Color::new(0.20, 0.75, 0.85, 1.0), Color::new(0.70, 0.95, 0.90, 1.0), Color::new(0.95, 0.80, 0.45, 1.0)),
        (Color::new(0.20, 0.35, 0.18, 1.0), Color::new(0.86, 0.96, 0.79, 1.0), Color::new(0.40, 0.80, 0.55, 1.0)),
    ];
    let (sky1, sky2, grass) = skies[(hash % 5) as usize];
    let bands = 16;
    for i in 0..bands {
        let t = i as f32 / bands as f32;
        draw_rectangle(x, y + t * h, w, h / bands as f32 + 1.0, lerp_color(sky1, sky2, t));
    }
    let mut rng = hash ^ 0x9e3779b9;
    let mut rnd = move || { rng = rng.wrapping_mul(1103515245).wrapping_add(12345); ((rng >> 9) % 1000) as f32 / 1000.0 };
    // sun + clouds
    let sun_x = x + w * (0.16 + rnd() * 0.62);
    draw_circle(sun_x, y + h * 0.24, h * 0.17, Color::new(1.0, 0.92, 0.55, 0.35));
    draw_circle(sun_x, y + h * 0.24, h * 0.11, Color::new(1.0, 0.95, 0.70, 1.0));
    for _ in 0..3 {
        let s = h * (0.07 + rnd() * 0.05);
        let (clx, cly) = ((x + s * 1.9 + rnd() * (w - s * 4.2).max(1.0)), y + h * (0.10 + rnd() * 0.25));
        for (ox, r) in [(0.0, 1.0), (1.1, 0.75), (-1.0, 0.7)] {
            draw_circle(clx + ox * s, cly, s * r, Color::new(1.0, 1.0, 1.0, 0.88));
        }
    }
    // distant island silhouettes
    for i in 0..3 {
        let iw = w * (0.22 + rnd() * 0.16);
        let ix = x + rnd() * (w - iw);
        let iy = y + h * (0.34 + i as f32 * 0.10);
        let c = lerp_color(sky2, grass, 0.45);
        draw_triangle(vec2(ix, iy), vec2(ix + iw, iy), vec2(ix + iw / 2.0, iy + h * 0.16), Color::new(c.r, c.g, c.b, 0.75));
        rounded(ix, iy - h * 0.035, iw, h * 0.07, h * 0.03, Color::new(c.r, c.g, c.b, 0.9));
    }
    // main blocky island: grass top + dirt underside (isometric-ish)
    let gy = y + h * 0.68;
    let dirt = Color::new(0.55, 0.38, 0.24, 1.0);
    draw_triangle(vec2(x + w * 0.08, gy), vec2(x + w * 0.92, gy), vec2(x + w * 0.50, y + h * 1.02), dirt);
    draw_triangle(vec2(x + w * 0.50, gy), vec2(x + w * 0.92, gy), vec2(x + w * 0.50, y + h * 1.02), lerp_color(dirt, INK, 0.25));
    draw_triangle(vec2(x + w * 0.08, gy), vec2(x + w * 0.50, gy - h * 0.13), vec2(x + w * 0.92, gy), grass);
    draw_triangle(vec2(x + w * 0.08, gy), vec2(x + w * 0.92, gy), vec2(x + w * 0.50, gy + h * 0.10), lerp_color(grass, INK, 0.12));
    // blocky steps up the island
    let step_cols = [Color::new(0.98, 0.75, 0.14, 1.0), Color::new(0.98, 0.45, 0.09, 1.0), Color::new(0.93, 0.28, 0.60, 1.0)];
    for i in 0..3 {
        let sx = x + w * (0.30 + i as f32 * 0.13);
        let sy = gy - h * (0.10 + i as f32 * 0.11);
        let sw2 = w * 0.13;
        rounded(sx, sy, sw2, h * 0.09, 3.0, step_cols[i]);
        rounded(sx, sy, sw2, h * 0.035, 3.0, lerp_color(step_cols[i], WHITE, 0.35));
    }
    // tree
    let tx = x + w * 0.20;
    draw_rectangle(tx - 2.0, gy - h * 0.24, 5.0, h * 0.20, Color::new(0.45, 0.30, 0.18, 1.0));
    rounded(tx - h * 0.13, gy - h * 0.46, h * 0.26, h * 0.26, h * 0.06, Color::new(0.20, 0.66, 0.33, 1.0));
    rounded(tx - h * 0.13, gy - h * 0.46, h * 0.26, h * 0.10, h * 0.06, Color::new(0.32, 0.80, 0.42, 1.0));
    // coins + flag + avatar
    for i in 0..3 {
        let cxx = x + w * (0.36 + i as f32 * 0.13);
        let cyy = gy - h * (0.24 + i as f32 * 0.11);
        draw_circle(cxx, cyy, h * 0.045, Color::new(0.98, 0.80, 0.08, 1.0));
        draw_circle_lines(cxx, cyy, h * 0.045, 2.0, Color::new(0.85, 0.62, 0.05, 1.0));
    }
    let fx = x + w * 0.78;
    draw_line(fx, gy - h * 0.05, fx, gy - h * 0.42, 3.0, WHITE);
    draw_triangle(vec2(fx, gy - h * 0.42), vec2(fx, gy - h * 0.26), vec2(fx + w * 0.11, gy - h * 0.34), Color::new(0.98, 0.45, 0.09, 1.0));
    let av = crate::avatar::Avatar::default();
    avatar_mini(x + w * 0.60, gy - h * 0.52, h * 0.115, &av);
    // halftone-dot treatment over the generated art + original S mark
    halftone_rect(x, y, w, h, Color::new(0.0, 0.0, 0.0, 1.0), 0.16);
    halftone(x + w * 0.80, y + h * 0.20, w * 0.17, h * 0.18, Color::new(1.0, 1.0, 1.0, 1.0));
    if w >= 90.0 {
        logo(x + 10.0, y + 10.0, (w * 0.16).min(30.0));
    }
    rounded_lines(x, y, w, h, 12.0, Color::new(1.0, 1.0, 1.0, 0.12));
}

thread_local! {
    static THUMBS: RefCell<HashMap<String, RenderTarget>> = RefCell::new(HashMap::new());
}

/// REAL 3D preview of a place, rendered once to a texture and cached.
/// Falls back to generated art for empty places.
pub fn place_thumb(x: f32, y: f32, w: f32, h: f32, place: &crate::model::Place) {
    if place.blocks.is_empty() {
        game_art(x, y, w, h, &place.name);
        return;
    }
    let key = format!("{}:{}", place.name, place.blocks.len());
    let tex = THUMBS.with(|t| {
        let mut map = t.borrow_mut();
        if map.len() > 24 { map.clear(); }
        if !map.contains_key(&key) {
            let rt = render_target(384, 384);
            rt.texture.set_filter(FilterMode::Linear);
            // frame the whole place
            let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]);
            for b in &place.blocks {
                for i in 0..3 {
                    mn[i] = mn[i].min(b.pos[i] - b.size[i] / 2.0);
                    mx[i] = mx[i].max(b.pos[i] + b.size[i] / 2.0);
                }
            }
            let center = vec3((mn[0] + mx[0]) / 2.0, (mn[1] + mx[1]) / 2.0, (mn[2] + mx[2]) / 2.0);
            let span = ((mx[0] - mn[0]).max(mx[2] - mn[2])).max(10.0);
            let dist = span * 0.50 + 8.0;
            let eye = center + vec3(dist * 0.82, dist * 0.55, dist * 0.52);
            set_camera(&Camera3D {
                position: eye,
                target: center,
                up: vec3(0.0, 1.0, 0.0),
                fovy: 55.0f32.to_radians(),
                aspect: Some(1.0),
                render_target: Some(rt.clone()),
                ..Default::default()
            });
            clear_background(crate::render::sky_color(place));
            crate::render::draw_place(place, 0.8, None, None);
            set_default_camera();
            map.insert(key.clone(), rt);
        }
        map.get(&key).map(|rt| rt.texture.clone())
    });
    match tex {
        Some(t) => {
            draw_texture_ex(&t, x, y, WHITE, DrawTextureParams {
                dest_size: Some(vec2(w, h)),
                flip_y: true,
                ..Default::default()
            });
            halftone_rect(x, y, w, h, Color::new(0.0, 0.0, 0.0, 1.0), 0.10);
            corner_cut(x, y, w, h, 12.0, PANEL, PANEL);
        }
        None => game_art(x, y, w, h, &place.name),
    }
}

// ---------- player theme (Liner black/pistachio; L_* names kept) ----------
pub const L_BG: Color = BG;
pub const L_CARD: Color = SIDEBAR;
pub const L_TEXT: Color = TEXT;
pub const L_MUTED: Color = MUTED;
pub const L_BORDER: Color = BORDER;
pub const L_HOVER: Color = GLASS_HOVER;
pub const L_FIELD: Color = CARD;
pub const L_TEAL: Color = ACCENT2;

pub fn panel_light(x: f32, y: f32, w: f32, h: f32) {
    rounded(x, y, w, h, 16.0, CARD);
    rounded_lines(x, y, w, h, 16.0, BORDER);
}

pub fn button_light(x: f32, y: f32, w: f32, h: f32, label: &str, accent: bool) -> bool {
    button_light_icon(x, y, w, h, None, label, accent)
}

pub fn button_light_icon(x: f32, y: f32, w: f32, h: f32, kind: Option<IconKind>, label: &str, accent: bool) -> bool {
    let hov = hovered(x, y, w, h);
    let down = hov && is_mouse_button_down(MouseButton::Left);
    let (ht, pt) = control_anim(x, y, w, h, label, hov, down);
    let scale = if w <= 220.0 { 1.0 - 0.03 * pt } else { 1.0 };
    let (bw, bh) = (w * scale, h * scale);
    let (bx, by) = (x + (w - bw) / 2.0, y + (h - bh) / 2.0);
    let (base, hover_c, fg) = if accent {
        (ACCENT, ACCENT_HOVER, ON_ACCENT)
    } else {
        (GLASS, GLASS_HOVER, L_TEXT)
    };
    let mut bg = lerp_color(base, hover_c, ht);
    if pt > 0.0 { bg = lerp_color(bg, INK, 0.10 * pt); }
    let r = (bh / 2.0).min(11.0);
    rounded(bx, by, bw, bh, r, bg);
    if !accent { rounded_lines(bx, by, bw, bh, r, L_BORDER); }
    let mut size = if h >= 48.0 { 21.0 } else if h >= 40.0 { 19.0 } else { 16.0 };
    let icon_s = if kind.is_some() { (h * 0.5).min(24.0) } else { 0.0 };
    while size > 12.0 && text_width(label, size) + icon_s + 20.0 > w {
        size -= 1.0;
    }
    let tw = text_width(label, size);
    let group = if kind.is_some() { icon_s + 8.0 + tw } else { tw };
    let gx = x + (w - group) / 2.0;
    if let Some(k) = kind {
        icon(k, gx + icon_s / 2.0, y + h / 2.0, icon_s, fg);
    }
    draw_t(label, gx + if kind.is_some() { icon_s + 8.0 } else { 0.0 }, y + h / 2.0 + size * 0.36, size, fg);
    click_in(x, y, w, h)
}

pub fn text_field_light(x: f32, y: f32, w: f32, h: f32, value: &str, hint: &str, focused: bool) -> bool {
    text_field_light_icon(x, y, w, h, value, hint, focused, Some(IconKind::Search))
}

pub fn text_field_light_plain(x: f32, y: f32, w: f32, h: f32, value: &str, hint: &str, focused: bool) -> bool {
    text_field_light_icon(x, y, w, h, value, hint, focused, None)
}

fn text_field_light_icon(x: f32, y: f32, w: f32, h: f32, value: &str, hint: &str, focused: bool, kind: Option<IconKind>) -> bool {
    let r = if kind.is_some() { (h / 2.0).min(22.0) } else { 11.0 };
    rounded(x, y, w, h, r, L_FIELD);
    rounded_lines(x, y, w, h, r, if focused { ACCENT2 } else { L_BORDER });
    if focused {
        rounded_lines(x - 2.0, y - 2.0, w + 4.0, h + 4.0, r + 2.0, Color::new(0.769, 0.910, 0.659, 0.45));
    }
    let pad = if kind.is_some() { 44.0 } else { 16.0 };
    if let Some(k) = kind {
        icon(k, x + 24.0, y + h / 2.0, 19.0, L_MUTED);
    }
    let mut shown = value.to_string();
    while shown.len() > 1 && text_width(&shown, 18.0) > w - pad - 20.0 {
        shown.remove(0);
    }
    if value.is_empty() {
        draw_t(hint, x + pad, y + h / 2.0 + 6.5, 18.0, L_MUTED);
    } else {
        draw_t(&shown, x + pad, y + h / 2.0 + 6.5, 18.0, L_TEXT);
    }
    if focused && (get_time() * 2.0) as i64 % 2 == 0 {
        let tw = text_width(&shown, 18.0);
        draw_rectangle(x + pad + 2.0 + tw, y + 10.0, 2.0, h - 20.0, ACCENT);
    }
    click_in(x, y, w, h)
}

/// Generated art rendered ONCE to a texture, reused every frame (60 FPS:
/// no re-drawing ~60 shapes per card per frame).
pub fn game_art_cached(x: f32, y: f32, w: f32, h: f32, seed_name: &str) {
    let key = format!("art:{seed_name}");
    let tex = THUMBS.with(|t| {
        let mut map = t.borrow_mut();
        if map.len() > 40 { map.clear(); }
        if !map.contains_key(&key) {
            let rt = render_target(320, 320);
            rt.texture.set_filter(FilterMode::Linear);
            set_camera(&Camera2D {
                zoom: vec2(2.0 / 320.0, 2.0 / 320.0),
                target: vec2(160.0, 160.0),
                render_target: Some(rt.clone()),
                ..Default::default()
            });
            clear_background(WHITE);
            game_art(0.0, 0.0, 320.0, 320.0, seed_name);
            set_default_camera();
            map.insert(key.clone(), rt);
        }
        map.get(&key).map(|rt| rt.texture.clone())
    });
    match tex {
        Some(t) => {
            draw_texture_ex(&t, x, y, WHITE, DrawTextureParams {
                dest_size: Some(vec2(w, h)),
                ..Default::default()
            });
            corner_cut(x, y, w, h, 12.0, PANEL, PANEL);
        }
        None => game_art(x, y, w, h, seed_name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn b64_round_trip() {
        assert_eq!(b64_decode("aGVsbG8="), b"hello");
        assert_eq!(b64_decode("U293YQ=="), b"Sowa");
        let font = b64_decode(include_str!("../assets/Inter-Regular.ttf.b64"));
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

// ---------- details: keycaps, command palette, Sowas coin ----------

/// Keyboard hint chip, e.g. keycap(x, y, "Ctrl K") -> width used.
pub fn keycap(x: f32, y: f32, label: &str) -> f32 {
    let tw = text_width(label, 12.0);
    let w = tw + 14.0;
    rounded(x, y, w, 20.0, 6.0, GLASS);
    rounded_lines(x, y, w, 20.0, 5.0, BORDER);
    draw_rectangle(x + 3.0, y + 18.0, w - 6.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.10));
    draw_t(label, x + 7.0, y + 14.5, 12.0, MUTED);
    w
}

/// Sowas coin: gold disc, inner ring, S notch. Returns nothing.
pub fn coin_icon(cx: f32, cy: f32, r: f32) {
    draw_circle(cx, cy, r, GOLD);
    draw_circle_lines(cx, cy, r * 0.72, (r * 0.14).max(1.2), Color::new(0.72, 0.49, 0.05, 1.0));
    let fs = r * 1.15;
    let tw = text_width("S", fs);
    draw_t("S", cx - tw / 2.0, cy + fs * 0.36, fs, Color::new(0.45, 0.30, 0.02, 1.0));
}

/// Balance pill for the top bar. Click -> true (open wallet/shop).
pub fn balance_pill(x: f32, y: f32, balance: i64) -> bool {
    let label = format!("{balance}");
    let w = 44.0 + text_width(&label, 16.0);
    let hov = hovered(x, y, w, 36.0);
    rounded(x, y, w, 36.0, 12.0, if hov { GLASS_HOVER } else { GLASS });
    rounded_lines(x, y, w, 36.0, 12.0, BORDER);
    coin_icon(x + 20.0, y + 18.0, 11.0);
    draw_t(&label, x + 38.0, y + 24.0, 16.0, TEXT);
    click_in(x, y, w, 36.0)
}

pub fn balance_pill_width(balance: i64) -> f32 {
    44.0 + text_width(&format!("{balance}"), 16.0)
}

/// Ctrl+K command palette state (shared by player + Studios).
#[derive(Default)]
pub struct Palette {
    pub open: bool,
    pub query: String,
    pub sel: usize,
}

impl Palette {
    /// Toggle on Ctrl+K. Returns true if it consumed the key.
    pub fn handle_toggle(&mut self) -> bool {
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        if ctrl && is_key_pressed(KeyCode::K) {
            self.open = !self.open;
            self.query.clear();
            self.sel = 0;
            return true;
        }
        false
    }

    /// Draw overlay; items = (label, hint). Returns chosen index on
    /// Enter/click, None otherwise. Esc closes. Instant (keyboard-first: no
    /// entrance animation on keyboard-driven UI).
    pub fn draw(&mut self, items: &[(&str, &str)]) -> Option<usize> {
        if !self.open {
            return None;
        }
        if is_key_pressed(KeyCode::Escape) {
            self.open = false;
            return None;
        }
        edit_text(&mut self.query, 40);
        let q = self.query.to_lowercase();
        let filtered: Vec<usize> = items
            .iter()
            .enumerate()
            .filter(|(_, (label, _))| q.is_empty() || label.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect();
        if self.sel >= filtered.len() {
            self.sel = filtered.len().saturating_sub(1);
        }
        if is_key_pressed(KeyCode::Down) && !filtered.is_empty() {
            self.sel = (self.sel + 1) % filtered.len();
        }
        if is_key_pressed(KeyCode::Up) && !filtered.is_empty() {
            self.sel = (self.sel + filtered.len() - 1) % filtered.len();
        }
        let (sw, sh) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
        let w = 560.0f32.min(sw - 48.0);
        let x = (sw - w) / 2.0;
        let rows = filtered.len().min(12);
        let h = 58.0 + rows as f32 * 40.0 + 14.0;
        let y = (sh * 0.16).min(sh - h - 24.0);
        rounded(x, y + 12.0, w, h, 16.0, Color::new(0.0, 0.0, 0.0, 0.55));
        rounded(x, y, w, h, 16.0, CARD);
        rounded_lines(x, y, w, h, 16.0, Color::new(1.0, 1.0, 1.0, 0.10));
        icon(IconKind::Search, x + 28.0, y + 29.0, 19.0, MUTED);
        if self.query.is_empty() {
            draw_t("Type a command or search...", x + 48.0, y + 36.0, 17.0, FAINT);
        } else {
            draw_t(&self.query.clone(), x + 48.0, y + 36.0, 17.0, TEXT);
        }
        keycap(x + w - 76.0, y + 19.0, "esc");
        draw_rectangle(x, y + 58.0, w, 1.0, BORDER);
        let mut chosen = None;
        if filtered.is_empty() {
            draw_t("No results", x + 20.0, y + 92.0, 16.0, MUTED);
        }
        for (row, &idx) in filtered.iter().take(12).enumerate() {
            let ry = y + 66.0 + row as f32 * 40.0;
            let active = row == self.sel;
            if active {
                rounded(x + 8.0, ry, w - 16.0, 36.0, 10.0, Color::new(0.145, 0.145, 0.145, 1.0));
                draw_circle(x + 20.0, ry + 18.0, 3.5, ACCENT);
            } else if hovered(x + 8.0, ry, w - 16.0, 36.0) {
                rounded(x + 8.0, ry, w - 16.0, 36.0, 10.0, L_HOVER);
                self.sel = row;
            }
            draw_t(items[idx].0, x + 32.0, ry + 24.0, 16.0, if active { TEXT } else { MUTED });
            let hint = items[idx].1;
            if !hint.is_empty() {
                let hw = text_width(hint, 13.0);
                draw_t(hint, x + w - 20.0 - hw, ry + 23.0, 13.0, FAINT);
            }
            if click_in(x + 8.0, ry, w - 16.0, 36.0) {
                chosen = Some(idx);
            }
        }
        if is_key_pressed(KeyCode::Enter) && !filtered.is_empty() {
            chosen = Some(filtered[self.sel]);
        }
        if chosen.is_some() {
            self.open = false;
        }
        // click outside closes
        if is_mouse_button_pressed(MouseButton::Left) && !hovered(x, y, w, h) {
            self.open = false;
        }
        chosen
    }
}
