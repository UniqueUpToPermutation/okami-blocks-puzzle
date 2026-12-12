//! The game: a cube rolling over a floating collection of blocks, painting
//! their faces (no gravity: walls and ceilings too).
//!
//! - [`level::Level`] lays a tile on every reachable face and watches the
//!   level's goals;
//! - [`navigation::Navigation`] makes the graph of every way to roll;
//! - [`player::PlayerPaint`] paints what the player lands on (or takes its
//!   colour);
//! - [`controller::DrawHints`] draws the way to the place under the mouse;
//! - [`signals::Signal`] are the signals its behaviours send;
//! - [`behaviours`] are the game's own blocks for the scenes' behaviours,
//!   which do the rest: the controller's sends the player to the face
//!   clicked and shows the way to the one under the mouse, the player's finds the way and rolls it there, the camera's
//!   turns it when a key is pressed.
//!
//! Scenes (content/scenes): `level.scene.toml` (the default scene: blocks,
//! lights, and an instance of each of the next three), `player.scene.toml`,
//! `controller.scene.toml`, `camera.scene.toml`. Which cells are solid comes
//! from the blocks' `BoxCollider`s, through the sim's colliders' tree.

pub mod behaviours;
pub mod components;
pub mod controller;
pub mod grid;
pub mod level;
pub mod navigation;
pub mod player;
pub mod signals;

use okami_engine::ModuleError;
use okami_sim::Game;
use okami_visual::okami_asset::{Asset, ContentPort, Material, Mesh, Resource, registry};

/// The colliders' layer the level's blocks are on (`BoxCollider.layers`).
pub const LEVEL_LAYER: u32 = 1;

/// What the sim runs: the game's components, and its blocks.
pub fn game(game: &mut Game<'_>) -> Result<(), ModuleError> {
    register_components()?;
    let tile_mesh = load::<Mesh>(game, "blocks.gen.toml#tile.mesh")?;
    let tile_material = load::<Material>(game, "blocks.gen.toml#tile.material")?;
    game.add("level", level::Level::new(tile_mesh, tile_material));
    game.add("navigation", navigation::Navigation::default());
    behaviours::register(game)?;
    game.add("player paint", player::PlayerPaint::default());
    game.add("draw hints", controller::DrawHints::default());
    Ok(())
}

/// The components scene files can hold.
fn register_components() -> Result<(), ModuleError> {
    use components::*;
    let mut registry = okami_ecs::ComponentRegistry::global().write().unwrap_or_else(|p| p.into_inner());
    let err = |e: okami_ecs::ComponentError| -> ModuleError { e.to_string().into() };
    registry.add_with_defaults::<Block>("Block").map_err(err)?;
    registry.add_with_defaults::<Player>("Player").map_err(err)?;
    registry.add_with_defaults::<PlayerBody>("PlayerBody").map_err(err)?;
    registry.add_with_defaults::<RollGraph>("RollGraph").map_err(err)?;
    registry.add_with_defaults::<CharacterController>("CharacterController").map_err(err)?;
    Ok(())
}

/// The asset at `path`, through content (which comes before the sim).
fn load<T: Asset>(game: &Game<'_>, path: &str) -> Result<Resource<T>, ModuleError> {
    let port = ContentPort::<T>::from_engine(&game.context().engine())
        .map_err(|err| -> ModuleError { format!("{path}: nothing loads a {} ({err})", T::KIND).into() })?;
    Ok(registry().load(&port, path))
}
