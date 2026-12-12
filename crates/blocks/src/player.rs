//! The player's colours: paints the faces it lands on (all those around its
//! cell) or takes their colour, and its body wears it.
//!
//! Its moving is its scene's behaviour, `move` (`player.scene.toml`): the
//! timeline that makes says where it has landed with a [`Standing`] each
//! time a roll ends, and this block answers it.

use okami_block::{Block, In, Io, Out, Ports};
use okami_ecs::{Entity, Parent, Query, Store, WorldTransform};
use okami_sim::{COLLIDERS, Colliders};
use okami_visual::{glam::IVec3, static_mesh::MeshDraw};

use crate::{
    behaviours::solid,
    components::{Paint, Player, PlayerBody, PlayerState, Standing, Tile},
    grid::{self, BlockFace},
    level::cell_of,
};

/// A player: its settings, where it is, its state (none until made) and
/// where its timeline says it has landed (none until it has rolled).
pub type PlayerQuery = Query<(Player, WorldTransform, Option<PlayerState>, Option<Standing>)>;

/// See the [module docs](self). A player's state is a [`PlayerState`] on its
/// entity, made the first step it's seen, from where the entity is.
#[derive(Ports, Default)]
pub struct PlayerPaint {
    #[input(requests = COLLIDERS)]
    pub colliders: In<Colliders>,
    #[input]
    pub players: In<PlayerQuery>,
    #[input]
    pub bodies: In<Query<(PlayerBody, MeshDraw, Parent)>>,
    #[input]
    pub tiles: In<Query<(Tile, MeshDraw)>>,
    #[output]
    pub set_states: Out<Store<PlayerState>>,
    #[output]
    pub set_tiles: Out<Store<Tile>>,
    #[output]
    pub set_draws: Out<Store<MeshDraw>>,
}

impl Block for PlayerPaint {
    fn process(&mut self, io: &Io) {
        let colliders = io.read(self.colliders);
        let (players, bodies, tiles) = (io.read(self.players), io.read(self.bodies), io.read(self.tiles));

        for (entity, (player, world, before, standing)) in players.view().iter() {
            let mut state =
                before.copied().unwrap_or_else(|| PlayerState { cell: cell_of(world), color: player.color });
            // Landed: every face since the one it stood on.
            for &onto in standing.map_or(&[][..], |s| landed_since(&s.landed, state.cell)) {
                state.cell = onto.cell();
                state.color = self.land(io, &tiles, onto, solid(&colliders), state.color);
            }
            if before != Some(&state) {
                io.write(self.set_states).set(entity, state);
            }

            // Its body wears its colour.
            for (body, (_, draw, body_parent)) in bodies.view().iter() {
                if body_parent.get() == entity && draw.color != state.color.color() {
                    let mut draw = draw.clone();
                    draw.color = state.color.color();
                    io.write(self.set_draws).set(body, draw);
                }
            }
        }
    }
}

/// Which of `landed` come after standing in `cell`: all of them if it isn't
/// one of their cells (a new way, from there). A way is the shortest, so it
/// never comes by a cell twice.
fn landed_since(landed: &[BlockFace], cell: IVec3) -> &[BlockFace] {
    let next = landed.iter().rposition(|face| face.cell() == cell).map_or(0, |i| i + 1);
    &landed[next..]
}

impl PlayerPaint {
    /// Landing with `color` after rolling onto `onto`, on every face around
    /// the cell there: the white ones are painted that colour; a painted one
    /// gives the player its colour ([`Paint::after_landing`]). Returns the
    /// player's colour now.
    fn land(
        &self,
        io: &Io,
        tiles: &Query<(Tile, MeshDraw)>,
        onto: BlockFace,
        solid: impl Fn(IVec3) -> bool,
        color: Paint,
    ) -> Paint {
        let tiles = tiles.view();
        let mut faces: Vec<_> = grid::contacts(onto.cell(), solid).collect();
        faces.sort_by_key(|&face| face != onto); // the one it rolled onto first
        // A face with no tile (not made yet): nothing to paint.
        let landed: Vec<_> = faces.iter().filter_map(|&at| tiles.iter().find(|(_, (t, _))| t.at == at)).collect();
        for &(entity, (tile, draw)) in landed.iter().filter(|(_, (t, _))| t.paint == Paint::White) {
            paint_tile(io, self.set_tiles, self.set_draws, entity, *tile, draw, color);
        }
        color.after_landing(landed.iter().map(|(_, (t, _))| t.paint))
    }
}

fn paint_tile(
    io: &Io,
    set_tiles: Out<Store<Tile>>,
    set_draws: Out<Store<MeshDraw>>,
    entity: Entity,
    tile: Tile,
    draw: &MeshDraw,
    paint: Paint,
) {
    io.write(set_tiles).set(entity, Tile { paint, ..tile });
    let mut draw = draw.clone();
    draw.color = paint.color();
    io.write(set_draws).set(entity, draw);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Face;

    #[test]
    fn every_landing_counts_once() {
        let on = |x: i32| BlockFace { block: IVec3::new(x, 0, 0), face: Face::PosY };
        let cell = |x: i32| on(x).cell();
        let way = [on(1), on(2), on(3)];
        assert_eq!(landed_since(&way[..1], cell(0)), [on(1)]);
        assert_eq!(landed_since(&way[..1], cell(1)), [], "already stood there");
        assert_eq!(landed_since(&way, cell(1)), [on(2), on(3)], "two in one step");
        // Set out again, back the way it came.
        assert_eq!(landed_since(&[on(2)], cell(3)), [on(2)]);
    }
}
