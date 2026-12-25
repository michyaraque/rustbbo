//! How far a plugin gets, the same in the client and in the pretend one of the tests.

use std::time::Duration;

/// How many things a plugin can ask the client in one go.
pub const MOST_CALLS: u32 = 10_000;
/// The shortest time between two runs of a method with `#[every]`.
pub const SHORTEST_PERIOD: Duration = Duration::from_millis(100);
/// The shortest time a timer waits.
pub const SHORTEST_WAIT: Duration = Duration::from_millis(50);
/// How many timers a plugin can have at the same time.
pub const MOST_TIMERS: usize = 64;
/// How many questions of a plugin wait for the player at the same time.
pub const MOST_QUESTIONS: usize = 3;
/// How many ghosts a plugin can have in the room, including hidden ones.
pub const MOST_GHOSTS: usize = 200;
/// The most bytes in a ghost's furni code or the text selecting what to paint.
pub const LONGEST_SCENERY_TEXT: usize = 500;
/// The letters of the longest thing that is said, or written in the chat box.
pub const LONGEST_SPEECH: usize = 100;
/// The letters of the longest motto.
pub const LONGEST_MOTTO: usize = 38;
/// How often what is open is drawn again although nothing happens.
pub const REDRAW: Duration = Duration::from_millis(250);
/// The letters of the longest address a plugin can ask for.
pub const LONGEST_ADDRESS: usize = 2_000;
