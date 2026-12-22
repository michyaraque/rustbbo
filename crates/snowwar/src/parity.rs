use crate::{Desync, Effect, Game, GhostMode, ObjectView, Posture, SoundCue, TilePosition};
use proto::messages::games::*;
use proto::messages::{StuffData, StuffValues};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;

fn golden() -> Vec<Value> {
    let packed = include_bytes!("../tests/golden/matches.json.gz");
    let mut json = String::new();
    flate2::read::GzDecoder::new(&packed[..]).read_to_string(&mut json).unwrap();
    serde_json::from_str(&json).unwrap()
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn int(value: &Value) -> i32 {
    value.as_i64().and_then(|value| i32::try_from(value).ok()).unwrap_or_else(|| panic!("not an integer: {value}"))
}

fn longs(value: &Value) -> Vec<i64> {
    list(value).iter().map(|value| value.as_i64().unwrap()).collect()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

fn record<T>(values: &[Value], parse: impl Fn(&mut proto::wire::Reader) -> proto::wire::WireResult<T>) -> T {
    let bytes: Vec<u8> = values.iter().flat_map(|value| int(value).to_be_bytes()).collect();
    parse(&mut proto::wire::Reader::new(&bytes)).unwrap()
}

fn human(values: &[Value]) -> HumanData {
    HumanData { variables: record(values, HumanVariables::parse), ..Default::default() }
}

fn object(value: &Value) -> GameObject {
    let values = &list(value)[1..];
    match int(&value[0]) {
        HUMAN_OBJECT => GameObject::Human(human(values)),
        SNOWBALL_OBJECT => GameObject::Snowball(record(values, SnowballData::parse)),
        MACHINE_OBJECT => GameObject::Machine(record(values, MachineData::parse)),
        PILE_OBJECT => GameObject::Pile(record(values, PileData::parse)),
        TREE_OBJECT => GameObject::Tree(record(values, TreeData::parse)),
        SNOWMAN_OBJECT => GameObject::Snowman(record(values, SnowmanData::parse)),
        other => panic!("object type {other}"),
    }
}

fn event(values: &[Value]) -> TimedEvent {
    let at = |index: usize| int(&values[index]);
    let trajectory = |index: usize| Trajectory(at(index));
    let event = match at(1) {
        1 => GameEvent::HumanLeft { human: at(2) },
        2 => GameEvent::MoveTarget { human: at(2), x: at(3), y: at(4) },
        3 => GameEvent::ThrowAtHuman { human: at(2), target: at(3), trajectory: trajectory(4) },
        4 => GameEvent::ThrowAtPosition { human: at(2), x: at(3), y: at(4), trajectory: trajectory(5) },
        7 => GameEvent::MakeSnowball { human: at(2) },
        8 => GameEvent::CreateSnowball { snowball: at(2), human: at(3), x: at(4), y: at(5), trajectory: trajectory(6) },
        11 => GameEvent::MachineCreatesSnowball { machine: at(2) },
        12 => GameEvent::TakeFromMachine { human: at(2), machine: at(3) },
        13 => GameEvent::SnowmanWave { snowman: at(2), wave: at(3), enemies: at(4) },
        14 => GameEvent::CreateBot(Box::new(human(&values[3..]))),
        15 => GameEvent::SnowmanFinish { snowman: at(2), outcome: SnowmanOutcome::from_wire(at(3)).unwrap() },
        other => panic!("event type {other}"),
    };
    TimedEvent { subturn: at(0), event }
}

fn status(value: &Value) -> GameStatus {
    let events = list(&value["events"]).iter().map(|value| event(list(value))).collect();
    GameStatus { turn: int(&value["turn"]), checksum: int(&value["checksum"]), events }
}

fn level(value: &Value) -> GameLevel {
    let fuse = |value: &Value| FuseObject {
        name: String::new(),
        id: 0,
        x: int(&value["x"]),
        y: int(&value["y"]),
        x_dimension: int(&value["xDimension"]),
        y_dimension: int(&value["yDimension"]),
        height: int(&value["height"]),
        direction: int(&value["direction"]),
        altitude: 0,
        can_stand_on: value["canStandOn"].as_bool().unwrap(),
        data: StuffData { state: String::new(), values: StuffValues::Legacy, ..StuffData::default() },
    };
    GameLevel {
        width: int(&value["width"]),
        height: int(&value["height"]),
        height_map: text(&value["heightMap"]).to_owned(),
        fuse_objects: list(&value["fuseObjects"]).iter().map(fuse).collect(),
    }
}

fn dump(object: ObjectView) -> Vec<i64> {
    let (mut values, active) = match object {
        ObjectView::Human(human) => {
            let mut values = human.variables().to_vec();
            let posture = match human.posture() {
                Posture::Stand => 0,
                Posture::Run => 1,
                Posture::Throw => 2,
                Posture::Pick => 3,
                Posture::DieBack => 4,
            };
            values.extend([human.is_moving.into(), human.throw_timer.into(), human.pick_timer.into(), posture]);
            (values, human.active)
        }
        ObjectView::Snowball(snowball) => (snowball.variables().to_vec(), snowball.active),
        ObjectView::Machine(machine) => (machine.variables().to_vec(), machine.active),
        ObjectView::Pile(pile) => (pile.variables().to_vec(), pile.active),
        ObjectView::Tree(tree) => (tree.variables().to_vec(), tree.active),
        ObjectView::Snowman(snowman) => (snowman.variables().to_vec(), snowman.active),
    };
    values.push(active.into());
    values
}

#[derive(Default)]
struct Expected {
    order: Vec<i64>,
    objects: HashMap<i64, Vec<i64>>,
    scores: Vec<i64>,
}

impl Expected {
    fn apply(&mut self, frame: &Value) {
        if frame.get("order").is_some() {
            self.order = longs(&frame["order"]);
        }
        if frame.get("scores").is_some() {
            self.scores = longs(&frame["scores"]);
        }
        for delta in list(&frame["delta"]) {
            let id = delta[0].as_i64().unwrap();
            if delta[1].is_array() {
                let values = self.objects.get_mut(&id).unwrap();
                longs(&delta[1]).chunks(2).for_each(|change| values[change[0] as usize] = change[1]);
            } else {
                self.objects.insert(id, longs(delta)[1..].to_vec());
            }
        }
    }

    fn assert_matches(&self, game: &Game, place: &str) {
        let objects: Vec<Vec<i64>> = game.stage().objects().map(dump).collect();
        let order: Vec<i64> = objects.iter().map(|values| values[0]).collect();
        assert_eq!(order, self.order, "objects at {place}");
        for values in &objects {
            assert_eq!(values, &self.objects[&values[0]], "object {} at {place}", values[0]);
        }
        let scores: Vec<i64> = game.stage().team_scores().iter().map(|score| i64::from(*score)).collect();
        assert_eq!(scores, self.scores, "scores at {place}");
    }
}

fn describe(effect: Effect, own: Option<i32>) -> Option<Value> {
    Some(match effect {
        Effect::Sound(SoundCue::GetSnowball) => "get".into(),
        Effect::Sound(SoundCue::Hit) => "hit".into(),
        Effect::Sound(SoundCue::KnockDown) => "down".into(),
        Effect::Sound(SoundCue::Miss) => "miss".into(),
        Effect::Sound(SoundCue::Throw) => "throw".into(),
        Effect::SnowballWaitOver { human } if Some(human) == own => "ready".into(),
        Effect::PlayerHit { victim, .. } if Some(victim) == own => "loss".into(),
        Effect::PlayerHit { attacker, .. } if Some(attacker) == own => "gain".into(),
        Effect::OutOfSync(Desync::Behind) => 16_711_935.into(),
        Effect::OutOfSync(Desync::Checksum) => 16_711_680.into(),
        Effect::OutOfSync(Desync::Requested) => 255.into(),
        Effect::OutOfSync(Desync::Ghost) => 65_280.into(),
        _ => return None,
    })
}

fn assert_effects(game: &mut Game, frame: &Value, place: &str) {
    let own = game.own_id();
    let (mut log, mut removed) = (Vec::new(), Vec::new());
    for effect in game.drain_effects() {
        match effect {
            Effect::HumanRemoved { human } => removed.push(vec![i64::from(human)]),
            Effect::SnowballRemoved { snowball, splash } => removed.push(vec![snowball.into(), splash.is_some().into()]),
            other => log.extend(describe(other, own)),
        }
    }
    assert_eq!(log, list(&frame["log"]), "effects at {place}");
    let expected: Vec<Vec<i64>> = list(&frame["removed"]).iter().map(longs).collect();
    assert_eq!(removed, expected, "removed objects at {place}");
}

fn command(game: &mut Game, command: &Value) -> Option<Value> {
    let at = |index: usize| int(&command[index]);
    let tile = || TilePosition { x: at(1), y: at(2) };
    Some(match text(&command[0]) {
        "move" => game.move_to(tile()).map(|sent| serde_json::json!(["move", sent.x, sent.y, sent.turn, sent.subturn]))?,
        "make" => game.make_snowball().map(|sent| serde_json::json!(["make", sent.turn, sent.subturn]))?,
        "position" => {
            let sent = game.throw_at(tile(), Trajectory(at(3)))?;
            serde_json::json!(["position", sent.x, sent.y, sent.trajectory.0, sent.turn, sent.subturn])
        }
        _ => {
            let sent = game.throw_at_human(at(1), Trajectory(at(2)))?;
            serde_json::json!(["human", sent.human, sent.trajectory.0, sent.turn, sent.subturn])
        }
    })
}

fn play(scenario: &Value) {
    let name = text(&scenario["name"]);
    let mode = GameMode::from_wire(int(&scenario["mode"])).unwrap();
    let ghost = match text(&scenario["ghost"]) {
        "off" => GhostMode::Disabled,
        "immediate" => GhostMode::Immediate,
        _ => GhostMode::OnSchedule,
    };
    let teams = if mode == GameMode::DeathMatch { 1 } else { 2 };
    let mut game = Game::new(&level(&scenario["level"]), mode, teams, int(&scenario["ownUser"]), ghost);
    game.start(list(&scenario["objects"]).iter().map(object).collect());
    let mut expected = Expected::default();
    expected.apply(&scenario["initial"]);
    expected.assert_matches(&game, name);
    for (index, step) in list(&scenario["steps"]).iter().enumerate() {
        list(&step["statuses"]).iter().for_each(|pending| game.receive(status(pending)));
        if let Some(full) = step.get("full") {
            let objects = list(&full["objects"]).iter().map(object).collect();
            game.synchronize(FullGameStatus { objects, teams, status: status(full), mode, ..Default::default() });
        }
        for (subturn, frame) in list(&step["frames"]).iter().enumerate() {
            let place = format!("{name}, turn {index}, frame {subturn}");
            let mut sent: Vec<Value> = frame.get("command").and_then(|value| command(&mut game, value)).into_iter().collect();
            let request = game.advance(frame["ms"].as_f64().unwrap());
            sent.extend(request.map(|request| serde_json::json!(["full", request.reason])));
            assert_eq!(sent, list(&frame["sent"]), "messages at {place}");
            expected.apply(frame);
            expected.assert_matches(&game, &place);
            assert_effects(&mut game, frame, &place);
            if frame.get("checksum").is_some() {
                let checksum = longs(&frame["checksum"]);
                let turn = i32::try_from(checksum[0]).unwrap();
                assert_eq!(game.arena().checksum(turn), Some(checksum[1]), "checksum at {place}");
            }
        }
    }
}

#[test]
fn matches_stay_identical_to_the_reference() {
    golden().iter().for_each(play);
}
