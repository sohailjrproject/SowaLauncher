use crate::model::{Axis, Block, Kind, MeshData, Place};

fn b(kind: Kind, pos: [f32; 3], size: [f32; 3], color: [u8; 3]) -> Block {
    let mut blk = Block::new(kind, pos);
    blk.size = size;
    blk.color = color;
    blk
}

fn tree(place: &mut Place, x: f32, ground_top: f32, z: f32) {
    place.blocks.push(b(
        Kind::Normal,
        [x, ground_top + 1.5, z],
        [0.8, 3.0, 0.8],
        [146, 98, 57],
    ));
    place.blocks.push(b(
        Kind::Normal,
        [x, ground_top + 4.2, z],
        [3.0, 2.6, 3.0],
        [52, 168, 83],
    ));
}

/// The built-in demo: shows every block type, completable with walk+jump.
/// Path runs toward -Z: steps -> bounce pad -> high platform ->
/// moving platform over kill bricks -> goal flag.
pub fn demo_place() -> Place {
    let mut p = Place::new("Sky Hop Demo");
    p.description = "Hop the steps, bounce high, ride the moving platform, grab coins, reach the flag!".into();
    p.author = "Sowa".into();
    // Start island
    p.blocks.push(b(Kind::Normal, [0.0, -0.5, 0.0], [14.0, 1.0, 14.0], [94, 199, 110]));
    p.blocks.push(b(Kind::Spawn, [0.0, 0.25, 4.0], [4.0, 0.5, 4.0], [45, 212, 191]));
    p.blocks.push(b(Kind::SpeedPad, [0.0, 0.2, -2.0], [4.0, 0.4, 4.0], [56, 189, 248]));
    tree(&mut p, -5.0, 0.0, 5.0);
    tree(&mut p, 5.5, 0.0, -4.0);
    // Steps up
    p.blocks.push(b(Kind::Normal, [0.0, 0.5, -10.0], [4.0, 1.0, 4.0], [251, 191, 36]));
    p.blocks.push(b(Kind::Normal, [0.0, 1.5, -15.0], [4.0, 1.0, 4.0], [249, 115, 22]));
    p.blocks.push(b(Kind::Normal, [0.0, 2.5, -20.0], [4.0, 1.0, 4.0], [236, 72, 153]));
    p.blocks.push(b(Kind::Coin, [0.0, 2.2, -10.0], [1.0, 1.0, 0.3], [250, 204, 21]));
    p.blocks.push(b(Kind::Coin, [0.0, 4.2, -20.0], [1.0, 1.0, 0.3], [250, 204, 21]));
    // Bounce island
    p.blocks.push(b(Kind::Normal, [0.0, 2.5, -27.0], [7.0, 1.0, 7.0], [94, 199, 110]));
    p.blocks.push(b(Kind::Bounce, [0.0, 3.3, -27.0], [3.0, 0.6, 3.0], [74, 222, 128]));
    p.blocks.push(b(Kind::Coin, [0.0, 8.0, -33.0], [1.0, 1.0, 0.3], [250, 204, 21]));
    // High platform (bounce up here)
    p.blocks.push(b(Kind::Normal, [0.0, 8.5, -40.0], [8.0, 1.0, 8.0], [96, 165, 250]));
    p.blocks.push(b(Kind::Checkpoint, [0.0, 9.25, -38.0], [4.0, 0.5, 4.0], [34, 197, 94]));
    p.blocks.push(b(Kind::Coin, [-2.5, 10.2, -40.0], [1.0, 1.0, 0.3], [250, 204, 21]));
    p.blocks.push(b(Kind::Coin, [2.5, 10.2, -40.0], [1.0, 1.0, 0.3], [250, 204, 21]));
    // Kill floor below the crossing
    p.blocks.push(b(Kind::Kill, [0.0, 0.0, -50.0], [14.0, 1.0, 18.0], [239, 68, 68]));
    // Moving platform across
    let mut mv = b(Kind::Moving, [0.0, 8.5, -50.0], [4.0, 0.8, 4.0], [192, 132, 252]);
    mv.axis = Axis::Z;
    mv.range = 5.0;
    mv.speed = 0.7;
    p.blocks.push(mv);
    p.blocks.push(b(Kind::Coin, [0.0, 10.4, -50.0], [1.0, 1.0, 0.3], [250, 204, 21]));
    // Goal island
    p.blocks.push(b(Kind::Normal, [0.0, 8.5, -62.0], [11.0, 1.0, 11.0], [94, 199, 110]));
    tree(&mut p, -4.0, 9.0, -65.0);
    p.blocks.push(b(Kind::MegaBounce, [4.0, 9.3, -59.0], [3.0, 0.6, 3.0], [217, 70, 239]));
    // v0.3 gameplay objects on/around the start island
    let mut sign = b(Kind::Sign, [3.5, 1.2, 4.0], [3.0, 2.4, 0.4], [180, 130, 80]);
    sign.text = "Blue pad = SPEED! Green flag = checkpoint.".into();
    p.blocks.push(sign);
    let mut npc = b(Kind::Npc, [-3.5, 1.1, 1.0], [1.6, 2.2, 1.6], [74, 222, 128]);
    npc.text = "Hi! Reach the orange flag. Watch for spinners!".into();
    p.blocks.push(npc);
    p.blocks.push(named(Kind::Door, [0.0, 11.0, -58.5], [4.0, 4.0, 0.8], [146, 98, 57], "Goal Door"));
    let mut btn = b(Kind::Button, [-3.0, 9.2, -57.0], [2.0, 0.4, 2.0], [250, 204, 21]);
    btn.text = "Goal Door".into();
    p.blocks.push(btn);
    p.blocks.push(b(Kind::Spinner, [0.0, 10.0, -65.5], [7.0, 0.6, 1.0], [239, 68, 68]));
    p.blocks.push(b(Kind::Enemy, [4.5, 10.0, -65.0], [1.6, 2.0, 1.6], [220, 38, 38]));
    // v0.5 polish: second checkpoint + coin arc + guide signs
    p.blocks.push(b(Kind::Checkpoint, [0.0, 9.25, -56.0], [4.0, 0.5, 4.0], [34, 197, 94]));
    for i in 0..3 {
        p.blocks.push(b(Kind::Coin, [-3.0 + i as f32 * 3.0, 10.6, -56.0], [1.0, 1.0, 0.3], [250, 204, 21]));
    }
    let mut sign2 = b(Kind::Sign, [3.5, 10.2, -60.0], [3.0, 2.4, 0.4], [180, 130, 80]);
    sign2.text = "Yellow button opens the goal door!".into();
    p.blocks.push(sign2);
    let mut sign3 = b(Kind::Sign, [-3.5, 4.2, -27.0], [3.0, 2.4, 0.4], [180, 130, 80]);
    sign3.text = "Bounce pad: jump on green to fly!".into();
    p.blocks.push(sign3);
    p.blocks.push(b(Kind::Teleporter, [-5.0, 0.2, 5.0], [3.0, 0.4, 3.0], [168, 85, 247]));
    p.blocks.push(b(Kind::Teleporter, [-3.0, 9.2, -63.0], [3.0, 0.4, 3.0], [168, 85, 247]));
    p.blocks.push(b(Kind::Goal, [0.0, 11.0, -62.0], [2.0, 4.0, 2.0], [251, 146, 60]));
    // v0.6: imported-mesh showcase (indigo crystal, like a Blender import)
    let mut crystal = b(Kind::Mesh, [-5.5, 2.2, -4.0], [2.0, 4.4, 2.0], [113, 112, 255]);
    crystal.name = "Sowa Crystal (imported mesh)".into();
    crystal.mesh = Some(MeshData {
        verts: vec![
            [0.0, 2.2, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0], [0.0, -2.2, 0.0],
        ],
        tris: vec![
            [0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 1],
            [5, 2, 1], [5, 3, 2], [5, 4, 3], [5, 1, 4],
        ],
        colors: vec![[140, 140, 255]; 6],
    });
    crystal.collide = false;
    p.blocks.push(crystal);
    p
}

