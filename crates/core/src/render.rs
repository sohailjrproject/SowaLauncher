use crate::avatar::{Avatar, HatStyle};
use crate::model::{Kind, Material, Place, Shape};
use crate::physics::PlayerState;
use macroquad::prelude::*;

pub fn col(c: [u8; 3]) -> Color {
    Color::from_rgba(c[0], c[1], c[2], 255)
}

fn shade(c: [u8; 3], f: f32) -> Color {
    Color::from_rgba(
        (c[0] as f32 * f).min(255.0) as u8,
        (c[1] as f32 * f).min(255.0) as u8,
        (c[2] as f32 * f).min(255.0) as u8,
        255,
    )
}

pub fn material_color(b: &crate::model::Block) -> ([u8; 3], f32) {
    let mut c = b.color;
    let mut alpha = 1.0 - b.transparency.clamp(0.0, 0.95);
    match b.material {
        Material::Plastic => {}
        Material::Wood => c = [(c[0] as f32 * 0.75 + 60.0) as u8, (c[1] as f32 * 0.6 + 35.0) as u8, (c[2] as f32 * 0.45 + 18.0) as u8],
        Material::Metal => {
            let g = ((c[0] as u16 + c[1] as u16 + c[2] as u16) / 3) as u8;
            c = [g.saturating_add(40), g.saturating_add(45), g.saturating_add(55)];
        }
        Material::Glass => alpha = alpha.min(0.35),
        Material::Neon => c = [c[0].saturating_add(70), c[1].saturating_add(70), c[2].saturating_add(70)],
        Material::Grass => c = [(c[0] as f32 * 0.55) as u8, c[1].max(150), (c[2] as f32 * 0.55) as u8],
        Material::Stone => {
            let g = ((c[0] as u16 + c[1] as u16 + c[2] as u16) / 3) as u8;
            c = [g, g, g.saturating_add(6)];
        }
    }
    (c, alpha)
}

