//! The game rendered offscreen at a moment, as a PNG: to look at a change
//! without a window (and without clicking).
//!
//! ```sh
//! cargo run -p blocks --example snapshot -- <seconds> <out.png> [moves] [keys]
//! ```
//!
//! `moves`: where to send the player from 0.25 s on, one after another, by
//! the signal the controller sends (`move`), e.g. `0,1,-1,+y;0,2,-1,-x` (for each, the cell x,y,z
//! to go to, however far, and the normal of a face it stands on there).
//! `keys`: keys pressed from 0.25 s on, one every [`KEY_EVERY`] seconds, e.g.
//! `ArrowLeft,KeyW` (the camera's: 0.3 s a turn).

use std::path::PathBuf;

use blocks::{
    components::PlayerState,
    grid::{BlockFace, Face},
    signals::Signal,
};
use okami_block::{Block, In, Io, Outbox, Ports};
use okami_core::{Key, KeyEvent, Modifiers, Timestamp};
use okami_ecs::Query;
use okami_engine::input::KEY_INPUT;
use okami_sim::{BehaviourValue, SIGNALS, SIM_STEP, SignalMail, SimStep, TimelineEnd};
use okami_visual::glam::IVec3;

/// Seconds from one key to the next.
const KEY_EVERY: f64 = 0.4;

/// Sends the player to each place in turn, from 0.25 s: the next once it
/// stands at the last, its timeline over (until then it refuses).
#[derive(Ports)]
struct Script {
    #[input(requests = SIM_STEP)]
    step: In<SimStep>,
    #[input]
    players: In<Query<(PlayerState,)>>,
    #[input]
    timelines: In<Query<(TimelineEnd,)>>,
    #[outbox(requests = SIGNALS)]
    signals: Outbox<SignalMail>,
    steps: Vec<BlockFace>,
    /// How many were sent.
    sent: usize,
    /// As the window's keys (there's no window here).
    #[outbox(provides = KEY_INPUT)]
    key_input: Outbox<KeyEvent>,
    keys: Vec<Key>,
    pressed: usize,
}

impl Block for Script {
    fn process(&mut self, io: &Io) {
        let time = io.read(self.step).time;
        if time < 0.25 {
            return;
        }
        if let Some(&key) = self.keys.get(self.pressed).filter(|_| time >= 0.25 + KEY_EVERY * self.pressed as f64) {
            let event = KeyEvent { time: Timestamp::default(), key, pressed: true, repeat: false, modifiers: Modifiers::default() };
            io.send(self.key_input, event);
            self.pressed += 1;
        }
        let players = io.read(self.players);
        let players = players.view();
        let Some((player, (state,))) = players.iter().next() else { return };
        let rolling = io.read(self.timelines).view().iter().next().is_some();
        let there = self.sent == 0 || !rolling && self.steps[self.sent - 1].cell() == state.cell;
        if let Some(to) = self.steps.get(self.sent).filter(|_| there) {
            let value = BehaviourValue::Vec3(to.to_point());
            // `arrived` would go to the player itself, which ignores it.
            io.send(self.signals, SignalMail { to: player, signal: Signal::Move.into(), value, from: player });
            self.sent += 1;
        }
    }
}

fn parse_steps(text: &str) -> Result<Vec<BlockFace>, String> {
    text.split(';')
        .filter(|s| !s.trim().is_empty())
        .map(|step| {
            let parts: Vec<&str> = step.split(',').map(str::trim).collect();
            let [x, y, z, up] = parts[..] else { return Err(format!("{step:?}: x,y,z,up")) };
            let n = |v: &str| v.parse::<i32>().map_err(|e| format!("{v:?}: {e}"));
            let up: Face = toml::Value::String(up.into()).try_into().map_err(|e| format!("{up:?}: {e}"))?;
            Ok(BlockFace::under(IVec3::new(n(x)?, n(y)?, n(z)?), up))
        })
        .collect()
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let time: f64 = args.first().ok_or("usage: snapshot <seconds> <out.png> [moves] [keys]")?.parse().map_err(|e| format!("{e}"))?;
    let out = PathBuf::from(args.get(1).ok_or("usage: snapshot <seconds> <out.png> [moves] [keys]")?);
    let steps = parse_steps(args.get(2).map_or("", String::as_str))?;
    let keys = args.get(3).map_or("", String::as_str).split(',').map(str::trim).filter(|k| !k.is_empty());
    let keys: Vec<Key> = keys.map(|k| Key::from_name(k).ok_or(format!("no key is named {k:?}"))).collect::<Result<_, _>>()?;

    let project = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let content = project.join("target/snapshot-content");
    let image = okami_examples::headless::render_project(
        &project,
        move |game| {
            blocks::game(game)?;
            let script = Script {
                step: In::default(),
                players: In::default(),
                timelines: In::default(),
                signals: Outbox::default(),
                steps: steps.clone(),
                sent: 0,
                key_input: Outbox::default(),
                keys: keys.clone(),
                pressed: 0,
            };
            game.add("script", script);
            Ok(())
        },
        time,
        (960, 540),
        &content,
    )?;
    image::save_buffer(&out, &image.pixels, image.width, image.height, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    println!("wrote {}", out.display());
    Ok(())
}
