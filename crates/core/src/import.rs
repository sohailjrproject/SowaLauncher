//! 3D import for Sowa Studios.
//! - Roblox `.rbxlx` / `.rbxmx` (XML): Part/WedgePart/CornerWedgePart/
//!   SpawnLocation/Seat etc. CFrame/Size/Color/Material -> Sowa blocks.
//!   Scripts are NEVER imported or executed; MeshParts/decals/textures are
//!   skipped and counted in the report.
//! - Blender `.obj` (+ sibling `.mtl` colors) and `.gltf` / `.glb`:
//!   one Mesh block, vertices capped/simplified, AABB collision.
//!
//! Everything is plain parsing of data the user picked; nothing runs.

use crate::model::{Block, Kind, Material, MeshData, Place, Shape};
use std::collections::HashMap;
use std::path::Path;

pub const MAX_MESH_VERTS: usize = 6000;
pub const MAX_MESH_TRIS: usize = 12000;
pub const MAX_IMPORT_BLOCKS: usize = 4000;
pub const MAX_IMPORT_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_RAW_VERTS: usize = 2_000_000;
const MAX_RAW_TRIS: usize = 2_000_000;

#[derive(Clone, Debug, Default)]
pub struct ImportReport {
    pub blocks: Vec<Block>,
    pub place_name: Option<String>,
    pub imported: usize,
    pub skipped_scripts: usize,
    pub skipped_meshes: usize,
    pub skipped_other: usize,
    pub notes: Vec<String>,
}

impl ImportReport {
    pub fn summary(&self) -> String {
        let mut s = format!("Imported {} object(s).", self.imported);
        if self.skipped_scripts > 0 {
            s += &format!(" Skipped {} script(s) (never imported).", self.skipped_scripts);
        }
        if self.skipped_meshes > 0 {
            s += &format!(" Skipped {} mesh/decal item(s).", self.skipped_meshes);
        }
        if self.skipped_other > 0 {
            s += &format!(" Skipped {} other item(s).", self.skipped_other);
        }
        for n in &self.notes {
            s += &format!(" {n}");
        }
        s
    }
}

pub fn import_file(path: &Path) -> Result<ImportReport, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let meta = std::fs::metadata(path).map_err(|e| format!("Can't read {}: {e}", path.display()))?;
    if meta.len() > MAX_IMPORT_FILE_BYTES {
        return Err("That file is over 64 MB - too big to import.".into());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("Can't read {}: {e}", path.display()))?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported")
        .to_string();
    match ext.as_str() {
        "rbxlx" | "rbxmx" => {
            let text = String::from_utf8_lossy(&bytes);
            Ok(import_roblox_xml(&text, &stem))
        }
        "rbxl" | "rbxm" => Err(
            "Binary Roblox files (.rbxl/.rbxm) aren't supported - in Roblox Studio use \
             File > Save to File As and pick .rbxlx (XML), then import that."
                .into(),
        ),
        "obj" => {
            let text = String::from_utf8_lossy(&bytes);
            let mtl = path.with_extension("mtl");
            let mtl_text = std::fs::metadata(&mtl)
                .ok()
                .filter(|m| m.len() <= 4 * 1024 * 1024)
                .and_then(|_| std::fs::read_to_string(&mtl).ok());
            import_obj(&text, mtl_text.as_deref(), &stem)
        }
        "gltf" => {
            let text = String::from_utf8_lossy(&bytes);
            import_gltf(&text, None, &stem, path.parent())
        }
        "glb" => import_glb(&bytes, &stem),
        _ => Err(format!(
            "Unsupported file .{ext}. Import .rbxlx/.rbxmx (Roblox), .obj or .gltf/.glb (Blender)."
        )),
    }
}

/// Merge an import into a place (append; caller snapshots for undo).
pub fn merge_into(place: &mut Place, report: ImportReport) -> String {
    let mut summary = report.summary();
    let room = crate::model::MAX_BLOCKS.saturating_sub(place.blocks.len());
    if report.blocks.len() > room {
        summary += &format!(" Place is full - only {room} object(s) added.");
    }
    place.blocks.extend(report.blocks.into_iter().take(room));
    place.validate();
    summary
}

