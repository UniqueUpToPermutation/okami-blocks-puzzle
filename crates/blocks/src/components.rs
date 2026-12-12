//! The game's components: those scene files hold ([`Block`], [`Player`],
//! [`PlayerBody`], [`CharacterController`]) and those the game's blocks
//! put on entities as it runs ([`Tile`], [`PlayerState`], [`MoveOrder`]).

use okami_ecs::Component;
use okami_visual::glam::{IVec3, Vec4};
use serde::{Deserialize, Serialize};

use crate::grid::{BlockFace, Face, Move};

/// A colour a face is painted, or the player is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paint {
    /// Not painted yet: the player paints it.
    #[default]
    White,
    Red,
    Blue,
    Green,
    Purple,
    Yellow,
    Orange,
}

impl Paint {
    /// A player of this colour lands on `faces` at once, the one it rolled
    /// onto first: the colour it is then. The painted ones give it theirs
    /// (several: the first); the white ones are painted the colour it came
    /// with, whatever it turns.
    pub fn after_landing(self, faces: impl IntoIterator<Item = Paint>) -> Paint {
        faces.into_iter().find(|&paint| paint != Paint::White).unwrap_or(self)
    }

    /// How it's drawn (linear RGB, opaque).
    pub fn color(self) -> Vec4 {
        match self {
            Paint::White => Vec4::new(0.85, 0.85, 0.82, 1.0),
            Paint::Red => Vec4::new(0.85, 0.08, 0.06, 1.0),
            Paint::Blue => Vec4::new(0.06, 0.22, 0.9, 1.0),
            Paint::Green => Vec4::new(0.08, 0.7, 0.15, 1.0),
            Paint::Purple => Vec4::new(0.45, 0.1, 0.8, 1.0),
            Paint::Yellow => Vec4::new(0.95, 0.75, 0.05, 1.0),
            Paint::Orange => Vec4::new(0.95, 0.35, 0.03, 1.0),
        }
    }
}

/// A block of the level: one cell, at its entity's (integer) position. It
/// needs a `BoxCollider` too: that's how the game knows the cell is solid.
///
/// A field per face for its paint at the start (default white: the player
/// paints it) and one for its goal (default none: anything goes), each a
/// drop-down in the scene editor's Properties. The faces by the world's
/// axes: `top` +y, `bottom` −y, `right` +x, `left` −x, `front` +z,
/// `back` −z.
///
/// ```toml
/// [entity.Block]
/// top = "blue"         # painted blue from the start
/// right_goal = "red"   # the level asks for its right face in red
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Block {
    pub top: Paint,
    pub top_goal: Goal,
    pub bottom: Paint,
    pub bottom_goal: Goal,
    pub right: Paint,
    pub right_goal: Goal,
    pub left: Paint,
    pub left_goal: Goal,
    pub front: Paint,
    pub front_goal: Goal,
    pub back: Paint,
    pub back_goal: Goal,
}

impl Block {
    /// `face`'s paint at the start.
    pub fn paint(&self, face: Face) -> Paint {
        match face {
            Face::PosY => self.top,
            Face::NegY => self.bottom,
            Face::PosX => self.right,
            Face::NegX => self.left,
            Face::PosZ => self.front,
            Face::NegZ => self.back,
        }
    }

    /// What the level asks of `face`, if anything.
    pub fn goal(&self, face: Face) -> Option<Paint> {
        let goal = match face {
            Face::PosY => self.top_goal,
            Face::NegY => self.bottom_goal,
            Face::PosX => self.right_goal,
            Face::NegX => self.left_goal,
            Face::PosZ => self.front_goal,
            Face::NegZ => self.back_goal,
        };
        goal.paint()
    }

    /// Every face's goal.
    pub fn goals(&self) -> impl Iterator<Item = (Face, Paint)> + '_ {
        Face::ALL.into_iter().filter_map(|face| self.goal(face).map(|paint| (face, paint)))
    }
}

/// A face's goal: a colour, or none (a [`Paint`] or nothing, as one
/// drop-down).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    /// Anything goes.
    #[default]
    None,
    White,
    Red,
    Blue,
    Green,
    Purple,
    Yellow,
    Orange,
}

