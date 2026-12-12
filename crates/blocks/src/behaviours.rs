//! The game's own blocks for behaviours (the scenes' `[behaviours.*]`
//! graphs; okami's docs/design/behaviours.md): what those graphs can't say
//! with the engine's. The controller's and the player's graphs are in their
//! scenes; these know the rules of moving ([`grid`]).
//!
//! - `face_at { point, normal }` → `face`: the block face a `raycast` hit.
//! - `roll_timeline { in, path, onto?, time }`: make the timeline rolling the
//!   player all the way along a path; its `then` runs when it's there.
//! - `draw_path { path?, onto? }`: show the way along a path, until the next
//!   `draw_path` (with no path: nothing).
//! - `quarter_turn { in, axis, time }`: make the timeline turning this entity a
//!   quarter about one of its own axes (the camera's); `then` when it's there.
//!
//! A face travels between them as a point ([`BlockFace::to_point`]). A path
//! is okami's `find_path`'s, through the graph of every way to roll
//! ([`navigation`](crate::navigation)): the middles of the cells it goes by.

use std::f32::consts::FRAC_PI_2;

use okami_engine::ModuleError;
use okami_sim::{
    BehaviourValue as Value, BlockArgs, BlockContext, BlockWrites, Colliders, Game, NewTimeline,
    behaviour_catalogue::{OpInfo, data, maybe},
};
use okami_visual::glam::{IVec3, Mat3, Quat, Vec3};

use crate::{
    LEVEL_LAYER,
    components::{PathHint, Standing},
    grid::{self, BlockFace, Face, Move},
    signals::Signal,
};

static FACE_AT: OpInfo = OpInfo::pure(
    "face_at",
    &[data("point"), data("normal")],
    &["face"],
    "The block face at a point on it, its normal pointing out (a raycast's point and normal).",
);
static ROLL_TIMELINE: OpInfo = OpInfo::timeline(
    "roll_timeline",
    &[data("in"), data("path"), maybe("onto"), data("time")],
    "Make a timeline under `in` that rolls this entity along `path` (from `find_path`), the last roll onto the face `onto` if one can be, each taking `time` seconds. `then`: once it's at the end.",
);
static DRAW_PATH: OpInfo = OpInfo::action(
    "draw_path",
    &[maybe("path"), maybe("onto")],
    "Show the way the player would roll along `path` (from `find_path`), the last roll onto the face `onto` if one can be, until the next `draw_path`. No path: show none.",
);
static QUARTER_TURN: OpInfo = OpInfo::timeline(
    "quarter_turn",
    &[data("in"), data("axis"), data("time")],
    "Make a timeline under `in` that turns this entity, where it is, a quarter about `axis` (its own, as it's turned now; right-handed), in `time` seconds. `then`: once it's there.",
);

/// How many straight pieces a roll's curve is made of.
const PIECES: usize = 24;

/// Give the sim the game's signals and blocks.
pub fn register(game: &mut Game<'_>) -> Result<(), ModuleError> {
    game.signals::<Signal>();
    game.behaviour_value(&FACE_AT, face_at)?;
    game.behaviour_action(&DRAW_PATH, draw_path)?;
    game.behaviour_timeline(&ROLL_TIMELINE, roll_timeline)?;
    game.behaviour_timeline(&QUARTER_TURN, quarter_turn)?;
    Ok(())
}

/// Whether a cell holds one of the level's blocks.
pub fn solid(colliders: &Colliders) -> impl Fn(IVec3) -> bool + '_ {
    |cell| colliders.is_solid(cell.as_vec3(), LEVEL_LAYER)
}

fn face_at<E>(_: &BlockContext<'_>, args: &BlockArgs<'_>) -> Vec<Value<E>> {
    let face = args.vec3("point").zip(args.vec3("normal")).and_then(|(point, normal)| hit_face(point, normal));
    vec![face.map_or(Value::None, |f| Value::Vec3(f.to_point()))]
}

/// The face a ray hit at `point`, where the block's side faces `normal`.
pub fn hit_face(point: Vec3, normal: Vec3) -> Option<BlockFace> {
    let face = Face::nearest(normal)?;
    let block = grid::cell_at(point - face.normal().as_vec3() * 0.5)?;
    Some(BlockFace { block, face })
}

/// A path's cells, in order (`find_path` gives their middles).
fn cells(args: &BlockArgs<'_>) -> Option<Vec<IVec3>> {
    args.points("path")?.iter().map(|&p| grid::cell_at(p)).collect()
}

/// The way, kept on the controller (whose behaviour this is in) as a
/// [`PathHint`].
fn draw_path(cx: &BlockContext<'_>, args: &BlockArgs<'_>, writes: &mut BlockWrites) {
    let way = (|| {
        let cells = cells(args)?;
        let onto = args.vec3("onto").and_then(BlockFace::from_point);
        rolls(*cells.first()?, &cells, onto, solid(cx.colliders()))
    })();
    writes.set(cx.me(), PathHint { rolls: way.unwrap_or_default() });
}

