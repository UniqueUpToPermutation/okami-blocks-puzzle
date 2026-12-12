//! Where the player can roll to, as okami's navigation graph: what the
//! player's behaviour (`find_path`) and the place under the mouse
//! ([`controller`](crate::controller)) find their way through.

use std::collections::BTreeSet;

use okami_block::{Block as OkamiBlock, In, Io, Out, Ports};
use okami_ecs::{Query, Store, WorldTransform};
use okami_sim::{NavEdge, NavGraph};
use okami_visual::glam::{IVec3, Mat4};

use crate::{
    components::{Block, RollGraph},
    grid::{self, Face},
    level::cell_of,
};

/// The entities to give a graph: where each is, the one it has.
pub type GraphQuery = Query<(RollGraph, Option<WorldTransform>, Option<NavGraph>)>;

/// Gives each [`RollGraph`]'s entity its [`NavGraph`] ([`roll_graph`]), and
/// again whenever a block is somewhere else.
#[derive(Ports, Default)]
pub struct Navigation {
    #[input]
    pub blocks: In<Query<(Block, WorldTransform)>>,
    #[input]
    pub graphs: In<GraphQuery>,
    #[output]
    pub set_graphs: Out<Store<NavGraph>>,
    /// The blocks' cells the graphs were made from (sorted, so the same
    /// blocks make the same graph).
    #[state]
    made: BTreeSet<[i32; 3]>,
}

impl OkamiBlock for Navigation {
    fn process(&mut self, io: &Io) {
        let (blocks, graphs) = (io.read(self.blocks), io.read(self.graphs));
        let cells: BTreeSet<[i32; 3]> = blocks.view().iter().map(|(_, (_, world))| cell_of(world).to_array()).collect();
        let changed = cells != self.made;
        for (entity, (_, placed, graph)) in graphs.view().iter() {
            if changed || graph.is_none() {
                let placed = placed.map_or(Mat4::IDENTITY, |w| w.matrix());
                io.write(self.set_graphs).set(entity, roll_graph(&cells, placed));
            }
        }
        self.made = cells;
    }
}

/// The graph of every way to roll over blocks at `blocks`, for an entity at
/// `placed`: a node in the middle of each empty cell beside a block, joined
/// to those a roll away. Every roll costs 1, over an edge too (its cells are
/// further apart): the shortest way is the fewest rolls.
pub fn roll_graph(blocks: &BTreeSet<[i32; 3]>, placed: Mat4) -> NavGraph {
    let solid = |cell: IVec3| blocks.contains(&cell.to_array());
    let beside = blocks.iter().flat_map(|&b| Face::ALL.map(|face| IVec3::from(b) + face.normal()));
    let cells: BTreeSet<[i32; 3]> = beside.filter(|&cell| !solid(cell)).map(|cell| cell.to_array()).collect();
    let cells: Vec<[i32; 3]> = cells.into_iter().collect();
    let mut joined = BTreeSet::new();
    for (a, &cell) in cells.iter().enumerate() {
        for m in grid::moves(cell.into(), solid) {
            // Back is the same roll the other way: one edge for both.
            if let Ok(b) = cells.binary_search(&m.to.to_array())
                && a < b
            {
                joined.insert((a as u32, b as u32));
            }
        }
    }
    let back = placed.inverse();
    let nodes = cells.iter().map(|&cell| back.transform_point3(IVec3::from(cell).as_vec3())).collect();
    let edges = joined.into_iter().map(|(a, b)| NavEdge { a, b, cost: Some(1.0) }).collect();
    // Only a graph's entity squashed flat has no way back to its own space.
    NavGraph::new(nodes, edges).unwrap_or_else(|err| {
        log::warn!("the rolls' graph wasn't made: {err}");
        NavGraph::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use okami_visual::glam::Vec3;

    /// A 3×1×3 floor at y = 0, and a wall block at (1, 1, 0).
    fn level() -> BTreeSet<[i32; 3]> {
        let floor = (-1..=1).flat_map(|x| (-1..=1).map(move |z| [x, 0, z]));
        floor.chain([[1, 1, 0]]).collect()
    }

    fn way(from: Vec3, to: Vec3) -> Vec<Vec3> {
        let graph = roll_graph(&level(), Mat4::IDENTITY);
        let way = graph.find_path(Mat4::IDENTITY, from, to).unwrap();
        assert_eq!(way.cost, way.nodes.len() as f32 - 1.0, "each roll costs 1");
        way.nodes.iter().map(|&n| graph.nodes()[n]).collect()
    }

    #[test]
    fn the_shortest_way_goes_around_corners() {
        let (from, under) = (Vec3::new(-1.0, 1.0, 0.0), Vec3::new(-1.0, -1.0, 0.0));
        // Over the edge to the side, then over the next to underneath.
        assert_eq!(way(from, under), [from, Vec3::new(-2.0, 0.0, 0.0), under]);
        assert_eq!(way(from, from), [from]);
    }

    #[test]
    fn a_face_leads_to_the_cell_against_it() {
        // Every cell's faces, as `face_at` gives them.
        let blocks = level();
        let graph = roll_graph(&blocks, Mat4::IDENTITY);
        for &node in graph.nodes() {
            for face in grid::contacts(node.as_ivec3(), |c| blocks.contains(&c.to_array())) {
                let nearest = graph.nearest(Mat4::IDENTITY, face.to_point()).unwrap();
                assert_eq!(graph.nodes()[nearest], node, "{face:?}");
            }
        }
    }

    #[test]
    fn its_edges_are_the_rolls_both_ways() {
        let blocks = level();
        let solid = |c: IVec3| blocks.contains(&c.to_array());
        let graph = roll_graph(&blocks, Mat4::IDENTITY);
        let cell = |n: usize| graph.nodes()[n].as_ivec3();
        let rolls = |from: IVec3, to: IVec3| grid::moves(from, solid).iter().any(|m| m.to == to);
        for a in 0..graph.nodes().len() {
            for b in (0..graph.nodes().len()).filter(|&b| b != a) {
                let one = graph.path_between(a, b).is_some_and(|w| w.cost == 1.0);
                assert_eq!(one, rolls(cell(a), cell(b)), "{} to {}", cell(a), cell(b));
            }
        }
    }
}
