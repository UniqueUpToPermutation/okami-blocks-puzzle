# blocks-game

An okami project: a puzzle game. You are a cube rolling over a floating
collection of blocks, with no gravity (walls and ceilings are floors
too). You stand on every block face you touch: at the foot of a wall, both
the floor and the wall, and you can roll on from either. Landing on a white face paints it your colour; landing on a painted
face gives you its colour. A level asks for certain faces in certain
colours (the rings); paint them all to finish it. Landing on several faces
at once paints all the white ones in the colour you came with; a painted one
gives you its colour (if several are, the one you rolled onto first).

**Play:** `cargo run -p app`, or ▶ in the scene editor with `level.scene.toml`
open. Click any face you can
reach, however far, and you roll there by the shortest way: under the mouse
it fills with your colour, and a line shows the way you'll take, faint where
blocks hide it. Every face you land on along the way counts. The arrows or
WASD turn the camera a quarter around the level: left, right, over the top
or underneath.

**The game** (`crates/blocks`):

- `grid.rs`: the rules of moving (which faces it stands on, rolling flat or
  over an edge) and
  how a roll turns. Plain maths, unit-tested.
- `level.rs`: lays a tile on every reachable face, draws and checks goals.
- `signals.rs`: the signals behaviours send one another: an enum, with what
  each is for. Add a variant to have a new one; VS Code offers them in a
  drop-down, and a scene naming another doesn't load.
- `behaviours.rs`: the game's own blocks for behaviours: `face_at` (the
  face a raycast hit), `roll_timeline` (makes the timeline that rolls
  the player all along a path), `draw_path` (shows the way along one),
  `quarter_turn` (makes the timeline that turns the camera).
- `navigation.rs`: okami's `NavGraph` of every way to roll over the blocks
  (a node per empty cell beside a block, an edge per roll), put on the
  entity with a `RollGraph` and made again when a block moves.
- `player.rs`: paints where the player lands, colours its body.
- `controller.rs`: draws the way `draw_path` was given (a `PathHint` on the
  controller) every step, with okami's debug drawing.

**Moving is three behaviours**, graphs in the scenes, edited in VS Code's
Behaviours tab:

- `steer` (`controller.scene.toml`): a click → `raycast` → `face_at` → the
  signal `move` to the player (beside it in the level, found by its tag,
  `player`: tags are declared in `config/engine.toml`). Then it waits for
  `arrived` (or `refused`). Its state machine, `controller`, remembers which
  (`ready` or `waiting`: a click counts only in `ready`, asked with
  `in_state`) and hides the way meanwhile: its states' animations key
  `CharacterController.show`.
- `hints` (`controller.scene.toml`, on the same entity as `steer`): the mouse
  moves → `raycast` → `face_at` → `find_path` from where the player is →
  `draw_path`. It's asked again when the player has `arrived`, as the mouse
  may not have moved.
- `move` (`player.scene.toml`): on `move`, if its state machine, `player`,
  is `idle` (otherwise it answers `refused`), it finds the way with okami's
  `find_path` (A* through the `NavGraph` on the level's `blocks`, found by its
  tag, `navigation`), and makes one timeline in the level for all of it, which also says
  each face it lands on (`Standing`: `player.rs` paints them). When that's
  over (`roll_timeline`'s `then` waits for it), it answers `arrived` to
  whoever asked. How long each roll takes is its variable `roll_time`.

**The camera is another**, `turn` (`camera.scene.toml`): each key sends it the
signal `turn` with the axis to turn about; `quarter_turn` makes the timeline.
Pressed while it's turning (its state machine, `camera`, says so), the last
key is kept in `next` and done after. `turn_time` is how long a quarter takes.
It turns about where its instance is in the level.

**Scenes** (`content/scenes`): `level.scene.toml` (the default: blocks,
each a `Block` + `BoxCollider` + mesh; lights; one instance each of
the next three), `player.scene.toml` (the player and its *idle*/*rolling*
state machine), `controller.scene.toml` (the controller's settings),
`camera.scene.toml` (the camera, on the rig that turns it).
Meshes and materials: `content/blocks.gen.toml`.

**Look without a window:** `cargo run -p blocks --example snapshot --
<seconds> <out.png> ["x,y,z,up;..."] ["ArrowLeft,KeyW"]` renders the game
offscreen at that moment, optionally sending the player from place to place
and pressing keys first.

- `config/engine.toml`: which modules the engine creates, and their settings.
- `content/`: textures, sounds and other assets.
- `crates/`: this project's code. `app` is the binary; add module crates
  next to it and register them in `app/src/main.rs`.
- `.okami/`: okami itself, a git submodule pinned to the commit this project
  builds against.

Clone it with `git clone --recurse-submodules <url>` (or run
`git submodule update --init` after a plain clone): without `.okami` it
can't build.

**Changing okami for this project:** edit it in `.okami`, commit there, then
commit the project (its `.okami` shows as changed: the new commit it points
at). `git push` in the project pushes okami's new commits first. To take a
newer okami: `git -C .okami pull`, then commit the project. A new project
sets these for itself (`git config` in the project; do the same in a clone):

    git config submodule.recurse true
    git config push.recurseSubmodules on-demand

Run it with `cargo run -p app` (or the VS Code task "okami: run project").
With the okami VS Code extension open, **okami Debugging** in the activity bar
can draw the navigation graph over the level while it plays (*Visualizers*), and
the engine's workstreams and compute
graph show up there.