fn wedge(center: Vec3, size: Vec3, color: [u8; 3], rotation_deg: f32) {
    // Ramp rising toward -Z, rotated around Y in 90-degree steps.
    let h = size / 2.0;
    let rot = |v: Vec3| -> Vec3 {
        let a = rotation_deg.to_radians();
        let (s, c) = (a.sin(), a.cos());
        center + vec3(v.x * c + v.z * s, v.y, -v.x * s + v.z * c)
    };
    let a = rot(vec3(-h.x, -h.y, h.z));
    let b = rot(vec3(h.x, -h.y, h.z));
    let c2 = rot(vec3(h.x, -h.y, -h.z));
    let d = rot(vec3(-h.x, -h.y, -h.z));
    let e = rot(vec3(h.x, h.y, -h.z));
    let f = rot(vec3(-h.x, h.y, -h.z));
    let faces: [([Vec3; 4], f32); 5] = [
        ([a, b, e, f], 1.05),       // slope
        ([d, c2, e, f], 0.8),       // back
        ([a, d, c2, b], 0.55),      // bottom
        ([a, f, d, d], 0.7),        // left triangle (degenerate quad)
        ([b, c2, e, e], 0.85),      // right triangle
    ];
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for (v, f) in faces {
        let col = shade(color, f);
        let base = vertices.len() as u16;
        for p in v {
            vertices.push(Vertex::new(p.x, p.y, p.z, 0.0, 0.0, col));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// Draw a box with simple face shading (top bright, sides darker) so the
/// world reads as 3D without real lighting.
fn shaded_box(center: Vec3, size: Vec3, color: [u8; 3]) {
    shaded_box_a(center, size, color, 1.0);
}

fn shaded_box_a(center: Vec3, size: Vec3, color: [u8; 3], alpha: f32) {
    let h = size / 2.0;
    let (x0, x1) = (center.x - h.x, center.x + h.x);
    let (y0, y1) = (center.y - h.y, center.y + h.y);
    let (z0, z1) = (center.z - h.z, center.z + h.z);
    let faces: [([Vec3; 4], f32); 6] = [
        // top
        ([vec3(x0, y1, z1), vec3(x1, y1, z1), vec3(x1, y1, z0), vec3(x0, y1, z0)], 1.12),
        // bottom
        ([vec3(x0, y0, z0), vec3(x1, y0, z0), vec3(x1, y0, z1), vec3(x0, y0, z1)], 0.55),
        // +z
        ([vec3(x0, y0, z1), vec3(x1, y0, z1), vec3(x1, y1, z1), vec3(x0, y1, z1)], 0.92),
        // -z
        ([vec3(x1, y0, z0), vec3(x0, y0, z0), vec3(x0, y1, z0), vec3(x1, y1, z0)], 0.78),
        // +x
        ([vec3(x1, y0, z1), vec3(x1, y0, z0), vec3(x1, y1, z0), vec3(x1, y1, z1)], 0.85),
        // -x
        ([vec3(x0, y0, z0), vec3(x0, y0, z1), vec3(x0, y1, z1), vec3(x0, y1, z0)], 0.70),
    ];
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (v, f) in faces {
        let mut c = shade(color, f);
        c.a = alpha;
        let base = vertices.len() as u16;
        for p in v {
            vertices.push(Vertex::new(p.x, p.y, p.z, 0.0, 0.0, c));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

/// Imported mesh: flat-shaded triangles, per-vertex colors, yaw rotation.
/// Chunked into <=16000-vert macroquad meshes (u16 indices).
fn draw_mesh_block(b: &crate::model::Block, center: Vec3) {
    let Some(m) = &b.mesh else {
        shaded_box(center, vec3(b.size[0], b.size[1], b.size[2]), b.color);
        return;
    };
    let a = b.rotation.to_radians();
    let (sn, cs) = (a.sin(), a.cos());
    let xf = |v: [f32; 3]| -> Vec3 {
        center + vec3(v[0] * cs + v[2] * sn, v[1], -v[0] * sn + v[2] * cs)
    };
    let mut vertices: Vec<Vertex> = Vec::new();
    let mut indices: Vec<u16> = Vec::new();
    let flush = |vertices: &mut Vec<Vertex>, indices: &mut Vec<u16>| {
        if !indices.is_empty() {
            draw_mesh(&Mesh {
                vertices: std::mem::take(vertices),
                indices: std::mem::take(indices),
                texture: None,
            });
        }
    };
    for tri in &m.tris {
        if vertices.len() > 16000 {
            flush(&mut vertices, &mut indices);
        }
        let pts: Vec<Vec3> = tri
            .iter()
            .map(|&i| m.verts.get(i as usize).copied().unwrap_or([0.0; 3]))
            .map(xf)
            .collect();
        let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
        let nl = n.length();
        let ny = if nl > 0.0001 { (n.y / nl).abs() } else { 0.5 };
        let f = 0.62 + 0.5 * ny;
        let base = vertices.len() as u16;
        for (k, p) in pts.iter().enumerate() {
            let c = m
                .colors
                .get(tri[k] as usize)
                .copied()
                .unwrap_or(b.color);
            let mut cc = shade(c, f);
            cc.a = 1.0 - b.transparency.clamp(0.0, 0.95);
            vertices.push(Vertex::new(p.x, p.y, p.z, 0.0, 0.0, cc));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2]);
    }
    flush(&mut vertices, &mut indices);
}

pub fn draw_place(place: &Place, t: f32, collected: Option<&[bool]>, selected: Option<usize>) {
    for (i, b) in place.blocks.iter().enumerate() {
        if b.kind == Kind::Coin {
            if let Some(c) = collected {
                if c.get(i).copied().unwrap_or(false) {
                    continue;
                }
            }
        }
        let p = b.pos_at(t);
        let center = vec3(p[0], p[1], p[2]);
        let size = vec3(b.size[0], b.size[1], b.size[2]);
        match b.kind {
            Kind::Coin => {
                let spin = (t * 3.0 + i as f32).cos().abs() * 0.8 + 0.2;
                let bob = (t * 2.5 + i as f32 * 1.7).sin() * 0.15;
                draw_sphere(
                    vec3(center.x, center.y + bob, center.z),
                    0.55 * spin + 0.15,
                    None,
                    col(b.color),
                );
                draw_sphere_wires(
                    vec3(center.x, center.y + bob, center.z),
                    0.58 * spin + 0.15,
                    None,
                    shade(b.color, 0.7),
                );
            }
            Kind::Goal => {
                // Pad + pole + flag
                draw_cylinder(
                    vec3(center.x, center.y - b.size[1] / 2.0, center.z),
                    1.4,
                    1.4,
                    0.4,
                    None,
                    shade(b.color, 0.9),
                );
                draw_cylinder(
                    vec3(center.x, center.y - b.size[1] / 2.0, center.z),
                    0.12,
                    0.12,
                    b.size[1],
                    None,
                    Color::from_rgba(240, 240, 245, 255),
                );
                let wave = (t * 6.0).sin() * 0.15;
                shaded_box(
                    vec3(center.x + 0.85, center.y + b.size[1] / 2.0 - 0.6 + wave, center.z),
                    vec3(1.7, 1.0, 0.12),
                    b.color,
                );
            }
            Kind::Spawn => {
                draw_cylinder(
                    vec3(center.x, center.y - b.size[1] / 2.0, center.z),
                    b.size[0] / 2.0,
                    b.size[0] / 2.0,
                    b.size[1],
                    None,
                    col(b.color),
                );
                draw_cylinder_wires(
                    vec3(center.x, center.y - b.size[1] / 2.0, center.z),
                    b.size[0] / 2.0,
                    b.size[0] / 2.0,
                    b.size[1],
                    None,
                    shade(b.color, 0.65),
                );
            }
            Kind::Bounce => {
                shaded_box(center, size, b.color);
                // Chevron arrows pointing up
                for k in -1..=1 {
                    shaded_box(
                        vec3(
                            center.x + k as f32 * (b.size[0] / 3.5),
                            center.y + b.size[1] / 2.0 + 0.12,
                            center.z,
                        ),
                        vec3(0.55, 0.24, b.size[2] * 0.55),
                        [240, 253, 244],
                    );
                }
            }
            Kind::Kill => {
                shaded_box(center, size, b.color);
                draw_cube_wires(center, size, shade(b.color, 0.55));
                // Hazard stripes on top
                let n = (b.size[0] / 2.0).ceil() as i32;
                for k in 0..n {
                    let x = center.x - b.size[0] / 2.0 + 1.0 + k as f32 * 2.0;
                    if x < center.x + b.size[0] / 2.0 {
                        shaded_box(
                            vec3(x, center.y + b.size[1] / 2.0 + 0.03, center.z),
                            vec3(0.9, 0.06, b.size[2] * 0.96),
                            [60, 20, 20],
                        );
                    }
                }
            }
            Kind::Moving => {
                shaded_box(center, size, b.color);
                draw_cube_wires(center, size, shade(b.color, 0.6));
                // Track line showing travel path
                let mut a = b.pos;
                let mut c = b.pos;
                match b.axis {
                    crate::model::Axis::X => {
                        a[0] -= b.range;
                        c[0] += b.range;
                    }
                    crate::model::Axis::Y => {
                        a[1] -= b.range;
                        c[1] += b.range;
                    }
                    crate::model::Axis::Z => {
                        a[2] -= b.range;
                        c[2] += b.range;
                    }
                }
                draw_line_3d(vec3(a[0], a[1], a[2]), vec3(c[0], c[1], c[2]), shade(b.color, 0.75));
            }
            Kind::SpeedPad => {
                shaded_box(center, size, b.color);
                // Chevron stripes pointing -Z (run direction)
                for k in 0..3 {
                    shaded_box(
                        vec3(center.x, center.y + b.size[1] / 2.0 + 0.05, center.z + b.size[2] / 2.0 - 0.7 - k as f32 * 1.2),
                        vec3(b.size[0] * 0.7, 0.1, 0.55),
                        [240, 249, 255],
                    );
                }
            }
            Kind::Checkpoint => {
                draw_cylinder(
                    vec3(center.x, center.y - b.size[1] / 2.0, center.z),
                    b.size[0] / 2.0,
                    b.size[0] / 2.0,
                    b.size[1],
                    None,
                    col(b.color),
                );
                draw_cylinder_wires(
                    vec3(center.x, center.y - b.size[1] / 2.0, center.z),
                    b.size[0] / 2.0,
                    b.size[0] / 2.0,
                    b.size[1],
                    None,
                    shade(b.color, 0.6),
                );
                // Little flag pole so it reads as a checkpoint
                draw_cylinder(
                    vec3(center.x + b.size[0] / 2.0 - 0.4, center.y + b.size[1] / 2.0, center.z),
                    0.09,
                    0.09,
                    2.6,
                    None,
                    Color::from_rgba(240, 240, 245, 255),
                );
                let wave = (t * 6.0 + i as f32).sin() * 0.08;
                shaded_box(
                    vec3(center.x + b.size[0] / 2.0 - 0.4 - 0.55, center.y + b.size[1] / 2.0 + 2.25 + wave, center.z),
                    vec3(1.1, 0.65, 0.1),
                    b.color,
                );
            }
            Kind::MegaBounce => {
                shaded_box(center, size, b.color);
                draw_cube_wires(center, size, shade(b.color, 0.6));
                for k in -1..=1 {
                    shaded_box(
                        vec3(
                            center.x + k as f32 * (b.size[0] / 3.5),
                            center.y + b.size[1] / 2.0 + 0.16,
                            center.z,
                        ),
                        vec3(0.6, 0.32, b.size[2] * 0.6),
                        [253, 224, 255],
                    );
                }
            }
            Kind::Enemy => {
                if collected.is_none() {
                    draw_enemy(center, b.color, t);
                }
            }
            Kind::Npc => {
                draw_npc(center, b.color, t + i as f32);
            }
            Kind::Button => {
                draw_cylinder(vec3(center.x, center.y - b.size[1] / 2.0, center.z), b.size[0] / 2.0, b.size[0] / 2.0, b.size[1], None, col(b.color));
                draw_cylinder_wires(vec3(center.x, center.y - b.size[1] / 2.0, center.z), b.size[0] / 2.0, b.size[0] / 2.0, b.size[1], None, shade(b.color, 0.6));
            }
            Kind::Door => {
                if collected.is_none() {
                    let (mc, al) = material_color(b);
                    shaded_box_a(center, size, mc, al);
                    draw_cube_wires(center, size, shade(mc, 0.55));
                    draw_sphere(vec3(center.x + b.size[0] / 2.0 - 0.5, center.y, center.z + b.size[2] / 2.0 + 0.15), 0.22, None, Color::from_rgba(250, 204, 21, 255));
                }
            }
            Kind::Spinner => {
                if collected.is_none() {
                    draw_spinner(center, b, t);
                }
            }
            Kind::Sign => {
                shaded_box(vec3(center.x, center.y - b.size[1] / 2.0 + 0.5, center.z), vec3(0.35, 1.6, 0.35), [120, 85, 50]);
                let (mc, al) = material_color(b);
                shaded_box_a(vec3(center.x, center.y + 0.4, center.z), vec3(b.size[0], b.size[1] * 0.65, 0.25), mc, al);
                draw_cube_wires(vec3(center.x, center.y + 0.4, center.z), vec3(b.size[0], b.size[1] * 0.65, 0.25), shade(mc, 0.6));
            }
            Kind::Teleporter => {
                let pulse = 0.85 + (t * 4.0).sin() * 0.15;
                draw_cylinder(vec3(center.x, center.y - b.size[1] / 2.0, center.z), b.size[0] / 2.0 * pulse, b.size[0] / 2.0 * pulse, b.size[1], None, col(b.color));
                draw_cylinder_wires(vec3(center.x, center.y - b.size[1] / 2.0, center.z), b.size[0] / 2.0, b.size[0] / 2.0, b.size[1] + 0.6, None, shade(b.color, 1.25));
            }
            Kind::Mesh => {
                draw_mesh_block(b, center);
            }
            Kind::Normal => {
                let (mc, al) = material_color(b);
                match b.shape {
                    Shape::Block => shaded_box_a(center, size, mc, al),
                    Shape::Wedge => wedge(center, size, mc, b.rotation),
                    Shape::Sphere => {
                        let mut c = col(mc);
                        c.a = al;
                        draw_sphere(center, size.x / 2.0, None, c);
                    }
                    Shape::Cylinder => {
                        let mut c = col(mc);
                        c.a = al;
                        draw_cylinder(vec3(center.x, center.y - size.y / 2.0, center.z), size.x / 2.0, size.x / 2.0, size.y, None, c);
                    }
                }
                if b.material == Material::Neon {
                    draw_cube_wires(center, size + vec3(0.12, 0.12, 0.12), shade(mc, 1.3));
                }
                if b.material == Material::Wood {
                    for k in 1..3 {
                        let y = center.y - size.y / 2.0 + size.y * k as f32 / 3.0;
                        draw_line_3d(vec3(center.x - size.x / 2.0, y, center.z + size.z / 2.0 + 0.02), vec3(center.x + size.x / 2.0, y, center.z + size.z / 2.0 + 0.02), shade(mc, 0.6));
                    }
                }
            }
        }
        if selected == Some(i) {
            draw_cube_wires(
                center,
                size + vec3(0.15, 0.15, 0.15),
                Color::from_rgba(255, 235, 120, 255),
            );
        }
    }
}

pub fn draw_enemy(center: Vec3, color: [u8; 3], t: f32) {
    let bob = (t * 6.0).sin().abs() * 0.18;
    shaded_box(center + vec3(0.0, bob, 0.0), vec3(1.5, 1.7, 1.2), color);
    for side in [-1.0f32, 1.0] {
        shaded_box(center + vec3(0.32 * side, 0.35 + bob, 0.62), vec3(0.24, 0.3, 0.08), [255, 255, 255]);
        shaded_box(center + vec3(0.32 * side, 0.35 + bob, 0.67), vec3(0.11, 0.15, 0.05), [20, 20, 25]);
        // horns
        shaded_box(center + vec3(0.55 * side, 1.05 + bob, 0.0), vec3(0.22, 0.5, 0.22), [60, 30, 30]);
    }
    shaded_box(center + vec3(0.0, -0.25 + bob, 0.62), vec3(0.7, 0.14, 0.08), [60, 10, 10]);
}

pub fn draw_npc(center: Vec3, color: [u8; 3], t: f32) {
    let bob = (t * 2.0).sin() * 0.06;
    let feet = center.y - 1.1 + bob;
    shaded_box(vec3(center.x - 0.25, feet + 0.45, center.z), vec3(0.42, 0.9, 0.42), [60, 70, 120]);
    shaded_box(vec3(center.x + 0.25, feet + 0.45, center.z), vec3(0.42, 0.9, 0.42), [60, 70, 120]);
    shaded_box(vec3(center.x, feet + 1.35, center.z), vec3(0.95, 0.95, 0.5), color);
    shaded_box(vec3(center.x, feet + 2.2, center.z), vec3(0.78, 0.72, 0.72), [245, 205, 150]);
    for side in [-1.0f32, 1.0] {
        shaded_box(vec3(center.x + 0.17 * side, feet + 2.28, center.z + 0.37), vec3(0.11, 0.16, 0.05), [25, 25, 35]);
    }
    // speech bubble dot
    draw_sphere(vec3(center.x + 0.75, feet + 2.75 + bob, center.z), 0.2, None, WHITE);
}

pub fn draw_spinner(center: Vec3, b: &crate::model::Block, t: f32) {
    draw_cylinder(vec3(center.x, center.y - 1.2, center.z), 0.45, 0.45, 2.4, None, Color::from_rgba(90, 95, 110, 255));
    let ang = t * 1.6;
    let dir = vec3(ang.cos(), 0.0, ang.sin());
    let half = b.size[0] / 2.0;
    // bar as segments along dir
    let segs = 8;
    for k in 0..segs {
        let f = -half + (k as f32 + 0.5) * (b.size[0] / segs as f32);
        let c = if k % 2 == 0 { b.color } else { [245, 245, 245] };
        shaded_box(center + dir * f, vec3(b.size[0] / segs as f32, b.size[1], 0.9), c);
    }
}

/// Play-mode dynamic objects: live enemies, open/closed doors, spinners.
pub fn draw_dynamic(place: &Place, p: &PlayerState, t: f32) {
    for (i, b) in place.blocks.iter().enumerate() {
        match b.kind {
            Kind::Enemy => {
                if let Some(Some(e)) = p.enemies.get(i) {
                    draw_enemy(vec3(e[0], e[1], e[2]), b.color, t);
                }
            }
            Kind::Door => {
                if !p.opened.get(i).copied().unwrap_or(false) {
                    let center = vec3(b.pos[0], b.pos[1], b.pos[2]);
                    let size = vec3(b.size[0], b.size[1], b.size[2]);
                    let (mc, al) = material_color(b);
                    shaded_box_a(center, size, mc, al);
                    draw_cube_wires(center, size, shade(mc, 0.55));
                }
            }
            Kind::Spinner => draw_spinner(vec3(b.pos[0], b.pos[1], b.pos[2]), b, t),
            _ => {}
        }
    }
}

/// Sky color for a place: base sky tinted by time of day, fog lightens it.
pub fn sky_color(place: &Place) -> Color {
    let day = (place.time_of_day * std::f32::consts::TAU).sin().clamp(-1.0, 1.0) * 0.5 + 0.5;
    let f = 0.18 + day * 0.82;
    let mut c = [
        (place.sky[0] as f32 * f) as u8,
        (place.sky[1] as f32 * f) as u8,
        (place.sky[2] as f32 * f).min(255.0) as u8,
    ];
    if place.fog {
        c = [
            ((c[0] as u16 + 200) / 2) as u8,
            ((c[1] as u16 + 210) / 2) as u8,
            ((c[2] as u16 + 220) / 2) as u8,
        ];
    }
    col(c)
}

pub fn draw_grid(half: i32) {
    let c = Color::new(1.0, 1.0, 1.0, 0.10);
    for i in -half..=half {
        draw_line_3d(
            vec3(i as f32 * 2.0, 0.02, -half as f32 * 2.0),
            vec3(i as f32 * 2.0, 0.02, half as f32 * 2.0),
            c,
        );
        draw_line_3d(
            vec3(-half as f32 * 2.0, 0.02, i as f32 * 2.0),
            vec3(half as f32 * 2.0, 0.02, i as f32 * 2.0),
            c,
        );
    }
}

/// Blocky avatar with walk-swing arms/legs. Player pos is AABB center, feet at pos.y-1.
pub fn draw_avatar(p: &PlayerState) {
    draw_avatar_custom(p, &Avatar::default());
}

pub fn draw_avatar_custom(p: &PlayerState, av: &Avatar) {
    let feet = vec3(p.pos[0], p.pos[1] - 1.0, p.pos[2]);
    let fwd = vec3(p.facing.sin(), 0.0, p.facing.cos());
    let right = vec3(p.facing.cos(), 0.0, -p.facing.sin());
    let swing = if p.on_ground {
        p.walk_phase.sin() * 0.45
    } else {
        0.25
    };
    let skin = av.skin;
    let shirt = av.shirt;
    let pants = av.pants;
    // Legs (swing opposite)
    for (side, s) in [(-1.0f32, swing), (1.0f32, -swing)] {
        let hip = feet + right * (0.24 * side) + vec3(0.0, 0.85, 0.0);
        let foot = hip + fwd * s + vec3(0.0, -0.85, 0.0);
        let mid = (hip + foot) / 2.0;
        shaded_box(mid, vec3(0.42, 0.9, 0.42), pants);
    }
    // Torso (landing squash)
    let squash = 1.0 - 0.16 * p.land_squash;
    shaded_box(feet + vec3(0.0, 1.32 * squash, 0.0), vec3(0.95 / squash.sqrt(), 0.95 * squash, 0.5), shirt);
    // Arms
    for (side, s) in [(-1.0f32, -swing), (1.0f32, swing)] {
        let shoulder = feet + right * (0.68 * side) + vec3(0.0, 1.72, 0.0);
        let hand = shoulder + fwd * s + vec3(0.0, -0.85, 0.0);
        let mid = (shoulder + hand) / 2.0;
        shaded_box(mid, vec3(0.38, 0.9, 0.38), skin);
    }
    // Head + smile (eyes on front face)
    let head = feet + vec3(0.0, 2.18 * (1.0 - 0.10 * p.land_squash), 0.0);
    shaded_box(head, vec3(0.78, 0.72, 0.72), skin);
    for side in [-1.0f32, 1.0] {
        let eye = head + fwd * 0.37 + right * (0.17 * side) + vec3(0.0, 0.08, 0.0);
        shaded_box(eye, vec3(0.11, 0.16, 0.05), [25, 25, 35]);
    }
    let mouth = head + fwd * 0.37 + vec3(0.0, -0.16, 0.0);
    shaded_box(mouth, vec3(0.3, 0.07, 0.05), [25, 25, 35]);
    // Hat
    match av.hat {
        HatStyle::Cap => {
            shaded_box(head + vec3(0.0, 0.42, 0.0), vec3(0.86, 0.18, 0.8), av.hat_color);
            shaded_box(head + fwd * 0.55 + vec3(0.0, 0.34, 0.0), vec3(0.7, 0.08, 0.45), av.hat_color);
        }
        HatStyle::None => {}
        HatStyle::Crown => {
            shaded_box(head + vec3(0.0, 0.46, 0.0), vec3(0.84, 0.22, 0.78), av.hat_color);
            for sx in [-0.3f32, 0.0, 0.3] {
                for sz in [-0.26f32, 0.26] {
                    shaded_box(
                        head + right * sx + fwd * sz + vec3(0.0, 0.68, 0.0),
                        vec3(0.18, 0.3, 0.18),
                        av.hat_color,
                    );
                }
            }
        }
        HatStyle::Party => {
            draw_cylinder(
                head + vec3(0.0, 0.36, 0.0),
                0.42,
                0.05,
                0.95,
                None,
                col(av.hat_color),
            );
            draw_sphere(head + vec3(0.0, 1.36, 0.0), 0.16, None, Color::from_rgba(255, 255, 255, 255));
        }
    }
}

/// Orbit camera helper shared by studio + play.
#[derive(Clone, Copy)]
pub struct OrbitCam {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub target: Vec3,
}

impl OrbitCam {
    pub fn eye(&self) -> Vec3 {
        let cp = self.pitch.cos();
        self.target
            + vec3(
                self.yaw.sin() * cp,
                self.pitch.sin(),
                self.yaw.cos() * cp,
            ) * self.dist
    }
    pub fn camera(&self) -> Camera3D {
        Camera3D {
            position: self.eye(),
            target: self.target,
            up: vec3(0.0, 1.0, 0.0),
            // macroquad fovy is RADIANS (60.0 rad = fisheye disaster).
            fovy: 62.0f32.to_radians(),
            aspect: Some(screen_width() / screen_height().max(1.0)),
            z_near: 0.1,
            z_far: 400.0,
            ..Default::default()
        }
    }
    /// Ray through a screen point (for editor picking).
    pub fn ray(&self, mx: f32, my: f32) -> (Vec3, Vec3) {
        let eye = self.eye();
        let fwd = (self.target - eye).normalize();
        let right = fwd.cross(vec3(0.0, 1.0, 0.0)).normalize();
        let up = right.cross(fwd);
        let aspect = screen_width() / screen_height();
        let tan = (62.0f32.to_radians() / 2.0).tan();
        let nx = (mx / screen_width()) * 2.0 - 1.0;
        let ny = 1.0 - (my / screen_height()) * 2.0;
        let dir = (fwd + right * (nx * aspect * tan) + up * (ny * tan)).normalize();
        (eye, dir)
    }
}

/// Ray vs AABB; returns (distance, face normal axis index, sign).
pub fn ray_aabb(origin: Vec3, dir: Vec3, mn: Vec3, mx: Vec3) -> Option<(f32, usize, f32)> {
    let o = [origin.x, origin.y, origin.z];
    let d = [dir.x, dir.y, dir.z];
    let lo = [mn.x, mn.y, mn.z];
    let hi = [mx.x, mx.y, mx.z];
    let mut tmin = 0.0f32;
    let mut tmax = f32::INFINITY;
    let mut axis = 0usize;
    let mut sign = 1.0f32;
    for i in 0..3 {
        if d[i].abs() < 1e-8 {
            if o[i] < lo[i] || o[i] > hi[i] {
                return None;
            }
        } else {
            let inv = 1.0 / d[i];
            let mut t0 = (lo[i] - o[i]) * inv;
            let mut t1 = (hi[i] - o[i]) * inv;
            let mut s = -1.0f32;
            if inv < 0.0 {
                std::mem::swap(&mut t0, &mut t1);
                s = 1.0;
            }
            if t0 > tmin {
                tmin = t0;
                axis = i;
                sign = s;
            }
            tmax = tmax.min(t1);
            if tmax < tmin {
                return None;
            }
        }
    }
    Some((tmin, axis, sign))
}