// ---------------- Roblox XML ----------------

fn tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].trim().to_string())
}

fn prop<'a>(props: &'a str, name: &str) -> Option<&'a str> {
    // <Vector3 name="Size"><X>..</X>..</Vector3> or <string name="Name">..
    let needle = format!("name=\"{name}\"");
    let at = props.find(&needle)?;
    let gt = props[at..].find('>')? + at + 1;
    if props[at..gt].ends_with("/>") {
        return Some("");
    }
    // tag name is between the last '<' before the attribute and the space
    let lt0 = props[..at].rfind('<')?;
    let tag = props[lt0 + 1..at].trim();
    let close = format!("</{tag}>");
    let end = props[gt..].find(&close)? + gt;
    Some(&props[gt..end])
}

fn parse_vec3(s: &str) -> Option<[f32; 3]> {
    Some([
        tag_text(s, "X")?.parse().ok()?,
        tag_text(s, "Y")?.parse().ok()?,
        tag_text(s, "Z")?.parse().ok()?,
    ])
}

fn parse_cframe(s: &str) -> Option<([f32; 3], f32)> {
    let pos = parse_vec3(s)?;
    // Rotation matrix R00..R22; yaw from R00/R20 (Y-up).
    let r00: f32 = tag_text(s, "R00")?.parse().unwrap_or(1.0);
    let r20: f32 = tag_text(s, "R20")?.parse().unwrap_or(0.0);
    let yaw = (-r20).atan2(r00).to_degrees();
    Some((pos, yaw))
}

fn roblox_material(n: i64) -> Material {
    // Roblox Material enum values (subset).
    match n {
        512 | 272 | 288 | 800 => Material::Wood,       // Wood, WoodPlanks...
        1088 | 1040 | 1056 => Material::Metal,         // Metal, DiamondPlate, Foil
        1568 => Material::Glass,
        1312 => Material::Neon,
        1280 => Material::Grass,
        896 | 912 | 928 | 944 | 960 => Material::Stone, // Concrete/Brick/Cobblestone...
        _ => Material::Plastic,
    }
}

/// Roblox BrickColor-ish fallback when Color3 absent.
fn color_from_props(props: &str) -> [u8; 3] {
    if let Some(c) = prop(props, "Color3uint8").and_then(|s| s.trim().parse::<u32>().ok()) {
        return [((c >> 16) & 255) as u8, ((c >> 8) & 255) as u8, (c & 255) as u8];
    }
    if let Some(c) = prop(props, "Color") {
        if let Some(v) = parse_vec3(c) {
            return [
                (if v[0].is_finite() { v[0].clamp(0.0, 1.0) } else { 0.5 } * 255.0) as u8,
                (v[1].clamp(0.0, 1.0) * 255.0) as u8,
                (v[2].clamp(0.0, 1.0) * 255.0) as u8,
            ];
        }
    }
    [163, 162, 165]
}

