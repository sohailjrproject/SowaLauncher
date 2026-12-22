use crate::model::{Axis, Block, Kind, Place};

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
    p.blocks.push(b(Kind::Goal, [0.0, 11.0, -62.0], [2.0, 4.0, 2.0], [251, 146, 60]));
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
        for p in [template_baseplate(), template_obby(), template_blank()] {
            assert!(p.blocks.iter().any(|b| b.kind == Kind::Spawn));
            let back = Place::from_json(&p.to_json()).unwrap();
            assert_eq!(back.blocks.len(), p.blocks.len());
        }
    }
}