fn roll_timeline(cx: &BlockContext<'_>, args: &BlockArgs<'_>) -> Option<NewTimeline> {
    let entity = cx.me();
    let timeline = (|| {
        let (_, turned, at) = cx.world(entity)?.to_scale_rotation_translation();
        let cells = cells(args)?;
        let onto = args.vec3("onto").and_then(BlockFace::from_point);
        let rolls = rolls(grid::cell_at(at)?, &cells, onto, solid(cx.colliders()))?;
        let time = args.number("time").filter(|t| t.is_finite())?.max(0.01);
        let mut timeline = NewTimeline::new(entity, args.entity("in")?, poses(&rolls, turned, time));
        let faces: Vec<BlockFace> = rolls.iter().map(|m| m.onto()).collect();
        for landed in 1..=faces.len() {
            timeline = timeline.set(time * landed as f32, Standing { landed: faces[..landed].into() });
        }
        Some(timeline)
    })();
    if timeline.is_none() {
        log::warn!(
            "roll_timeline: `path` must be cells each a roll from the last, the first the player's or a roll from it (as `find_path` gives them), `in` an entity, `time` a number"
        );
    }
    timeline
}

fn quarter_turn(cx: &BlockContext<'_>, args: &BlockArgs<'_>) -> Option<NewTimeline> {
    let entity = cx.me();
    let timeline = (|| {
        let (_, turned, at) = cx.world(entity)?.to_scale_rotation_translation();
        let axis = args.vec3("axis")?.try_normalize()?;
        let time = args.number("time").filter(|t| t.is_finite())?.max(0.01);
        let poses = turn(turned, axis, time).into_iter().map(|(time, turned)| (time, at, turned)).collect();
        Some(NewTimeline::new(entity, args.entity("in")?, poses))
    })();
    if timeline.is_none() {
        log::warn!("quarter_turn: `in` must be an entity, `axis` a direction, `time` a number");
    }
    timeline
}

/// A quarter turn from `turned` about its own `axis`, over `time` seconds.
fn turn(turned: Quat, axis: Vec3, time: f32) -> Vec<(f32, Quat)> {
    let at = |s: f32| turned * Quat::from_axis_angle(axis, s * FRAC_PI_2);
    let mut poses: Vec<_> =
        (0..PIECES).map(|i| i as f32 / PIECES as f32).map(|s| (time * s, at(grid::ease(s)))).collect();
    // Square with the world, if it's meant to be, so rounding doesn't build
    // up turn after turn.
    let (end, square) = (at(1.0).normalize(), snap(at(1.0)));
    poses.push((time, if end.angle_between(square) < 0.01 { square } else { end }));
    poses
}

/// The rolls from `cell` through `path`'s cells in order, the last one onto
/// `onto` if one is. `None` if there are none, or one isn't a roll from the
/// last. (A path starts with the cell it's in: no roll.) The controller shows
/// these before the click ([`draw_path`]).
pub fn rolls(mut cell: IVec3, path: &[IVec3], onto: Option<BlockFace>, solid: impl Fn(IVec3) -> bool) -> Option<Vec<Move>> {
    let mut rolls = Vec::new();
    for (i, &to) in path.iter().enumerate() {
        if to != cell {
            let face = onto.filter(|_| i + 1 == path.len());
            rolls.push(grid::move_to(&grid::moves(cell, &solid), to, face)?);
            cell = to;
        }
    }
    (!rolls.is_empty()).then_some(rolls)
}

/// Where a cube turned `turned` is as it goes through `rolls`, `time`
/// seconds each: the timeline's poses.
fn poses(rolls: &[Move], turned: Quat, time: f32) -> Vec<(f32, Vec3, Quat)> {
    let mut turned = snap(turned);
    let mut poses: Vec<_> = rolls.first().map(|m| (0.0, m.from.as_vec3(), turned)).into_iter().collect();
    for (i, step) in rolls.iter().enumerate() {
        let (roll, center) = (step.roll(), step.from.as_vec3());
        for piece in 1..PIECES {
            let s = piece as f32 / PIECES as f32;
            let (at, turned) = roll.pose(center, turned, grid::ease(s));
            poses.push((time * (i as f32 + s), at, turned));
        }
        // Each ends exactly in a cell, a whole number of quarter turns on:
        // the next starts from there, so rounding doesn't build up.
        turned = snap(roll.pose(center, turned, 1.0).1);
        poses.push((time * (i + 1) as f32, step.to.as_vec3(), turned));
    }
    poses
}