pub fn template_baseplate() -> Place {
    let mut p = Place::new("Baseplate");
    p.description = "A flat baseplate ready to build on.".into();
    p.blocks.push(b(Kind::Normal, [0.0, -0.5, 0.0], [48.0, 1.0, 48.0], [148, 196, 120]));
    p.blocks.push(b(Kind::Spawn, [0.0, 0.25, 0.0], [4.0, 0.5, 4.0], [45, 212, 191]));
    p.blocks.push(b(Kind::Coin, [0.0, 1.4, -8.0], [1.0, 1.0, 0.3], [250, 204, 21]));
    p.blocks.push(b(Kind::Goal, [0.0, 2.0, -16.0], [2.0, 4.0, 2.0], [251, 146, 60]));
    p
}

pub fn template_obby() -> Place {
    let mut p = demo_place();
    p.name = "My Obby".into();
    p.description = "Edit this obstacle course and make it yours.".into();
    p
}

pub fn template_blank() -> Place {
    let mut p = Place::new("Blank Place");
    p.blocks.push(b(Kind::Normal, [0.0, -0.5, 0.0], [16.0, 1.0, 16.0], [148, 196, 120]));
    p.blocks.push(b(Kind::Spawn, [0.0, 0.25, 0.0], [4.0, 0.5, 4.0], [45, 212, 191]));
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_has_every_block_type() {
        let p = demo_place();
        for kind in Kind::ALL {
            assert!(
                p.blocks.iter().any(|b| b.kind == kind),
                "demo missing {:?}",
                kind
            );
        }
        assert!(p.coin_total() >= 5);
    }

    #[test]
    fn templates_load() {
        for p in [template_baseplate(), template_obby(), template_blank(), template_tycoon(), template_city(), template_castle(), template_race()] {
            assert!(p.blocks.iter().any(|b| b.kind == Kind::Spawn));
            let back = Place::from_json(&p.to_json()).unwrap();
            assert_eq!(back.blocks.len(), p.blocks.len());
        }
    }
}