impl Goal {
    pub fn paint(self) -> Option<Paint> {
        Some(match self {
            Goal::None => return None,
            Goal::White => Paint::White,
            Goal::Red => Paint::Red,
            Goal::Blue => Paint::Blue,
            Goal::Green => Paint::Green,
            Goal::Purple => Paint::Purple,
            Goal::Yellow => Paint::Yellow,
            Goal::Orange => Paint::Orange,
        })
    }
}

impl Component for Block {}

/// The player: on the root of the player's scene (`scenes/player.scene.toml`).
/// Where it starts is where its entity is (rounded to a cell): an empty
/// cell beside a block.
///
/// ```toml
/// [entity.Player]
/// color = "red"   # what it paints with at first
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Player {
    pub color: Paint,
}

impl Default for Player {
    fn default() -> Self {
        Self { color: Paint::Red }
    }
}

impl Component for Player {}

/// What the player's colour shows on: a mesh under the [`Player`] entity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerBody {}

impl Component for PlayerBody {}

/// Its entity gets okami's `NavGraph` of every way to roll over the level's
/// blocks, made by [`Navigation`](crate::navigation::Navigation): what
/// `find_path` finds the player's way through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RollGraph {}

impl Component for RollGraph {}

/// The character controller (`scenes/controller.scene.toml`): shows where
/// the player can go. Of its scene's behaviours, `steer` sends it there,
/// `hints` says what to show.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct CharacterController {
    /// How wide its lines are, in pixels: the outline of the place under the
    /// mouse and the way there are drawn in proportion.
    pub line_width: f32,
    /// Shown now: keyed by its scene's state machine, `controller`, hidden
    /// while the player is on its way.
    pub show: bool,
}

impl Default for CharacterController {
    fn default() -> Self {
        Self { line_width: 3.0, show: true }
    }
}

impl Component for CharacterController {}

// ---- made as the game runs ---------------------------------------------------------

/// A block's face, as drawn: made by the level for every face a player
/// could reach (one with no block against it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub at: BlockFace,
    pub paint: Paint,
}

impl Component for Tile {}

/// How far the player is on its way: given to it by the timeline that rolls
/// it ([`roll_timeline`](crate::behaviours)), each time it lands; answered
/// by the painting ([`PlayerPaint`](crate::player::PlayerPaint)).
#[derive(Clone, Debug, PartialEq)]
pub struct Standing {
    /// Every face it has rolled onto since it set out, in order. All of
    /// them, not the last alone: two landings in one long step both count.
    pub landed: Vec<BlockFace>,
}

impl Component for Standing {}

/// The way to show, on the controller: given to it by its behaviour `hints`
/// ([`draw_path`](crate::behaviours)) when what's under the mouse changes,
/// drawn every step by [`DrawHints`](crate::controller::DrawHints).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathHint {
    /// The rolls there, in order; none: nothing to show.
    pub rolls: Vec<Move>,
}

impl Component for PathHint {}

/// Where the player stands and its colour: kept on the [`Player`] entity by
/// the painting ([`PlayerPaint`](crate::player::PlayerPaint)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerState {
    /// The cell it's in: it stands on every block beside it
    /// ([`grid::contacts`](crate::grid::contacts)).
    pub cell: IVec3,
    pub color: Paint,
}

impl Component for PlayerState {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landing_on_several_faces_at_once() {
        use Paint::*;
        assert_eq!(Red.after_landing([White, White]), Red);
        assert_eq!(Red.after_landing([White, Blue]), Blue);
        assert_eq!(Red.after_landing([Green, Blue]), Green);
    }

    #[test]
    fn a_block_reads_its_faces_by_name_and_every_field_is_a_choice() {
        let block: Block = toml::from_str("top = \"blue\"\nright_goal = \"red\"").unwrap();
        assert_eq!(block.paint(Face::PosY), Paint::Blue);
        assert_eq!(block.paint(Face::NegX), Paint::White);
        assert_eq!(block.goals().collect::<Vec<_>>(), [(Face::PosX, Paint::Red)]);
        // What the scene editor's Properties offers: a drop-down for each.
        let choices = okami_ecs::field_choices::<Block>();
        assert_eq!(choices.len(), 12);
        assert_eq!(choices["top"][0], "white");
        assert_eq!(choices["top_goal"][0], "none");
        // And its defaults are written out whole (all twelve shown).
        let defaults = toml::Value::try_from(Block::default()).unwrap();
        assert_eq!(defaults.as_table().map(|t| t.len()), Some(12));
    }
}
