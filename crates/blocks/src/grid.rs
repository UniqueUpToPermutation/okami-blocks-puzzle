//! The rules of moving: where the cube can roll from where it stands, and
//! how it turns on the way. Plain data and maths, no engine.
//!
//! The level is a grid of unit cells; a block fills one (its centre at
//! integer coordinates). The player is a cube one cell big, in an empty
//! cell, and it stands on **every** block face around that cell at once
//! ([`contacts`]): one on a floor, two at the foot of a wall, three in a
//! corner. With no gravity none of them is "the" floor, so where it is, is
//! only its cell.
//!
//! It rolls over the edges of any face it stands on, in the directions
//! across it (`up` is the face's normal):
//!
//! ```text
//!  Flat   the next cell is empty and has a block under it:      roll 90° onto it
//!  Over   the next cell is empty with nothing under it:         roll 180° over the edge,
//!                                                               onto the side of the same block
//!  (none) the next cell is a block: it stands on that one too, and
//!         rolls up it by that face's own edges
//! ```

use okami_visual::glam::{IVec3, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// A face of a cell or block: the axis direction it faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Face {
    #[serde(rename = "+x")]
    PosX,
    #[serde(rename = "-x")]
    NegX,
    #[serde(rename = "+y")]
    PosY,
    #[serde(rename = "-y")]
    NegY,
    #[serde(rename = "+z")]
    PosZ,
    #[serde(rename = "-z")]
    NegZ,
}

impl Face {
    pub const ALL: [Face; 6] = [Face::PosX, Face::NegX, Face::PosY, Face::NegY, Face::PosZ, Face::NegZ];

    pub fn normal(self) -> IVec3 {
        match self {
            Face::PosX => IVec3::X,
            Face::NegX => IVec3::NEG_X,
            Face::PosY => IVec3::Y,
            Face::NegY => IVec3::NEG_Y,
            Face::PosZ => IVec3::Z,
            Face::NegZ => IVec3::NEG_Z,
        }
    }

    /// The face whose normal is `normal` (a unit axis vector), if one is.
    pub fn from_normal(normal: IVec3) -> Option<Face> {
        Face::ALL.into_iter().find(|f| f.normal() == normal)
    }

    /// The face nearest a direction (its largest axis).
    pub fn nearest(dir: Vec3) -> Option<Face> {
        if !dir.is_finite() || dir == Vec3::ZERO {
            return None;
        }
        let a = dir.abs();
        let normal = if a.x >= a.y && a.x >= a.z {
            IVec3::new(dir.x.signum() as i32, 0, 0)
        } else if a.y >= a.z {
            IVec3::new(0, dir.y.signum() as i32, 0)
        } else {
            IVec3::new(0, 0, dir.z.signum() as i32)
        };
        Face::from_normal(normal)
    }

    /// The four faces across this one (perpendicular to it).
    pub fn across(self) -> impl Iterator<Item = Face> {
        Face::ALL.into_iter().filter(move |f| f.normal().dot(self.normal()) == 0)
    }
}

/// A block's face: the block's cell and which face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlockFace {
    pub block: IVec3,
    pub face: Face,
}

impl BlockFace {
    /// This face as a point, the way behaviours pass it around: on the way
    /// from the middle of the cell above it to the face.
    pub fn to_point(self) -> Vec3 {
        self.cell().as_vec3() - self.face.normal().as_vec3() * 0.25
    }

    /// The face [`to_point`](Self::to_point) gave; none in the middle of a
    /// cell (or not a place at all).
    pub fn from_point(point: Vec3) -> Option<Self> {
        let cell = cell_at(point)?;
        Some(Self::under(cell, Face::nearest(cell.as_vec3() - point)?))
    }

    /// The face of `cell`'s surroundings whose normal is `up`: what a cube
    /// in `cell` stands on that way.
    pub fn under(cell: IVec3, up: Face) -> Self {
        Self { block: cell - up.normal(), face: up }
    }

    /// The cell against the face: where a cube standing on it is.
    pub fn cell(self) -> IVec3 {
        self.block + self.face.normal()
    }

    /// The face's middle, in the world.
    pub fn center(self) -> Vec3 {
        self.block.as_vec3() + self.face.normal().as_vec3() * 0.5
    }

    /// Two directions along the face (its edges), each of length 1.
    pub fn tangents(self) -> (Vec3, Vec3) {
        let mut across = self.face.across().map(|f| f.normal().as_vec3());
        let u = across.next().unwrap_or(Vec3::X);
        let n = self.face.normal().as_vec3();
        (u, n.cross(u))
    }
}

/// The block faces a cube in `cell` stands on: one for each block beside it.
pub fn contacts(cell: IVec3, solid: impl Fn(IVec3) -> bool) -> impl Iterator<Item = BlockFace> {
    Face::ALL.into_iter().map(move |up| BlockFace::under(cell, up)).filter(move |f| solid(f.block))
}

/// How a move goes (see the module's documentation).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MoveKind {
    Flat,
    Over,
}