fn named(kind: Kind, pos: [f32; 3], size: [f32; 3], color: [u8; 3], name: &str) -> Block {
    let mut blk = b(kind, pos, size, color);
    blk.name = name.to_string();
    blk
}

pub fn template_tycoon() -> Place {
    let mut p = Place::new("Tycoon Base");
    p.description = "Claim the base, press buttons, open doors, collect coins!".into();
    p.blocks.push(b(Kind::Normal, [0.0, -0.5, 0.0], [44.0, 1.0, 44.0], [148, 196, 120]));
    p.blocks.push(b(Kind::Spawn, [0.0, 0.25, 16.0], [4.0, 0.5, 4.0], [45, 212, 191]));
    // base walls with a door
    for (x, z, sx, sz) in [(-10.0, 0.0, 1.0, 20.0), (10.0, 0.0, 1.0, 20.0), (0.0, -10.0, 21.0, 1.0)] {
        p.blocks.push(b(Kind::Normal, [x, 3.0, z], [sx, 6.0, sz], [200, 205, 215]));
    }
    p.blocks.push(b(Kind::Normal, [-6.0, 3.0, 10.0], [8.0, 6.0, 1.0], [200, 205, 215]));
    p.blocks.push(b(Kind::Normal, [6.0, 3.0, 10.0], [8.0, 6.0, 1.0], [200, 205, 215]));
    p.blocks.push(named(Kind::Door, [0.0, 3.0, 10.0], [4.0, 6.0, 0.8], [146, 98, 57], "Base Door"));
    let mut btn = b(Kind::Button, [3.5, 0.2, 13.0], [2.0, 0.4, 2.0], [250, 204, 21]);
    btn.text = "Base Door".into();
    p.blocks.push(btn);
    let mut sign = b(Kind::Sign, [-4.0, 1.2, 13.0], [3.0, 2.4, 0.4], [180, 130, 80]);
    sign.text = "Press the yellow button!".into();
    p.blocks.push(sign);
    let mut npc = b(Kind::Npc, [6.0, 1.1, 14.0], [1.6, 2.2, 1.6], [74, 222, 128]);
    npc.text = "Welcome to your tycoon! Build machines inside.".into();
    p.blocks.push(npc);
    for i in 0..5 {
        p.blocks.push(b(Kind::Coin, [-6.0 + i as f32 * 3.0, 1.4, -6.0], [1.0, 1.0, 0.3], [250, 204, 21]));
    }
    p.blocks.push(b(Kind::Goal, [0.0, 2.0, -8.0], [2.0, 4.0, 2.0], [251, 146, 60]));
    p
}

pub fn template_city() -> Place {
    let mut p = Place::new("City Street");
    p.description = "A street with buildings, a teleporter and a spinner.".into();
    p.sky = [160, 200, 240];
    p.blocks.push(b(Kind::Normal, [0.0, -0.5, 0.0], [60.0, 1.0, 60.0], [110, 115, 125]));
    p.blocks.push(b(Kind::Normal, [0.0, 0.02, 0.0], [10.0, 0.1, 60.0], [60, 62, 70]));
    p.blocks.push(b(Kind::Spawn, [0.0, 0.25, 22.0], [4.0, 0.5, 4.0], [45, 212, 191]));
    let cols = [[200, 120, 110], [120, 150, 200], [210, 190, 130], [150, 190, 160]];
    for i in 0..4 {
        let z = 18.0 - i as f32 * 13.0;
        for side in [-1.0f32, 1.0] {
            let h = 10.0 + (i as f32 * 3.0 + if side > 0.0 { 4.0 } else { 0.0 });
            let mut blk = b(Kind::Normal, [14.0 * side, h / 2.0, z], [12.0, h, 11.0], cols[i % 4]);
            blk.material = crate::model::Material::Stone;
            p.blocks.push(blk);
        }
        p.blocks.push(b(Kind::Coin, [0.0, 1.4, z], [1.0, 1.0, 0.3], [250, 204, 21]));
    }
    p.blocks.push(b(Kind::Teleporter, [6.0, 0.2, 22.0], [3.0, 0.4, 3.0], [168, 85, 247]));
    p.blocks.push(b(Kind::Teleporter, [6.0, 0.2, -22.0], [3.0, 0.4, 3.0], [168, 85, 247]));
    p.blocks.push(b(Kind::Spinner, [0.0, 1.0, -6.0], [9.0, 0.6, 1.0], [239, 68, 68]));
    p.blocks.push(b(Kind::Goal, [0.0, 2.0, -24.0], [2.0, 4.0, 2.0], [251, 146, 60]));
    p
}

