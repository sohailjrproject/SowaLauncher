//! Shared core for Sowa (player) and Sowa Studios (editor):
//! place format, block types, physics, save/load, demo places, rendering helpers.

pub mod avatar;
pub mod friends;
pub mod import;
pub mod install;
pub mod model;
pub mod net;
pub mod physics;
pub mod places;
pub mod render;
pub mod sound;
pub mod supabase;
pub mod update;
pub mod ui;
pub mod wallet;

pub use model::{Axis, Block, Kind, Place};
pub use physics::{step_player, PlayerState, StepEvents};
