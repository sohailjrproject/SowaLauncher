use crate::model::{Block, Kind, Place};

pub const GRAVITY: f32 = -32.0;
pub const JUMP_VEL: f32 = 13.0;
pub const WALK_SPEED: f32 = 9.0;
pub const BOUNCE_VEL: f32 = 24.0;
/// Player half extents (width, height, depth).
pub const HALF: [f32; 3] = [0.45, 1.0, 0.45];

#[derive(Clone, Debug)]
pub struct PlayerState {
    /// Center of the player AABB.
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub on_ground: bool,
    pub facing: f32,
    pub walk_phase: f32,
    pub coins: usize,
    pub collected: Vec<bool>,
    pub deaths: usize,
}

impl PlayerState {
    pub fn new(place: &Place) -> Self {
        PlayerState {
            pos: place.spawn_pos(),
            vel: [0.0; 3],
            on_ground: false,
            facing: 0.0,
            walk_phase: 0.0,
            coins: 0,
            collected: vec![false; place.blocks.len()],
            deaths: 0,
        }
    }
    pub fn respawn(&mut self, place: &Place) {
        self.pos = place.spawn_pos();
        self.vel = [0.0; 3];
        self.deaths += 1;
    }
}

#[derive(Default, Debug)]
pub struct StepEvents {
    pub coin: bool,
    pub bounced: bool,
    pub died: bool,
    pub won: bool,
    pub jumped: bool,
}

fn overlaps(pos: [f32; 3], b: &Block, t: f32) -> bool {
    overlaps_margin(pos, b, t, 0.0)
}

/// Overlap with a small margin, for triggers: solid kill bricks push the
/// player out during collision, so exact overlap may never be observed.
fn overlaps_margin(pos: [f32; 3], b: &Block, t: f32, m: f32) -> bool {
    let mn = b.min_at(t);
    let mx = b.max_at(t);
    pos[0] - HALF[0] - m < mx[0]
        && pos[0] + HALF[0] + m > mn[0]
        && pos[1] - HALF[1] - m < mx[1]
        && pos[1] + HALF[1] + m > mn[1]
        && pos[2] - HALF[2] - m < mx[2]
        && pos[2] + HALF[2] + m > mn[2]
}