/// One roll from a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Move {
    pub from: IVec3,
    /// The normal of the face it rolls over the edge of.
    pub up: Face,
    /// Which way it rolls: across `up`.
    pub dir: Face,
    pub kind: MoveKind,
    pub to: IVec3,
}

impl Move {
    /// The face it rolls onto. It may land against others too: every one of
    /// `to`'s [`contacts`].
    pub fn onto(self) -> BlockFace {
        match self.kind {
            MoveKind::Flat => BlockFace::under(self.to, self.up),
            MoveKind::Over => BlockFace::under(self.to, self.dir),
        }
    }

    /// How it turns: about which point and axis, how far (radians).
    pub fn roll(self) -> Roll {
        let n = self.up.normal().as_vec3();
        let d = self.dir.normal().as_vec3();
        Roll {
            // The edge it rolls over: where the face under it meets its front.
            pivot: self.from.as_vec3() + (d - n) * 0.5,
            // Rolling forward turns up (n) toward the direction (d): about n × d.
            axis: n.cross(d),
            angle: match self.kind {
                MoveKind::Flat => 90f32.to_radians(),
                MoveKind::Over => 180f32.to_radians(),
            },
        }
    }
}

/// How a cube turns during a move: about `axis` through `pivot`, by
/// `angle`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roll {
    pub pivot: Vec3,
    pub axis: Vec3,
    pub angle: f32,
}

impl Roll {
    /// Where a cube that was at `center`, turned `orientation`, is `s`
    /// (0..1) of the way through: its centre and turn.
    pub fn pose(&self, center: Vec3, orientation: Quat, s: f32) -> (Vec3, Quat) {
        let s = s.clamp(0.0, 1.0);
        let turn = Quat::from_axis_angle(self.axis, self.angle * s);
        (self.pivot + turn * (center - self.pivot), (turn * orientation).normalize())
    }
}

/// The moves from `cell`, given which cells hold blocks: over each edge of
/// each face it stands on. No two roll onto the same face; two may end in
/// the same cell (along a wall's foot: rolling on the floor or on the wall).
pub fn moves(cell: IVec3, solid: impl Fn(IVec3) -> bool) -> Vec<Move> {
    let solid = &solid;
    contacts(cell, solid)
        .flat_map(|floor| {
            let up = floor.face;
            up.across().filter_map(move |dir| {
                let ahead = cell + dir.normal();
                if solid(ahead) {
                    return None; // it stands on that one already
                }
                let (kind, to) =
                    if solid(ahead - up.normal()) { (MoveKind::Flat, ahead) } else { (MoveKind::Over, ahead - up.normal()) };
                Some(Move { from: cell, up, dir, kind, to })
            })
        })
        .collect()
}

/// Which of `moves` takes the cube to `cell`: the one rolling onto `face`,
/// if given and there is one.
pub fn move_to(moves: &[Move], cell: IVec3, face: Option<BlockFace>) -> Option<Move> {
    let there = || moves.iter().filter(|m| m.to == cell);
    there().find(|m| Some(m.onto()) == face).or_else(|| there().next()).copied()
}