pub fn import_roblox_xml(xml: &str, stem: &str) -> ImportReport {
    let mut rep = ImportReport {
        place_name: Some(crate::model::sanitize_text(stem, 48)),
        ..Default::default()
    };
    // Walk every <Item class="X" ...> ... matching is flat: Roblox XML
    // nests Items, but part properties live in the Item's own <Properties>
    // which appears before any nested Item, so a flat scan works.
    let mut rest = xml;
    while let Some(at) = rest.find("<Item class=\"") {
        rest = &rest[at + 13..];
        let Some(q) = rest.find('"') else { break };
        let class = &rest[..q];
        // properties block for this item (before next nested Item)
        let after = &rest[q..];
        let props_end = after.find("</Properties>").unwrap_or(after.len().min(4000)).min(64 * 1024);
        let props = &after[..props_end];
        match class {
            "Script" | "LocalScript" | "ModuleScript" => rep.skipped_scripts += 1,
            "MeshPart" | "SpecialMesh" | "Decal" | "Texture" | "SurfaceAppearance"
            | "FileMesh" | "CharacterMesh" => rep.skipped_meshes += 1,
            "Part" | "WedgePart" | "CornerWedgePart" | "SpawnLocation" | "Seat"
            | "VehicleSeat" | "TrussPart" => {
                if rep.blocks.len() >= MAX_IMPORT_BLOCKS {
                    rep.skipped_other += 1;
                    continue;
                }
                let size = prop(props, "size").or_else(|| prop(props, "Size"))
                    .and_then(parse_vec3)
                    .unwrap_or([4.0, 1.0, 2.0]);
                let (pos, yaw) = prop(props, "CFrame")
                    .and_then(parse_cframe)
                    .unwrap_or(([0.0, 1.0, 0.0], 0.0));
                let kind = if class == "SpawnLocation" {
                    Kind::Spawn
                } else {
                    Kind::Normal
                };
                let mut b = Block::new(kind, pos);
                b.size = [
                    size[0].clamp(0.2, 512.0),
                    size[1].clamp(0.2, 512.0),
                    size[2].clamp(0.2, 512.0),
                ];
                for i in 0..3 {
                    if !b.pos[i].is_finite() { b.pos[i] = 0.0; }
                    b.pos[i] = b.pos[i].clamp(-1000.0, 1000.0);
                    if !b.size[i].is_finite() { b.size[i] = 1.0; }
                }
                b.color = color_from_props(props);
                b.rotation = if yaw.is_finite() { yaw.rem_euclid(360.0) } else { 0.0 };
                b.shape = match class {
                    "WedgePart" | "CornerWedgePart" => Shape::Wedge,
                    _ => match prop(props, "Shape").and_then(|s| s.trim().parse::<i64>().ok()) {
                        Some(0) => Shape::Sphere,   // Ball
                        Some(2) => Shape::Cylinder, // Cylinder
                        _ => Shape::Block,
                    },
                };
                if let Some(m) = prop(props, "Material").and_then(|s| s.trim().parse::<i64>().ok()) {
                    b.material = roblox_material(m);
                }
                if let Some(t) = prop(props, "Transparency").and_then(|s| s.trim().parse::<f32>().ok()) {
                    b.transparency = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
                }
                if let Some(c) = prop(props, "CanCollide") {
                    b.collide = c.trim() != "false";
                }
                if let Some(a) = prop(props, "Anchored") {
                    b.anchored = a.trim() != "false";
                }
                if let Some(n) = prop(props, "Name") {
                    let n = n.trim();
                    if !n.is_empty() {
                        b.name = crate::model::sanitize_text(n, 48);
                    }
                }
                rep.blocks.push(b);
                rep.imported += 1;
            }
            "Workspace" | "Model" | "Folder" | "Lighting" | "Players" | "StarterPack"
            | "StarterGui" | "StarterPlayer" | "ReplicatedStorage" | "ServerStorage"
            | "ServerScriptService" | "SoundService" | "Teams" | "Chat" | "LocalizationService"
            | "TestService" | "HttpService" | "TweenService" | "CollectionService" => {}
            _ => rep.skipped_other += 1,
        }
    }
    if rep.imported == 0 {
        rep.notes
            .push("No parts found - is this a .rbxlx place/model file?".into());
    }
    rep
}

// ---------------- OBJ / MTL ----------------

fn parse_mtl(text: &str) -> HashMap<String, [u8; 3]> {
    let mut map = HashMap::new();
    let mut cur: Option<String> = None;
    for line in text.lines().take(100_000) {
        if map.len() > 4096 { break; }
        let mut it = line.split_whitespace();
        match it.next() {
            Some("newmtl") => cur = it.next().map(|s| s.to_string()),
            Some("Kd") => {
                if let Some(name) = &cur {
                    let v: Vec<f32> = it.filter_map(|s| s.parse().ok()).collect();
                    if v.len() >= 3 {
                        map.insert(
                            name.clone(),
                            [
                                (if v[0].is_finite() { v[0].clamp(0.0, 1.0) } else { 0.5 } * 255.0) as u8,
                                (v[1].clamp(0.0, 1.0) * 255.0) as u8,
                                (v[2].clamp(0.0, 1.0) * 255.0) as u8,
                            ],
                        );
                    }
                }
            }
            _ => {}
        }
    }
    map
}

