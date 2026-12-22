use macroquad::prelude::*;

pub const INK: Color = Color::new(0.09, 0.10, 0.16, 1.0);
pub const PANEL: Color = Color::new(0.13, 0.15, 0.24, 0.96);
pub const PANEL2: Color = Color::new(0.18, 0.20, 0.32, 1.0);
pub const ACCENT: Color = Color::new(0.98, 0.55, 0.16, 1.0); // warm orange
pub const ACCENT2: Color = Color::new(0.16, 0.83, 0.75, 1.0); // teal
pub const TEXT: Color = Color::new(0.96, 0.97, 1.0, 1.0);
pub const MUTED: Color = Color::new(0.66, 0.70, 0.82, 1.0);

pub fn panel(x: f32, y: f32, w: f32, h: f32) {
    draw_rectangle(x + 3.0, y + 4.0, w, h, Color::new(0.0, 0.0, 0.0, 0.35));
    draw_rectangle(x, y, w, h, PANEL);
    draw_rectangle_lines(x, y, w, h, 2.0, Color::new(1.0, 1.0, 1.0, 0.14));
}

pub fn hovered(x: f32, y: f32, w: f32, h: f32) -> bool {
    let (mx, my) = mouse_position();
    mx >= x && mx <= x + w && my >= y && my <= y + h
}

/// Button; returns true on click release inside.
pub fn button(x: f32, y: f32, w: f32, h: f32, label: &str, accent: bool) -> bool {
    let hov = hovered(x, y, w, h);
    let bg = if accent {
        if hov { Color::new(1.0, 0.65, 0.25, 1.0) } else { ACCENT }
    } else if hov {
        Color::new(0.26, 0.29, 0.44, 1.0)
    } else {
        PANEL2
    };
    draw_rectangle(x, y + 3.0, w, h, Color::new(0.0, 0.0, 0.0, 0.4));
    draw_rectangle(x, y, w, h, bg);
    draw_rectangle_lines(x, y, w, h, 2.0, Color::new(1.0, 1.0, 1.0, 0.18));
    let fs = if h >= 44.0 { 24.0 } else { 19.0 };
    let tw = measure_text(label, None, fs as u16, 1.0).width;
    draw_text(label, x + (w - tw) / 2.0, y + h / 2.0 + fs * 0.36, fs, TEXT);
    hov && is_mouse_button_released(MouseButton::Left)
}

pub fn label(x: f32, y: f32, text: &str, size: f32, color: Color) {
    draw_text(text, x, y, size, color);
}

pub fn centered(x_center: f32, y: f32, text: &str, size: f32, color: Color) {
    let tw = measure_text(text, None, size as u16, 1.0).width;
    draw_text(text, x_center - tw / 2.0, y, size, color);
}

/// Text field; click to focus. Caller tracks focus id and feeds chars.
pub fn text_field(x: f32, y: f32, w: f32, h: f32, value: &str, hint: &str, focused: bool) -> bool {
    draw_rectangle(x, y, w, h, Color::new(0.07, 0.08, 0.13, 1.0));
    draw_rectangle_lines(
        x,
        y,
        w,
        h,
        2.0,
        if focused { ACCENT2 } else { Color::new(1.0, 1.0, 1.0, 0.2) },
    );
    if value.is_empty() {
        draw_text(hint, x + 10.0, y + h / 2.0 + 7.0, 20.0, MUTED);
    } else {
        draw_text(value, x + 10.0, y + h / 2.0 + 7.0, 20.0, TEXT);
    }
    if focused && (get_time() * 2.0) as i64 % 2 == 0 {
        let tw = measure_text(value, None, 20, 1.0).width;
        draw_rectangle(x + 12.0 + tw, y + 8.0, 2.0, h - 16.0, ACCENT2);
    }
    hovered(x, y, w, h) && is_mouse_button_released(MouseButton::Left)
}

/// Feed keyboard chars into a focused field.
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