/// Ease in and out (smoothstep): a roll starts and lands gently.
pub fn ease(s: f32) -> f32 {
    let s = s.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// The cell a point is in (none if it isn't a place: not finite, or so far
/// out that cells can't be told apart).
pub fn cell_at(point: Vec3) -> Option<IVec3> {
    (point.is_finite() && point.abs().max_element() < 1.0e6).then(|| point.round().as_ivec3())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// A 3×1×3 floor at y = 0, and a wall block at (1, 1, 0).
    fn level() -> HashSet<IVec3> {
        let mut cells: HashSet<IVec3> = (-1..=1).flat_map(|x| (-1..=1).map(move |z| IVec3::new(x, 0, z))).collect();
        cells.insert(IVec3::new(1, 1, 0));
        cells
    }

    fn from(cell: IVec3) -> Vec<Move> {
        let level = level();
        moves(cell, |c| level.contains(&c))
    }

    fn the_move(cell: IVec3, up: Face, dir: Face) -> Move {
        from(cell).into_iter().find(|m| m.up == up && m.dir == dir).unwrap()
    }

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn in_the_open_there_are_four_ways() {
        let dirs: HashSet<Face> = from(IVec3::new(-1, 1, 0)).iter().map(|m| m.dir).collect();
        assert_eq!(dirs, HashSet::from([Face::PosX, Face::NegX, Face::PosZ, Face::NegZ]));
    }

    #[test]
    fn rolling_along_a_floor() {
        let m = the_move(IVec3::new(-1, 1, 0), Face::PosY, Face::PosZ);
        assert_eq!((m.kind, m.to), (MoveKind::Flat, IVec3::new(-1, 1, 1)));
        assert_eq!(m.onto(), BlockFace { block: IVec3::new(-1, 0, 1), face: Face::PosY });
    }

    #[test]
    fn at_the_foot_of_a_wall_it_stands_on_both_and_rolls_from_either() {
        let (level, foot) = (level(), IVec3::new(0, 1, 0));
        let on: HashSet<BlockFace> = contacts(foot, |c| level.contains(&c)).collect();
        let floor = BlockFace { block: IVec3::ZERO, face: Face::PosY };
        let wall = BlockFace { block: IVec3::new(1, 1, 0), face: Face::NegX };
        assert_eq!(on, HashSet::from([floor, wall]));

        let moves = from(foot);
        // No move stays in the cell.
        assert!(moves.iter().all(|m| m.to != foot), "{moves:?}");
        // Straight up the wall (one block high: over its top), in one roll.
        let up = the_move(foot, Face::NegX, Face::PosY);
        assert_eq!((up.kind, up.to), (MoveKind::Over, IVec3::new(1, 2, 0)));
        // Off the floor, and round the wall's sides.
        let to: HashSet<IVec3> = moves.iter().map(|m| m.to).collect();
        let cells = [(-1, 1, 0), (0, 1, 1), (0, 1, -1), (1, 1, 1), (1, 1, -1), (1, 2, 0)];
        assert_eq!(to, cells.into_iter().map(|(x, y, z)| IVec3::new(x, y, z)).collect());
    }

    #[test]
    fn of_two_rolls_to_a_cell_the_one_onto_the_face_asked_for() {
        // Along the wall's foot: rolling on the floor, or on the wall.
        let level = HashSet::from([IVec3::ZERO, IVec3::Z, IVec3::new(1, 1, 0), IVec3::new(1, 1, 1)]);
        let moves = moves(IVec3::Y, |c| level.contains(&c));
        let next = IVec3::new(0, 1, 1);
        for face in [Face::PosY, Face::NegX] {
            let onto = BlockFace::under(next, face);
            assert_eq!(move_to(&moves, next, Some(onto)).map(|m| m.onto()), Some(onto));
        }
        assert_eq!(move_to(&moves, next, None).map(|m| m.to), Some(next));
        assert_eq!(move_to(&moves, IVec3::new(5, 1, 0), None), None);
    }

    #[test]
    fn no_two_moves_roll_onto_the_same_face() {
        for cell in [(0, 1, 0), (1, 1, 1), (-1, 1, 0), (2, 0, 0), (1, 2, 0)] {
            let moves = from(cell.into());
            let onto: HashSet<BlockFace> = moves.iter().map(|m| m.onto()).collect();
            assert_eq!(onto.len(), moves.len(), "{moves:?}");
        }
    }

    #[test]
    fn off_the_edge_it_rolls_down_the_side() {
        let m = the_move(IVec3::new(-1, 1, 0), Face::PosY, Face::NegX);
        assert_eq!((m.kind, m.to), (MoveKind::Over, IVec3::new(-2, 0, 0)));
        assert_eq!(m.onto(), BlockFace { block: IVec3::new(-1, 0, 0), face: Face::NegX });
    }

    #[test]
    fn under_the_floor_it_hangs_from_the_ceiling() {
        let m = the_move(IVec3::new(0, -1, 0), Face::NegY, Face::PosX);
        assert_eq!((m.kind, m.to), (MoveKind::Flat, IVec3::new(1, -1, 0)));
    }

    #[test]
    fn every_roll_ends_where_its_move_does() {
        for cell in [(0, 1, 0), (-1, 1, 0), (0, -1, 0), (2, 0, 0)] {
            for m in from(cell.into()) {
                let (center, turn) = m.roll().pose(m.from.as_vec3(), Quat::IDENTITY, 1.0);
                assert!(close(center, m.to.as_vec3()), "{m:?}: ends at {center}");
                // Whole quarter turns: every axis of the cube lands on an axis.
                for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                    let turned = turn * axis;
                    let snapped = Face::nearest(turned).map(|f| f.normal().as_vec3());
                    assert!(snapped.is_some_and(|s| close(s, turned)), "{m:?}: {axis} went to {turned}");
                }
            }
        }
    }

    #[test]
    fn faces_read_from_their_names() {
        #[derive(Deserialize)]
        struct F {
            f: std::collections::BTreeMap<Face, u8>,
        }
        let read: F = toml::from_str("f = { \"+x\" = 1, \"-y\" = 2 }").unwrap();
        assert_eq!(read.f.into_iter().collect::<Vec<_>>(), [(Face::PosX, 1), (Face::NegY, 2)]);
    }

    #[test]
    fn nearest_faces() {
        assert_eq!(Face::nearest(Vec3::new(0.1, -0.9, 0.2)), Some(Face::NegY));
        assert_eq!(Face::nearest(Vec3::ZERO), None);
    }

    #[test]
    fn a_face_is_a_point_and_back() {
        for face in Face::ALL {
            let at = BlockFace { block: IVec3::new(-3, 0, 2), face };
            assert_eq!(BlockFace::from_point(at.to_point()), Some(at));
        }
        assert_eq!(BlockFace::from_point(Vec3::ONE), None, "a cell's middle is no face");
        assert_eq!(BlockFace::from_point(Vec3::NAN), None);
    }
}