pub fn template_castle() -> Place {
    let mut p = Place::new("Castle");
    p.description = "Storm the castle! Dodge the enemy, find the flag.".into();
    p.sky = [120, 140, 190];
    p.blocks.push(b(Kind::Normal, [0.0, -0.5, 0.0], [56.0, 1.0, 56.0], [120, 180, 110]));
    p.blocks.push(b(Kind::Spawn, [0.0, 0.25, 22.0], [4.0, 0.5, 4.0], [45, 212, 191]));
    for (x, z) in [(-14.0, -14.0), (14.0, -14.0), (-14.0, 6.0), (14.0, 6.0)] {
        let mut tower = b(Kind::Normal, [x, 7.0, z], [7.0, 14.0, 7.0], [160, 165, 175]);
        tower.shape = crate::model::Shape::Cylinder;
        tower.material = crate::model::Material::Stone;
        p.blocks.push(tower);
    }
    for (x, z, sx, sz) in [(0.0, -14.0, 28.0, 2.0), (-14.0, -4.0, 2.0, 20.0), (14.0, -4.0, 2.0, 20.0), (-8.0, 6.0, 12.0, 2.0), (8.0, 6.0, 12.0, 2.0)] {
        let mut wall = b(Kind::Normal, [x, 4.0, z], [sx, 8.0, sz], [170, 175, 185]);
        wall.material = crate::model::Material::Stone;
        p.blocks.push(wall);
    }
    p.blocks.push(named(Kind::Door, [0.0, 3.0, 6.0], [4.0, 6.0, 0.8], [120, 80, 45], "Castle Gate"));
    let mut btn = b(Kind::Button, [4.0, 0.2, 10.0], [2.0, 0.4, 2.0], [250, 204, 21]);
    btn.text = "Castle Gate".into();
    p.blocks.push(btn);
    p.blocks.push(b(Kind::Enemy, [0.0, 1.0, -6.0], [1.6, 2.0, 1.6], [220, 38, 38]));
    p.blocks.push(b(Kind::Checkpoint, [0.0, 0.25, 12.0], [4.0, 0.5, 4.0], [34, 197, 94]));
    for i in 0..4 {
        p.blocks.push(b(Kind::Coin, [-6.0 + i as f32 * 4.0, 1.4, -10.0], [1.0, 1.0, 0.3], [250, 204, 21]));
    }
    p.blocks.push(b(Kind::Goal, [0.0, 2.0, -11.0], [2.0, 4.0, 2.0], [251, 146, 60]));
    p
}

pub fn template_race() -> Place {
    let mut p = Place::new("Race Track");
    p.description = "Speed pads, jumps and a spinner - race to the flag!".into();
    p.blocks.push(b(Kind::Normal, [0.0, -0.5, 0.0], [24.0, 1.0, 90.0], [70, 72, 82]));
    p.blocks.push(b(Kind::Spawn, [0.0, 0.25, 38.0], [4.0, 0.5, 4.0], [45, 212, 191]));
    for i in 0..5 {
        p.blocks.push(b(Kind::SpeedPad, [0.0, 0.2, 28.0 - i as f32 * 16.0], [6.0, 0.4, 4.0], [56, 189, 248]));
        p.blocks.push(b(Kind::Coin, [0.0, 1.4, 20.0 - i as f32 * 16.0], [1.0, 1.0, 0.3], [250, 204, 21]));
    }
    p.blocks.push(b(Kind::Spinner, [0.0, 1.0, -8.0], [11.0, 0.6, 1.0], [239, 68, 68]));
    p.blocks.push(b(Kind::Bounce, [0.0, 0.3, -26.0], [4.0, 0.6, 4.0], [74, 222, 128]));
    p.blocks.push(b(Kind::Checkpoint, [0.0, 0.25, -16.0], [4.0, 0.5, 4.0], [34, 197, 94]));
    p.blocks.push(b(Kind::Goal, [0.0, 2.0, -40.0], [2.0, 4.0, 2.0], [251, 146, 60]));
    p
}