pub fn import_obj(text: &str, mtl: Option<&str>, stem: &str) -> Result<ImportReport, String> {
    let materials = mtl.map(parse_mtl).unwrap_or_default();
    let mut verts: Vec<[f32; 3]> = Vec::new();
    let mut vcolors: Vec<[u8; 3]> = Vec::new();
    let mut tris: Vec<[u32; 3]> = Vec::new();
    let mut cur_color = [190u8, 194, 210];
    let mut saw_color = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("v ") {
            let v: Vec<f32> = rest.split_whitespace().filter_map(|s| s.parse().ok()).collect();
            if v.len() >= 3 && verts.len() < MAX_RAW_VERTS && v[..3].iter().all(|x| x.is_finite()) {
                // Blender Z-up -> Sowa Y-up when exported that way is the
                // exporter's job; OBJ default in Blender is -Z forward/Y up.
                verts.push([v[0], v[1], v[2]]);
                if v.len() >= 6 {
                    saw_color = true;
                    vcolors.push([
                        (v[3].clamp(0.0, 1.0) * 255.0) as u8,
                        (v[4].clamp(0.0, 1.0) * 255.0) as u8,
                        (v[5].clamp(0.0, 1.0) * 255.0) as u8,
                    ]);
                } else {
                    vcolors.push(cur_color);
                }
            }
        } else if let Some(rest) = line.strip_prefix("usemtl ") {
            if let Some(c) = materials.get(rest.trim()) {
                cur_color = *c;
                saw_color = true;
                // recolor verts added from now on via vcolors push above;
                // faces reference verts, so stamp current material by
                // duplicating is overkill: color faces at build time below.
            }
        } else if let Some(rest) = line.strip_prefix("f ") {
            let idx: Vec<i64> = rest
                .split_whitespace()
                .take(1024)
                .filter_map(|tok| tok.split('/').next().and_then(|s| s.parse::<i64>().ok()))
                .collect();
            let resolve = |i: i64| -> Option<u32> {
                let n = verts.len() as i64;
                let j = if i > 0 { i - 1 } else { n + i };
                if (0..n).contains(&j) {
                    Some(j as u32)
                } else {
                    None
                }
            };
            if idx.len() >= 3 {
                // fan triangulate; stamp material color onto face verts
                for k in 1..idx.len() - 1 {
                    if let (Some(a), Some(b), Some(c)) =
                        (resolve(idx[0]), resolve(idx[k]), resolve(idx[k + 1]))
                    {
                        if tris.len() >= MAX_RAW_TRIS { break; }
                        tris.push([a, b, c]);
                        if saw_color {
                            for v in [a, b, c] {
                                if vcolors[v as usize] == [190, 194, 210] {
                                    vcolors[v as usize] = cur_color;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if verts.is_empty() || tris.is_empty() {
        return Err("No faces found in that .obj - export with faces triangulated or quads.".into());
    }
    Ok(mesh_report(verts, tris, if saw_color { vcolors } else { Vec::new() }, stem))
}

// ---------------- glTF / GLB ----------------

fn b64_decode(s: &str) -> Vec<u8> {
    let mut table = [255u8; 256];
    for (i, c) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
        .iter()
        .enumerate()
    {
        table[*c as usize] = i as u8;
    }
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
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

fn read_f32(buf: &[u8], off: usize) -> f32 {
    buf.get(off..off + 4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .unwrap_or(0.0)
}
fn read_u16(buf: &[u8], off: usize) -> u16 {
    buf.get(off..off + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .unwrap_or(0)
}
fn read_u32(buf: &[u8], off: usize) -> u32 {
    buf.get(off..off + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .unwrap_or(0)
}

pub fn import_glb(bytes: &[u8], stem: &str) -> Result<ImportReport, String> {
    if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
        return Err("Not a valid .glb file.".into());
    }
    let mut off = 12usize;
    let (mut json, mut bin) = (None, None);
    while off + 8 <= bytes.len() {
        let len = read_u32(bytes, off) as usize;
        let kind = &bytes[off + 4..off + 8];
        let Some(end) = off.checked_add(8).and_then(|o| o.checked_add(len)) else { break };
        if end > bytes.len() { break; }
        let data = &bytes[off + 8..end];
        match kind {
            b"JSON" => json = Some(String::from_utf8_lossy(data).to_string()),
            b"BIN\0" => bin = Some(data.to_vec()),
            _ => {}
        }
        off = end;
    }
    let json = json.ok_or("GLB has no JSON chunk.")?;
    import_gltf(&json, bin, stem, None)
}

/// External glTF buffer: only a plain sibling file inside the model
/// folder. Rejects absolute paths, UNC, URLs and `..` escapes (which
/// would read arbitrary local files / trigger SMB connections).
fn read_contained(dir: &Path, uri: &str) -> Vec<u8> {
    let decoded = uri.replace("%20", " ");
    if decoded.contains("://") || decoded.starts_with("\\\\") || decoded.starts_with('/') {
        return Vec::new();
    }
    let rel = Path::new(&decoded);
    if rel.is_absolute()
        || rel.components().any(|c| matches!(c, std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_)))
    {
        return Vec::new();
    }
    let (Ok(base), Ok(target)) = (dir.canonicalize(), dir.join(rel).canonicalize()) else {
        return Vec::new();
    };
    if !target.starts_with(&base) {
        return Vec::new();
    }
    match std::fs::metadata(&target) {
        Ok(m) if m.len() <= 32 * 1024 * 1024 => std::fs::read(&target).unwrap_or_default(),
        _ => Vec::new(),
    }
}

pub fn import_gltf(
    text: &str,
    bin: Option<Vec<u8>>,
    stem: &str,
    dir: Option<&Path>,
) -> Result<ImportReport, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("Bad glTF JSON: {e}"))?;
    // buffers
    let mut buffers: Vec<Vec<u8>> = Vec::new();
    if let Some(arr) = v.get("buffers").and_then(|b| b.as_array()) {
        for (i, b) in arr.iter().take(16).enumerate() {
            let uri = b.get("uri").and_then(|u| u.as_str()).unwrap_or("");
            if uri.starts_with("data:") {
                let b64 = uri.split(',').nth(1).unwrap_or("");
                if b64.len() > 96 * 1024 * 1024 {
                    buffers.push(Vec::new());
                } else {
                    buffers.push(b64_decode(b64));
                }
            } else if uri.is_empty() {
                buffers.push(if i == 0 { bin.clone().unwrap_or_default() } else { Vec::new() });
            } else if let Some(d) = dir {
                buffers.push(read_contained(d, uri));
            } else {
                buffers.push(Vec::new());
            }
        }
    }
    if buffers.is_empty() {
        buffers.push(bin.unwrap_or_default());
    }
    let accessor = |idx: usize| -> Option<(usize, usize, usize, usize)> {
        // (bufferView, byteOffset, count, componentType)
        let a = v.get("accessors")?.as_array()?.get(idx)?;
        Some((
            a.get("bufferView")?.as_u64()? as usize,
            a.get("byteOffset").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
            a.get("count")?.as_u64()? as usize,
            a.get("componentType")?.as_u64()? as usize,
        ))
    };
    let view_bytes = |view: usize| -> Option<(&[u8], usize, usize)> {
        let bv = v.get("bufferViews")?.as_array()?.get(view)?;
        let buf = bv.get("buffer")?.as_u64()? as usize;
        let off = bv.get("byteOffset").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        let stride = bv.get("byteStride").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        Some((buffers.get(buf)?.as_slice(), off, stride))
    };
    // material base colors
    let mat_color = |mi: Option<usize>| -> [u8; 3] {
        mi.and_then(|i| v.get("materials")?.as_array()?.get(i))
            .and_then(|m| m.get("pbrMetallicRoughness"))
            .and_then(|p| p.get("baseColorFactor"))
            .and_then(|c| c.as_array())
            .map(|c| {
                let g = |i: usize| {
                    (c.get(i).and_then(|x| x.as_f64()).unwrap_or(1.0).clamp(0.0, 1.0) * 255.0) as u8
                };
                [g(0), g(1), g(2)]
            })
            .unwrap_or([190, 194, 210])
    };

    let mut verts: Vec<[f32; 3]> = Vec::new();
    let mut vcolors: Vec<[u8; 3]> = Vec::new();
    let mut tris: Vec<[u32; 3]> = Vec::new();
    let meshes = v
        .get("meshes")
        .and_then(|m| m.as_array())
        .ok_or("glTF has no meshes.")?;
    for mesh in meshes {
        let Some(prims) = mesh.get("primitives").and_then(|p| p.as_array()) else {
            continue;
        };
        for prim in prims {
            let Some(pos_idx) = prim
                .get("attributes")
                .and_then(|a| a.get("POSITION"))
                .and_then(|x| x.as_u64())
            else {
                continue;
            };
            let Some((view, aoff, count, _)) = accessor(pos_idx as usize) else {
                continue;
            };
            let Some((buf, voff, stride)) = view_bytes(view) else {
                continue;
            };
            let stride = if stride == 0 { 12 } else { stride };
            // Accessor count is attacker-controlled: it must fit the
            // actual buffer and the raw caps before we loop.
            let fits = voff.checked_add(aoff)
                .and_then(|start| count.checked_mul(stride).and_then(|n| start.checked_add(n)))
                .map(|end| end <= buf.len() + stride)
                .unwrap_or(false);
            if !fits || count > MAX_RAW_VERTS || verts.len() + count > MAX_RAW_VERTS {
                continue;
            }
            let base = verts.len() as u32;
            let color = mat_color(prim.get("material").and_then(|x| x.as_u64()).map(|x| x as usize));
            for i in 0..count {
                let o = voff + aoff + i.saturating_mul(stride);
                verts.push([read_f32(buf, o), read_f32(buf, o + 4), read_f32(buf, o + 8)]);
                vcolors.push(color);
            }
            match prim.get("indices").and_then(|x| x.as_u64()) {
                Some(idx) => {
                    if let Some((view, aoff, count, comp)) = accessor(idx as usize) {
                        if let Some((buf, voff, _)) = view_bytes(view) {
                            let read_idx = |i: usize| -> u32 {
                                let o = voff + aoff + i * if comp == 5125 { 4 } else if comp == 5123 { 2 } else { 1 };
                                match comp {
                                    5125 => read_u32(buf, o),
                                    5123 => read_u16(buf, o) as u32,
                                    _ => buf.get(o).copied().unwrap_or(0) as u32,
                                }
                            };
                            let count = count.min(MAX_RAW_TRIS * 3);
                            let mut i = 0;
                            while i + 2 < count && tris.len() < MAX_RAW_TRIS {
                                tris.push([
                                    base.saturating_add(read_idx(i)),
                                    base.saturating_add(read_idx(i + 1)),
                                    base.saturating_add(read_idx(i + 2)),
                                ]);
                                i += 3;
                            }
                        }
                    }
                }
                None => {
                    let mut i = 0;
                    while i + 2 < count && tris.len() < MAX_RAW_TRIS {
                        tris.push([base + i as u32, base + i as u32 + 1, base + i as u32 + 2]);
                        i += 3;
                    }
                }
            }
        }
    }
    if verts.is_empty() || tris.is_empty() {
        return Err("No mesh geometry found in that glTF.".into());
    }
    Ok(mesh_report(verts, tris, vcolors, stem))
}

// ---------------- shared mesh finishing ----------------

fn mesh_report(
    mut verts: Vec<[f32; 3]>,
    mut tris: Vec<[u32; 3]>,
    mut colors: Vec<[u8; 3]>,
    stem: &str,
) -> ImportReport {
    let mut notes = Vec::new();
    for v in verts.iter_mut() {
        for c in v.iter_mut() {
            if !c.is_finite() { *c = 0.0; }
            *c = c.clamp(-100_000.0, 100_000.0);
        }
    }
    // Simplify: stride-sample triangles when over cap (keeps silhouette
    // roughly, honest note). Then compact unused verts.
    if tris.len() > MAX_MESH_TRIS {
        let step = (tris.len() as f32 / MAX_MESH_TRIS as f32).ceil() as usize;
        tris = tris.into_iter().step_by(step.max(1)).collect();
        notes.push(format!("Mesh simplified to {} triangles (cap).", tris.len()));
    }
    // compact
    let mut remap = vec![u32::MAX; verts.len()];
    let mut nv: Vec<[f32; 3]> = Vec::new();
    let mut nc: Vec<[u8; 3]> = Vec::new();
    tris.retain(|t| t.iter().all(|&i| (i as usize) < verts.len()));
    for t in tris.iter_mut() {
        for idx in t.iter_mut() {
            let old = *idx as usize;
            if remap[old] == u32::MAX {
                remap[old] = nv.len() as u32;
                nv.push(verts[old]);
                if old < colors.len() {
                    nc.push(colors[old]);
                }
            }
            *idx = remap[old];
        }
    }
    verts = nv;
    colors = nc;
    if verts.len() > MAX_MESH_VERTS {
        notes.push(format!(
            "Mesh simplified from {} verts to the {} cap.",
            verts.len(),
            MAX_MESH_VERTS
        ));
        // Hard-enforce the cap: keep only tris whose verts fit.
        verts.truncate(MAX_MESH_VERTS);
        colors.truncate(MAX_MESH_VERTS);
        tris.retain(|t| t.iter().all(|&i| (i as usize) < MAX_MESH_VERTS));
    }
    // center + scale to a friendly size (max dimension ~8 studs if huge/tiny)
    let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]);
    for v in &verts {
        for i in 0..3 {
            mn[i] = mn[i].min(v[i]);
            mx[i] = mx[i].max(v[i]);
        }
    }
    let center = [
        (mn[0] + mx[0]) / 2.0,
        (mn[1] + mx[1]) / 2.0,
        (mn[2] + mx[2]) / 2.0,
    ];
    let dims = [mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]];
    let max_dim = dims.iter().cloned().fold(0.0f32, f32::max).max(0.001);
    let scale = if max_dim > 24.0 {
        24.0 / max_dim
    } else if max_dim < 1.0 {
        4.0 / max_dim
    } else {
        1.0
    };
    if (scale - 1.0).abs() > 0.01 {
        notes.push(format!("Scaled x{scale:.2} to fit the world."));
    }
    for v in verts.iter_mut() {
        for i in 0..3 {
            v[i] = (v[i] - center[i]) * scale;
        }
    }
    let size = [
        (dims[0] * scale).max(0.2),
        (dims[1] * scale).max(0.2),
        (dims[2] * scale).max(0.2),
    ];
    let mut b = Block::new(Kind::Mesh, [0.0, size[1] / 2.0, 0.0]);
    b.size = size;
    b.name = crate::model::sanitize_text(stem, 48);
    if let Some(c) = colors.first() {
        b.color = *c;
    }
    b.mesh = Some(MeshData {
        verts,
        tris,
        colors,
    });
    ImportReport {
        blocks: vec![b],
        place_name: Some(crate::model::sanitize_text(stem, 48)),
        imported: 1,
        notes,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RBXLX: &str = r#"<roblox version="4">
<Item class="Workspace" referent="RBX0"><Properties><string name="Name">Workspace</string></Properties>
<Item class="Part" referent="RBX1"><Properties>
<string name="Name">Baseplate</string>
<Vector3 name="Size"><X>64</X><Y>1</Y><Z>64</Z></Vector3>
<CoordinateFrame name="CFrame"><X>0</X><Y>-0.5</Y><Z>0</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>
<Color3uint8 name="Color3uint8">4283645196</Color3uint8>
<token name="Material">1280</token>
<bool name="Anchored">true</bool><bool name="CanCollide">true</bool>
<float name="Transparency">0</float>
</Properties></Item>
<Item class="WedgePart" referent="RBX2"><Properties>
<string name="Name">Ramp</string>
<Vector3 name="Size"><X>4</X><Y>2</Y><Z>6</Z></Vector3>
<CoordinateFrame name="CFrame"><X>5</X><Y>1</Y><Z>0</Z><R00>0</R00><R20>-1</R20></CoordinateFrame>
</Properties></Item>
<Item class="SpawnLocation" referent="RBX3"><Properties>
<Vector3 name="Size"><X>6</X><Y>1</Y><Z>6</Z></Vector3>
<CoordinateFrame name="CFrame"><X>0</X><Y>0.5</Y><Z>8</Z><R00>1</R00><R20>0</R20></CoordinateFrame>
</Properties></Item>
<Item class="Script" referent="RBX4"><Properties><string name="Name">Evil</string></Properties></Item>
<Item class="MeshPart" referent="RBX5"><Properties></Properties></Item>
</Item></roblox>"#;

    #[test]
    fn roblox_xml_imports_parts_skips_scripts() {
        let r = import_roblox_xml(RBXLX, "MyPlace");
        assert_eq!(r.imported, 3);
        assert_eq!(r.skipped_scripts, 1);
        assert_eq!(r.skipped_meshes, 1);
        assert_eq!(r.blocks[0].name, "Baseplate");
        assert_eq!(r.blocks[0].size, [64.0, 1.0, 64.0]);
        assert_eq!(r.blocks[0].material, Material::Grass);
        assert_eq!(r.blocks[1].shape, Shape::Wedge);
        assert!((r.blocks[1].rotation - 90.0).abs() < 0.1);
        assert_eq!(r.blocks[2].kind, Kind::Spawn);
    }

    #[test]
    fn obj_imports_cube_with_mtl() {
        let obj = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 0 0 1\nv 1 0 1\nv 1 1 1\nv 0 1 1\nusemtl red\nf 1 2 3 4\nf 5 8 7 6\nf 1 5 6 2\n";
        let mtl = "newmtl red\nKd 1 0 0\n";
        let r = import_obj(obj, Some(mtl), "Cube").unwrap();
        assert_eq!(r.imported, 1);
        let m = r.blocks[0].mesh.as_ref().unwrap();
        assert_eq!(m.tris.len(), 6);
        assert_eq!(r.blocks[0].kind, Kind::Mesh);
        assert!(r.blocks[0].size[0] > 0.5);
    }

    #[test]
    fn gltf_imports_triangle() {
        // one triangle, positions + indices in data URI buffers
        let pos: Vec<u8> = [0f32, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 2.0, 0.0]
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        let idx: Vec<u8> = [0u16, 1, 2].iter().flat_map(|i| i.to_le_bytes()).collect();
        let enc = |b: &[u8]| {
            // tiny base64 encoder for the test
            const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut s = String::new();
            for ch in b.chunks(3) {
                let n = ((ch[0] as u32) << 16)
                    | ((*ch.get(1).unwrap_or(&0) as u32) << 8)
                    | (*ch.get(2).unwrap_or(&0) as u32);
                s.push(T[(n >> 18) as usize & 63] as char);
                s.push(T[(n >> 12) as usize & 63] as char);
                s.push(if ch.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
                s.push(if ch.len() > 2 { T[n as usize & 63] as char } else { '=' });
            }
            s
        };
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},
            "buffers":[{{"uri":"data:application/octet-stream;base64,{}","byteLength":{}}},
                       {{"uri":"data:application/octet-stream;base64,{}","byteLength":{}}}],
            "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{}}},{{"buffer":1,"byteOffset":0,"byteLength":{}}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}},
                         {{"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}}],
            "materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[0,1,0,1]}}}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"material":0}}]}}]}}"#,
            enc(&pos), pos.len(), enc(&idx), idx.len(), pos.len(), idx.len()
        );
        let r = import_gltf(&json, None, "Tri", None).unwrap();
        assert_eq!(r.imported, 1);
        let m = r.blocks[0].mesh.as_ref().unwrap();
        assert_eq!(m.tris.len(), 1);
        assert_eq!(m.colors[0], [0, 255, 0]);
    }
    #[test]
    fn gltf_traversal_and_huge_count_rejected() {
        // External buffer escaping the model folder must read nothing.
        let dir = std::env::temp_dir();
        assert!(read_contained(&dir, "../../etc/passwd").is_empty());
        assert!(read_contained(&dir, "/etc/passwd").is_empty());
        assert!(read_contained(&dir, "\\\\evil\\share\\x.bin").is_empty());
        // Accessor count far beyond the buffer: no OOM, clean error.
        let json = r#"{"asset":{"version":"2.0"},
          "buffers":[{"uri":"data:application/octet-stream;base64,AAAA","byteLength":3}],
          "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":3}],
          "accessors":[{"bufferView":0,"componentType":5126,"count":4000000000,"type":"VEC3"}],
          "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        assert!(import_gltf(json, None, "Evil", None).is_err());
    }
}
