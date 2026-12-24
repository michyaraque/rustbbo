use proto::messages::{
    CinematicDarkness, CinematicEasing, CinematicFx, CinematicLight, CinematicMove, CinematicOperation, CinematicOperations,
    CinematicSpeech, CinematicStart, RoomObjectCategory, RoomObjectRef,
};
use proto::wire::Reader;

use super::room::Sink;

const COMMAND: &str = ":cinema";
const ROOM_ID: i32 = 1;
const ALMA: RoomObjectRef = RoomObjectRef { category: RoomObjectCategory::User, id: 1 };
const FIRST_FURNI: RoomObjectRef = RoomObjectRef { category: RoomObjectCategory::Furniture, id: 1000 };
const START_MS: i32 = 800;
pub const COMPOSERS: [&str; 2] = ["WiredCinematicSkip", "WiredCinematicSpeechResult"];

fn start() -> CinematicOperation {
    CinematicOperation::Start(CinematicStart {
        allow_zoom: true,
        allow_skip: true,
        allow_clicking_furni: true,
        zoom_percent: 200,
        duration_ms: START_MS,
        ..CinematicStart::default()
    })
}

fn stop() -> CinematicOperation {
    CinematicOperation::Stop { duration_ms: START_MS, stop_effects: true }
}

fn fx(kind: i32, strength_percent: i32) -> CinematicOperation {
    CinematicOperation::Effect(CinematicFx { kind, duration_ms: 60_000, strength_percent, shake: true })
}

fn speech(message_id: i32, text: &str) -> CinematicOperation {
    CinematicOperation::Speech(CinematicSpeech {
        speaker: ALMA,
        timeout_ms: 0,
        reveal: true,
        next_delay_ms: Some(0),
        message_id,
        speaker_on_right: message_id % 2 == 0,
        text: text.into(),
    })
}

fn darkness(shape: i32) -> CinematicOperation {
    let light = CinematicLight { amount_percent: 85, radius: 2, shape, edge: 1, target: ALMA };
    CinematicOperation::Darkness(CinematicDarkness { light: Some(light), smooth: true })
}

fn scene(name: &str, option: i32) -> Option<Vec<CinematicOperation>> {
    Some(match name {
        "" => vec![start(), CinematicOperation::Follow(ALMA), speech(1, "Welcome to the [b]demo[/b] scene, [red]<visitor>[/red]!")],
        "table" => vec![start(), CinematicOperation::Follow(ALMA), speech(3, "[b]Team[/b][a][b]Points[/b]\nReds[a]1200\n[blue]Blues[/blue][a]85")],
        "move" => vec![
            start(),
            CinematicOperation::Move(CinematicMove {
                duration_ms: 1500,
                easing: CinematicEasing::EaseInOut,
                location: [2.0, 2.0, 0.0],
                target: FIRST_FURNI,
            }),
        ],
        "shake" => vec![start(), CinematicOperation::Shake { duration_ms: 60_000, strength: 8 }],
        "fx" => vec![start(), fx(option, 100)],
        "dark" => vec![start(), CinematicOperation::Follow(ALMA), darkness(option)],
        "night" => vec![darkness(option)],
        "stop" => vec![stop()],
        _ => return None,
    })
}

fn play(out: &mut impl Sink, operations: Vec<CinematicOperation>) -> Result<(), String> {
    let message = CinematicOperations { room_id: ROOM_ID, operations };
    out.send("WiredCinematicOperations", |w| message.write(w))
}

pub fn command(out: &mut impl Sink, text: &str) -> Result<bool, String> {
    let mut words = text.split_whitespace();
    if words.next() != Some(COMMAND) {
        return Ok(false);
    }
    let name = words.next().unwrap_or_default();
    let option = words.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let Some(operations) = scene(name, option) else { return Ok(false) };
    play(out, operations).map(|()| true)
}

pub fn handle(out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
    if name == COMPOSERS[0] {
        return play(out, vec![stop()]);
    }
    let (_, message, result) = (r.int().unwrap_or(0), r.int().unwrap_or(0), r.int().unwrap_or(0));
    if message == 1 && result == 0 {
        return play(
            out,
            vec![speech(2, "This second line stands on the right, and it is long enough to need more than one row of text. Say \":life\" or read example.com/scenes.")],
        );
    }
    play(out, vec![stop()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_is_known_by_its_name() {
        for name in ["", "move", "shake", "fx", "dark", "night", "stop"] {
            assert!(scene(name, 0).is_some_and(|operations| !operations.is_empty()), "{name}");
        }
        assert_eq!(scene("other", 0), None);
    }
}