/// Advance the player one step.
/// `wish` is desired horizontal velocity (x,z) in world space, `jump` pressed this frame.
/// `t` is place time (for moving platforms), `dt` clamped by caller.
pub fn step_player(
    p: &mut PlayerState,
    place: &Place,
    wish: [f32; 2],
    jump: bool,
    t: f32,
    dt: f32,
) -> StepEvents {
    let mut ev = StepEvents::default();
    if p.collected.len() != place.blocks.len() {
        p.collected = vec![false; place.blocks.len()];
    }

    // Carry by moving platform we are standing on.
    if p.on_ground {
        for b in &place.blocks {
            if b.kind == Kind::Moving {
                let top = b.max_at(t - dt)[1];
                let feet = p.pos[1] - HALF[1];
                if (feet - top).abs() < 0.3 {
                    let now = b.pos_at(t);
                    let before = b.pos_at(t - dt);
                    // Only carry if horizontally over the platform.
                    if (p.pos[0] - before[0]).abs() < b.size[0] / 2.0 + HALF[0]
                        && (p.pos[2] - before[2]).abs() < b.size[2] / 2.0 + HALF[2]
                    {
                        p.pos[0] += now[0] - before[0];
                        p.pos[1] += now[1] - before[1];
                        p.pos[2] += now[2] - before[2];
                    }
                }
            }
        }
    }

    p.vel[0] = wish[0];
    p.vel[2] = wish[1];
    p.vel[1] += GRAVITY * dt;
    if p.vel[1] < -45.0 {
        p.vel[1] = -45.0;
    }
    if jump && p.on_ground {
        p.vel[1] = JUMP_VEL;
        p.on_ground = false;
        ev.jumped = true;
    }
    if wish[0].abs() > 0.1 || wish[1].abs() > 0.1 {
        p.facing = wish[0].atan2(wish[1]);
        if p.on_ground {
            p.walk_phase += dt * 11.0;
        }
    }

    // Axis-separated movement + collision.
    let was_ground = p.on_ground;
    p.on_ground = false;
    for axis in 0..3 {
        p.pos[axis] += p.vel[axis] * dt;
        for b in &place.blocks {
            if !b.kind.solid() {
                continue;
            }
            if overlaps(p.pos, b, t) {
                let mn = b.min_at(t);
                let mx = b.max_at(t);
                if p.vel[axis] > 0.0 {
                    p.pos[axis] = mn[axis] - HALF[axis] - 0.001;
                } else if p.vel[axis] < 0.0 {
                    p.pos[axis] = mx[axis] + HALF[axis] + 0.001;
                    if axis == 1 {
                        p.on_ground = true;
                        if b.kind == Kind::Bounce {
                            p.vel[1] = BOUNCE_VEL;
                            p.on_ground = false;
                            ev.bounced = true;
                        }
                    }
                } else {
                    // No velocity on this axis but overlapping (platform pushed us):
                    // push out along smallest penetration.
                    let push_up = mx[axis] + HALF[axis] - p.pos[axis];
                    let push_down = p.pos[axis] - (mn[axis] - HALF[axis]);
                    if push_up < push_down {
                        p.pos[axis] += push_up + 0.001;
                        if axis == 1 {
                            p.on_ground = true;
                        }
                    } else {
                        p.pos[axis] -= push_down + 0.001;
                    }
                }
                if axis == 1 && !ev.bounced {
                    // Landed or bonked head: stop vertical velocity.
                    // (Bounce sets a fresh upward velocity we must keep.)
                    if p.on_ground || p.vel[1] > 0.0 {
                        p.vel[1] = 0.0;
                    }
                }
            }
        }
    }
    if was_ground && p.vel[1] <= 0.0 {
        // Ground stick: probe slightly below feet.
        let probe = [p.pos[0], p.pos[1] - 0.08, p.pos[2]];
        for b in &place.blocks {
            if b.kind.solid() && b.kind != Kind::Bounce && overlaps(probe, b, t) {
                p.on_ground = true;
                break;
            }
        }
    }

    // Triggers.
    for (i, b) in place.blocks.iter().enumerate() {
        match b.kind {
            Kind::Coin => {
                if !p.collected[i] && overlaps_margin(p.pos, b, t, 0.15) {
                    p.collected[i] = true;
                    p.coins += 1;
                    ev.coin = true;
                }
            }
            Kind::Kill => {
                if overlaps_margin(p.pos, b, t, 0.06) {
                    ev.died = true;
                }
            }
            Kind::Goal => {
                if overlaps_margin(p.pos, b, t, 0.15) {
                    ev.won = true;
                }
            }
            _ => {}
        }
    }
    if p.pos[1] < -30.0 {
        ev.died = true;
    }
    if ev.died {
        p.respawn(place);
    }
    ev
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Block;

    fn flat_place() -> Place {
        let mut p = Place::new("t");
        let mut ground = Block::new(Kind::Normal, [0.0, -0.5, 0.0]);
        ground.size = [40.0, 1.0, 40.0];
        p.blocks.push(ground);
        p.blocks.push(Block::new(Kind::Spawn, [0.0, 0.25, 0.0]));
        p
    }

    fn run(p: &mut PlayerState, place: &Place, wish: [f32; 2], jump: bool, secs: f32) {
        let dt = 1.0 / 60.0;
        let steps = (secs / dt) as usize;
        for i in 0..steps {
            step_player(p, place, wish, jump && i == 0, i as f32 * dt, dt);
        }
    }

    #[test]
    fn falls_and_lands_on_ground() {
        let place = flat_place();
        let mut p = PlayerState::new(&place);
        run(&mut p, &place, [0.0, 0.0], false, 1.0);
        assert!(p.on_ground, "should be grounded, pos {:?}", p.pos);
        assert!((p.pos[1] - 1.0).abs() < 0.05, "feet on ground y=0, center 1.0, got {}", p.pos[1]);
    }

    #[test]
    fn jump_rises_then_lands() {
        let place = flat_place();
        let mut p = PlayerState::new(&place);
        run(&mut p, &place, [0.0, 0.0], false, 0.5);
        let start = p.pos[1];
        run(&mut p, &place, [0.0, 0.0], true, 0.35);
        assert!(p.pos[1] > start + 1.0, "jump should rise, {} -> {}", start, p.pos[1]);
        run(&mut p, &place, [0.0, 0.0], false, 1.0);
        assert!(p.on_ground);
    }

    #[test]
    fn wall_blocks_movement() {
        let mut place = flat_place();
        let mut wall = Block::new(Kind::Normal, [5.0, 2.0, 0.0]);
        wall.size = [1.0, 6.0, 10.0];
        place.blocks.push(wall);
        let mut p = PlayerState::new(&place);
        run(&mut p, &place, [0.0, 0.0], false, 0.5);
        run(&mut p, &place, [WALK_SPEED, 0.0], false, 2.0);
        assert!(p.pos[0] < 4.6, "wall at x=4.5 face, player center must stay < 4.6, got {}", p.pos[0]);
    }

    #[test]
    fn coin_collects_once() {
        let mut place = flat_place();
        place.blocks.push(Block::new(Kind::Coin, [0.0, 1.2, 0.0]));
        let mut p = PlayerState::new(&place);
        run(&mut p, &place, [0.0, 0.0], false, 1.0);
        assert_eq!(p.coins, 1);
    }

    #[test]
    fn bounce_pad_launches() {
        let mut place = flat_place();
        place.blocks.push(Block::new(Kind::Bounce, [0.0, 0.3, 0.0]));
        let mut p = PlayerState::new(&place);
        p.pos = [0.0, 4.0, 0.0];
        let mut max_y = 0.0f32;
        let dt = 1.0 / 60.0;
        for i in 0..180 {
            step_player(&mut p, &place, [0.0, 0.0], false, i as f32 * dt, dt);
            max_y = max_y.max(p.pos[1]);
        }
        assert!(max_y > 6.0, "bounce should launch high, max_y {}", max_y);
    }

    #[test]
    fn kill_brick_respawns() {
        let mut place = flat_place();
        let mut kill = Block::new(Kind::Kill, [6.0, 0.5, 0.0]);
        kill.size = [3.0, 1.0, 3.0];
        place.blocks.push(kill);
        let mut p = PlayerState::new(&place);
        run(&mut p, &place, [0.0, 0.0], false, 0.5);
        run(&mut p, &place, [WALK_SPEED, 0.0], false, 1.5);
        assert!(p.deaths >= 1, "touching kill brick should respawn");
    }

    #[test]
    fn goal_wins() {
        let mut place = flat_place();
        place.blocks.push(Block::new(Kind::Goal, [3.0, 2.0, 0.0]));
        let mut p = PlayerState::new(&place);
        run(&mut p, &place, [0.0, 0.0], false, 0.5);
        let dt = 1.0 / 60.0;
        let mut won = false;
        for i in 0..120 {
            let ev = step_player(&mut p, &place, [WALK_SPEED, 0.0], false, i as f32 * dt, dt);
            won |= ev.won;
        }
        assert!(won);
    }
}