/// A turn made of quarter turns, exactly: each axis of it snapped to the
/// nearest axis, so rounding doesn't build up roll after roll.
fn snap(turn: Quat) -> Quat {
    let axis = |v: Vec3| Face::nearest(turn * v).map_or(turn * v, |f| f.normal().as_vec3());
    let (x, y) = (axis(Vec3::X), axis(Vec3::Y));
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;
    use okami_sim::BehaviourEnum;

    #[test]
    fn the_face_a_ray_hit() {
        // Anywhere on the top of the block at (1, 0, 0), rounding included.
        for point in [Vec3::new(1.0, 0.5, 0.0), Vec3::new(1.4, 0.5001, -0.4)] {
            let face = hit_face(point, Vec3::Y).unwrap();
            assert_eq!(face, BlockFace { block: IVec3::X, face: Face::PosY });
        }
        assert_eq!(hit_face(Vec3::ZERO, Vec3::ZERO), None, "a miss");
    }

    #[test]
    fn snapping_undoes_rounding() {
        let quarter = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let off = (quarter * Quat::from_rotation_y(0.01)).normalize();
        assert!(snap(off).dot(quarter).abs() > 1.0 - 1e-6);
    }

    #[test]
    fn a_way_is_one_timeline() {
        // A single block: from its top, over an edge to its side, then over
        // the next to its bottom.
        let solid = |c: IVec3| c == IVec3::ZERO;
        let rolls = |path: &[IVec3]| rolls(IVec3::Y, path, None, solid);
        let way = rolls(&[IVec3::Y, IVec3::X, IVec3::NEG_Y]).unwrap();
        assert_eq!(way.iter().map(|m| m.to).collect::<Vec<_>>(), [IVec3::X, IVec3::NEG_Y]);
        let poses = poses(&way, Quat::IDENTITY, 0.5);
        assert!(poses.windows(2).all(|w| w[0].0 < w[1].0), "on and on in time");
        let at = |time: f32| poses.iter().find(|p| p.0 == time).unwrap().1;
        assert_eq!(at(0.0), Vec3::Y);
        assert_eq!(at(0.5), Vec3::X, "the first landing");
        assert_eq!((poses.last().unwrap().0, at(1.0)), (1.0, Vec3::NEG_Y), "the last");
        // Not a way: nothing in it, nowhere else, or a cell it can't roll to.
        assert_eq!(rolls(&[]), None);
        assert_eq!(rolls(&[IVec3::Y]), None);
        assert_eq!(rolls(&[IVec3::NEG_Y]), None);
    }

    #[test]
    fn four_quarter_turns_come_back() {
        let mut turned = Quat::IDENTITY;
        let mut ends = Vec::new();
        for axis in [Vec3::Y, Vec3::X].iter().cycle().take(8) {
            let poses = turn(turned, *axis, 0.3);
            assert!(poses.windows(2).all(|w| w[0].0 < w[1].0), "on and on in time");
            assert!(poses[0].1.angle_between(turned) < 1e-3, "from where it is");
            turned = poses.last().unwrap().1;
            assert!((turned.angle_between(poses[0].1) - FRAC_PI_2).abs() < 1e-3, "a quarter");
            ends.push(turned);
        }
        // About its own axes: X after Y is the world's −Z by then.
        assert!((ends[1] * Vec3::Y).abs_diff_eq(Vec3::X, 1e-6), "{}", ends[1] * Vec3::Y);
        let mut back = Quat::IDENTITY;
        for _ in 0..4000 {
            back = turn(back, Vec3::Y, 0.3).last().unwrap().1;
        }
        assert!(back.angle_between(Quat::IDENTITY) < 1e-3, "a thousand times around, still square");
    }

    /// The scenes' graphs read whole, with these blocks: no node or pin is
    /// unknown, nor a signal (a scene with one wouldn't load).
    #[test]
    fn the_scenes_behaviours_read() {
        for info in [&FACE_AT, &DRAW_PATH, &ROLL_TIMELINE, &QUARTER_TURN] {
            okami_sim::behaviour_catalogue::register(info).unwrap();
        }
        let scenes = [
            ("move", include_str!("../../../content/prefabs/player.scene.toml")),
            ("turn", include_str!("../../../content/prefabs/camera.scene.toml")),
            ("steer", include_str!("../../../content/prefabs/controller.scene.toml")),
            ("hints", include_str!("../../../content/prefabs/controller.scene.toml")),
        ];
        for (name, text) in scenes {
            let scene: toml::Table = text.parse().unwrap();
            let graph = scene["behaviours"][name].as_table().unwrap();
            let graph = okami_behaviour::Graph::read(graph).unwrap_or_else(|err| panic!("{name}: {err}"));
            let signals: Vec<&str> = Signal::CHOICES.iter().map(|s| s.name).collect();
            graph.check_signals(&signals).unwrap_or_else(|err| panic!("{name}: {err}"));
        }
    }
}
