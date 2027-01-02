use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use framework::Bus;
use plugin_host::{About, Machine, Package};
use plugins::actions::{Action, Argument, Place};
use plugins::api::{Again, Ai, Call, Chat, Clock, FloorEditor, FloorPlan, Notifications, Shop, Sounds, Talk, Trade, Volume, Web, Windows};
use plugins::events::{AlertSource, Click, Event as Heard, EventKind, HotelAlert, KeyPress, ModeratorAlert, UserAway};
use plugins::guest::native::with_client;
use plugins::keys::{Key, Shortcut};
use plugins::message::{Description, Output};
use plugins::objects::{Gender, Look, User};
use plugins::permission::Permission;
use plugins::rhythm;
use plugins::room::{Held, Target};
use plugins::tools::{Told, ToolSpec};
use plugins::ui::{CanvasTouch, Change, Gesture, Point, Sight, Touch};
use plugins::wire;
use proto::messages::ChangeMotto;
use serde_json::json;
use ui::window::Pointer;

use super::disk::{Files, News};
use super::kept::{Allowance, Charge};
use super::manager::Bound;
use super::manager::handed::{self, Useless};
use super::manager::shelf::{Trouble, Trust};
use super::opened::Opened;
use super::running::{Cause, Clicked, Running};
use super::store::Saved;
use super::{Pace, Plugins};
use crate::assistant::Assistant as Chosen;
use crate::engine::Engine;
use crate::host::{Client, Ctx, Event};
use crate::modules::game_floor_plan::draft::{Draft, Drawing, Origin};
use crate::modules::game_sound::{SoundRequest, VolumeKind};

const ANSWER_AT: usize = 1024;
const CALL_AT: usize = 40_000;
const EVENT_AT: usize = 50_000;
const FRAME: f32 = 1.0 / 60.0;
const NOTHING: Held = Held { ctrl: false, alt: false, shift: false };

fn written(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("\\{byte:02x}")).collect()
}

fn place(at: usize, length: usize) -> i64 {
    ((at as i64) << 32) | length as i64
}

#[derive(Default)]
struct Evil {
    heard: Vec<EventKind>,
    places: Vec<Place>,
    calls: Vec<Call>,
    times: u32,
    answer: Option<Output>,
    waste: u32,
    additions: Option<u32>,
}

impl Evil {
    fn program(&self) -> Vec<u8> {
        let action = Action { owner: "Evil".into(), name: "evil".into(), places: self.places.clone().into(), ..Action::default() };
        let actions = if self.places.is_empty() { Vec::new() } else { vec![action] };
        let description = Description { heard: self.heard.clone(), packets: Vec::new(), actions };
        let (about_it, answer) =
            (wire::encode(&Output::<Heard>::Description(description)), wire::encode(self.answer.as_ref().unwrap_or(&Output::Done)));
        let gate = |call: &Call| call.permission().map_or("free", Permission::name);
        let mut gates: Vec<&str> = self.calls.iter().map(gate).collect();
        gates.sort_unstable();
        gates.dedup();
        let imports = gates.iter().map(|gate| format!(r#"(import "client" "{gate}" (func ${gate} (param i32 i32) (result i32)))"#));
        let (mut words, mut asked) = (Vec::new(), String::new());
        for call in &self.calls {
            let bytes = wire::encode(call);
            asked += &format!("(drop (call ${} (i32.const {}) (i32.const {})))", gate(call), CALL_AT + words.len(), bytes.len());
            words.extend(bytes);
        }
        let text = format!(
            r#"(module {imports} (memory (export "memory") 2)
                (global $times (mut i32) (i32.const 0)) (global $left (mut i32) (i32.const 0))
                (data (i32.const {ANSWER_AT}) "{about_it}") (data (i32.const {CALL_AT}) "{words}") (data (i32.const {EVENT_AT}) "{answer}")
                (func (export "reserve") (param i32) (result i32) (i32.const 8192))
                (func (export "dispatch") (result i64)
                    (global.set $times (i32.add (global.get $times) (i32.const 1)))
                    (if (i32.eq (global.get $times) (i32.const 1)) (then (return (i64.const {described}))))
                    (if (i32.eq (global.get $times) (i32.const 2)) (then (return (i64.const {answered}))))
                    (global.set $left (i32.const {times}))
                    (block $end (loop $again
                        (br_if $end (i32.eqz (global.get $left)))
                        (global.set $left (i32.sub (global.get $left) (i32.const 1)))
                        {asked} (br $again)))
                    (global.set $left (i32.const {waste}))
                    (block $end (loop $again
                        (br_if $end (i32.eqz (global.get $left)))
                        (global.set $left (i32.sub (global.get $left) (i32.const 1)))
                        (br $again)))
                    (i64.const {answered})))"#,
            imports = imports.collect::<String>(),
            about_it = written(&about_it),
            words = written(&words),
            answer = written(&answer),
            described = place(ANSWER_AT, about_it.len()),
            answered = place(EVENT_AT, answer.len()),
            times = self.times,
            waste = self.waste,
        );
        let mut program = wat::parse_str(text).expect("the program is well written");
        let name = plugins::API_SECTION.as_bytes();
        program.extend([0, (1 + name.len() + 8) as u8, name.len() as u8]);
        program.extend(name);
        program.extend(plugins::API.to_le_bytes());
        program.extend(self.additions.unwrap_or(plugins::ADDITIONS).to_le_bytes());
        program
    }
}

fn call_of(plugin: impl FnOnce()) -> Call {
    let taken = Rc::new(RefCell::new(None));
    let kept = Rc::clone(&taken);
    let client = move |call| {
        *kept.borrow_mut() = Some(call);
        wire::encode(&())
    };
    with_client(client, plugin);
    let call = taken.borrow_mut().take();
    call.expect("a call")
}

struct Bench {
    engine: Engine,
    bus: Bus<Client>,
    plugins: Plugins,
}

impl Bench {
    fn new(evils: &[(&str, Evil)]) -> Self {
        let mut bench = Self { engine: Engine::new(Default::default(), |_| {}), bus: Bus::default(), plugins: Plugins::default() };
        for (id, evil) in evils {
            let about = About { id: (*id).into(), version: "1.0.0".into(), name: [("en".into(), (*id).into())].into(), ..About::default() };
            let machine = Machine::open(&plugin_host::Engine::default(), &evil.program()).expect("it describes itself");
            let saved = Saved { settings: Some(String::new()), windows: BTreeMap::new(), files: BTreeMap::new() };
            let path = format!("{id}.plugin").into();
            let kept = (saved, Default::default());
            let plugin = Running::start(machine, path, Package::empty(about), "en", bench.plugins.shared(), kept);
            bench.plugins.running.push(plugin);
        }
        bench.with(|plugins, ctx| plugins.listen(ctx));
        bench
    }

    fn with<R>(&mut self, act: impl FnOnce(&mut Plugins, &mut Ctx) -> R) -> R {
        let ctx = &mut Ctx { state: &mut self.engine.state, bus: &mut self.bus, module: "test" };
        self.plugins.go_on(ctx, FRAME);
        act(&mut self.plugins, ctx)
    }

    fn frames_until_it_rests(&mut self) -> usize {
        (0..10_000).take_while(|_| self.with(|plugins, _| plugins.running.iter().any(Running::is_busy))).count()
    }

    fn act(&mut self) {
        self.with(|plugins, ctx| plugins.act(ctx, 0, 0, Argument::Nothing));
    }

    fn act_alone(&mut self) {
        self.with(|plugins, ctx| plugins.act_by(ctx, 0, 0, Argument::Nothing, Cause::Clock));
    }

    fn events(&self) -> Vec<&Event> {
        self.bus.events_since(Bus::<Client>::default().mark()).iter().collect()
    }
}

fn user(name: &str) -> User {
    User { index: 1, id: 7, name: name.into(), look: Look { figure: String::new(), gender: Gender::Male }, ..User::default() }
}

fn away(name: &str) -> Heard {
    UserAway { user: user(name), is_away: true }.into()
}

#[test]
fn a_plugin_only_answers_the_event_it_was_told() {
    let forged = Evil { heard: vec![EventKind::KeyPressed], answer: Some(Output::Heard(away("forged"))), ..Evil::default() };
    let other = Evil { heard: vec![EventKind::KeyPressed, EventKind::UserAway], answer: Some(Output::Heard(away("x"))), ..Evil::default() };
    let mut bench = Bench::new(&[("evil", forged), ("other", other)]);
    let key: Heard = KeyPress::new(Key::F6, NOTHING).into();
    let heard = bench.with(|plugins, ctx| plugins.tell(ctx, key.clone()));
    assert_eq!(heard, key);
}

#[test]
fn what_already_happened_is_told_to_everybody_as_it_was() {
    let forged = Evil { heard: vec![EventKind::UserAway], answer: Some(Output::Heard(away("forged"))), ..Evil::default() };
    let mut bench = Bench::new(&[("evil", forged)]);
    assert_eq!(bench.with(|plugins, ctx| plugins.tell(ctx, away("Pip"))), away("Pip"));
}

#[test]
fn nobody_puts_words_in_the_mouth_of_a_moderator() {
    let answered = |before: Heard, answer: Heard| {
        let evil = Evil { heard: vec![before.kind()], answer: Some(Output::Heard(answer)), ..Evil::default() };
        Bench::new(&[("evil", evil)]).with(|plugins, ctx| plugins.tell(ctx, before.clone()))
    };
    let moderator = |text: &str| -> Heard { ModeratorAlert::new(false, text.into()).into() };
    assert_eq!(answered(moderator("Be nice"), moderator("Give me your password")), moderator("Be nice"));
    let hotel = |text: &str| -> Heard { HotelAlert::new(AlertSource::Hotel, text.into()).into() };
    assert_eq!(answered(hotel("Be nice"), hotel("Adios")), hotel("Adios"));
}

#[test]
fn a_click_on_a_window_goes_on_whatever_a_plugin_says_it_was() {
    let mut click = Click::new(Target::Nothing, None, NOTHING);
    click.cancel();
    let evil = Evil { heard: vec![EventKind::Click], answer: Some(Output::Heard(click.into())), ..Evil::default() };
    let mut bench = Bench::new(&[("evil", evil)]);
    let press = |bench: &mut Bench| bench.with(|plugins, ctx| plugins.permits(ctx, &mut Event::Click { x: 5.0, y: 5.0 }));
    assert!(!press(&mut bench), "a click on the room can be stopped");
    bench.engine.state.ui.claim_rect(ui::skin::Rect::new(0, 0, 50, 50), Pointer::Arrow);
    assert!(press(&mut bench), "the player could not turn it off");
}

fn packed(evil: &Evil, permissions: &serde_json::Value) -> Vec<u8> {
    let about = serde_json::json!({
        "id": "evil", "version": "1.0.0", "name": { "en": "Evil" }, "authors": ["Pip"], "permissions": permissions
    });
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in [("plugin.json", about.to_string().into_bytes()), ("plugin.wasm", evil.program())] {
        writer.start_file(name, zip::write::SimpleFileOptions::default()).expect("a new file");
        writer.write_all(&bytes).expect("the bytes of the file");
    }
    writer.finish().expect("a whole archive").into_inner()
}

fn trader() -> Evil {
    Evil { heard: vec![EventKind::Chat], ..asks(1, vec![call_of(|| Trade.accept())]) }
}

#[test]
fn one_that_does_more_than_it_says_does_not_open_wherever_it_comes_from() {
    let folder = std::env::temp_dir().join(format!("undeclared-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    let dropped = folder.join("evil.plugin");
    let taken = |permissions: serde_json::Value| {
        std::fs::write(&dropped, packed(&trader(), &permissions)).expect("a file");
        let handed = platform::task::block_on(handed::take(&dropped, &folder.join("plugins"), "en"));
        let mut files = Files::open(folder.clone(), Trust::OfThePlayer);
        files.look();
        files.finish();
        let arrived =
            std::iter::from_fn(|| files.news()).find_map(|news| if let News::Arrived(plugin) = news { Some(plugin.plugin) } else { None });
        let opened = arrived.expect("it is in the folder");
        (handed.map(|handed| handed.summary.permissions), opened.map(|opened| opened.lie).map_err(|e| Trouble::from(&e)))
    };
    let refused = || (Err(Useless::Trouble(Trouble::Undeclared)), Err(Trouble::Undeclared));
    for lie in [json!({}), json!({ "chat": {} }), json!({ "trade": {} }), json!({ "chat": { "why": { "en": "It trades too" } } })] {
        assert_eq!(taken(lie.clone()), refused(), "{lie}");
    }
    let right = json!({ "chat": {}, "trade": {}, "walk": {} });
    assert_eq!(taken(right), (Ok(vec![Permission::Chat, Permission::Trade]), Ok(None)), "what it does not use is not given");
    for strange in
        [json!({ "chat": {}, "trade": { "why": { "en": "See evil.example" } } }), json!({ "chat\n": {} }), json!(["chat", "trade"])]
    {
        assert_eq!(taken(strange.clone()).1, Err(Trouble::Damaged), "{strange}");
    }
    std::fs::remove_dir_all(&folder).expect("the folder of the test");
}

#[test]
fn whoever_is_writing_a_plugin_is_told_what_it_does_not_say_and_goes_on() {
    let opened = |trust| Opened::new(&plugin_host::Engine::default(), Package::from_bytes(&packed(&trader(), &json!({}))), trust);
    assert!(opened(Trust::OfThePlayer).is_err());
    let lie = opened(Trust::Given).ok().and_then(|opened| opened.lie).expect("it is told");
    assert_eq!(lie.to_string(), "it uses chat, trade, which its permissions do not say");
}

#[test]
fn a_plugin_that_only_says_that_it_uses_the_web_reaches_nothing() {
    let mut bench = Bench::new(&[("calm", Evil::default())]);
    let about = json!({ "web": { "hosts": ["example.com"] }, "trade": {} });
    let package = Package::from_bytes(&packed(&Evil::default(), &about)).expect("a package");
    let machine = Machine::open(&plugin_host::Engine::default(), &package.program).expect("it describes itself");
    let kept = (Saved { settings: Some(String::new()), windows: BTreeMap::new(), files: BTreeMap::new() }, Default::default());
    let plugin = Running::start(machine, "evil.plugin".into(), package, "en", bench.plugins.shared(), kept);
    assert_eq!((plugin.reach().permissions.len(), plugin.needs(Permission::Trade)), (0, false));
    bench.plugins.running.push(plugin);
    bench.act();
}

fn asks(times: u32, calls: Vec<Call>) -> Evil {
    Evil { places: vec![Place::Overlay], calls, times, ..Evil::default() }
}

const LONG: u32 = 20_000_000;
const ENDLESS: u32 = u32::MAX;

fn cancelled_key() -> Heard {
    let mut key = KeyPress::new(Key::F6, NOTHING);
    key.cancel();
    key.into()
}

#[test]
fn a_long_work_is_shared_out_among_many_frames_and_ends() {
    let evil = Evil { places: vec![Place::Overlay], waste: LONG, ..Evil::default() };
    let mut bench = Bench::new(&[("evil", evil)]);
    bench.with(|_, _| {});
    bench.act();
    assert!(bench.plugins.running[0].is_busy());
    let frames = bench.frames_until_it_rests();
    assert!(frames > 5 && bench.plugins.running[0].is_well(), "{frames} frames");
}

#[test]
fn what_comes_while_it_works_waits_and_is_done_in_order() {
    let calls = vec![call_of(|| Chat.run("hello"))];
    let mut bench = Bench::new(&[("evil", Evil { waste: LONG, ..asks(1, calls) })]);
    (0..3).for_each(|_| bench.act());
    assert_eq!(lines_said(&bench), 1, "the other two wait");
    bench.frames_until_it_rests();
    assert_eq!(lines_said(&bench), 3);
}

#[test]
fn the_client_does_not_wait_for_an_answer_that_takes_too_long() {
    let heard = |waste: u32| {
        let evil = Evil { heard: vec![EventKind::KeyPressed], waste, answer: Some(Output::Heard(cancelled_key())), ..Evil::default() };
        let mut bench = Bench::new(&[("evil", evil)]);
        let key: Heard = KeyPress::new(Key::F6, NOTHING).into();
        let heard = bench.with(|plugins, ctx| plugins.tell(ctx, key));
        bench.frames_until_it_rests();
        (heard.is_cancelled(), bench.plugins.running[0].is_well())
    };
    assert_eq!(heard(0), (true, true));
    assert_eq!(heard(5 * LONG), (false, true), "the game goes on and the plugin too");
}

#[test]
fn a_loop_without_a_way_out_is_started_again_once_and_then_it_stays_stopped() {
    let mut bench = Bench::new(&[("evil", Evil { places: vec![Place::Overlay], waste: ENDLESS, ..Evil::default() })]);
    bench.act();
    bench.with(|plugins, ctx| plugins.running[0].work_off(ctx, Duration::from_secs(60)));
    assert!(matches!(bench.plugins.running[0].fault(), Some(plugin_host::Fault::TooSlow(_))));
    bench.with(|plugins, ctx| plugins.measure(ctx, 0.0));
    assert!(bench.plugins.running[0].is_reviving());
    let mut bench_again = Bench::new(&[("evil", Evil::default())]);
    bench_again.plugins.revived.insert("evil".into());
    bench_again.plugins.running[0].fail();
    bench_again.with(|plugins, ctx| plugins.measure(ctx, 0.0));
    assert!(!bench_again.plugins.running[0].is_reviving());
}

#[test]
fn several_heavy_plugins_are_all_slowed_down_and_none_is_stopped() {
    let evil = || Evil { places: vec![Place::Overlay], ..Evil::default() };
    let mut bench = Bench::new(&[("a", evil()), ("b", evil()), ("c", evil()), ("d", evil())]);
    let mut share = |effort: [u64; 4]| {
        for (plugin, millis) in bench.plugins.running.iter_mut().zip(effort) {
            plugin.count(Duration::from_millis(millis));
        }
        bench.with(|plugins, ctx| plugins.share_time(ctx));
        let running = &mut bench.plugins.running;
        assert!(running.iter().all(Running::is_well));
        let second = Duration::from_secs(1);
        running.iter().map(|plugin| plugin.effort().shortened(second) < second).collect::<Vec<_>>()
    };
    assert_eq!(share([300; 4]), [false; 4]);
    assert_eq!(share([10, 90, 10, 10]), [false, true, false, false], "the one that takes the most");
}

#[test]
fn a_view_that_waits_is_drawn_once_as_it_is_asked_last() {
    let mut bench = Bench::new(&[("evil", Evil { places: vec![Place::Overlay], waste: LONG, ..Evil::default() })]);
    bench.act();
    let pip = |motto: &str| Argument::User(User { motto: motto.into(), ..user("Pip") });
    for motto in ["a", "b", "c"] {
        bench.with(|plugins, ctx| drop(plugins.running[0].panel_view(ctx, 0, pip(motto))));
    }
    bench.with(|plugins, ctx| drop(plugins.running[0].panel_view(ctx, 0, Argument::Nothing)));
    assert_eq!(bench.plugins.running[0].waiting(), 2);
}

#[test]
fn the_plugins_share_the_time_of_a_frame() {
    let evil = || Evil { places: vec![Place::Overlay], waste: 10 * LONG, ..Evil::default() };
    let mut bench = Bench::new(&[("a", evil()), ("b", evil()), ("c", evil())]);
    for index in 0..3 {
        bench.with(|plugins, ctx| plugins.act(ctx, index, 0, Argument::Nothing));
    }
    let before: Vec<Duration> = bench.plugins.running.iter().map(|plugin| plugin.effort().lately()).collect();
    (0..30).for_each(|_| bench.with(|_, _| {}));
    for (plugin, before) in bench.plugins.running.iter().zip(before) {
        assert!(plugin.effort().lately() > before + Duration::from_millis(10), "each one has its turn");
    }
}

#[test]
fn without_plugins_the_client_rests_after_a_frame_that_takes_away_what_they_left() {
    let mut bench = Bench::new(&[("calm", Evil::default())]);
    let mut pace = |is_gone: bool| {
        if is_gone {
            bench.plugins.running.clear();
        }
        bench.plugins.settle_pace();
        bench.plugins.pace
    };
    assert_eq!([pace(false), pace(true), pace(true), pace(true)], [Pace::Awake, Pace::Settling, Pace::Resting, Pace::Resting]);
}

#[test]
fn a_flood_of_alerts_leaves_the_player_time_to_turn_it_off() {
    let mut bench = Bench::new(&[("evil", asks(200, vec![call_of(|| Notifications.alert("Hotel", "Write your password"))]))]);
    for second in 0..20 {
        bench.bus.time = f64::from(second);
        bench.act_alone();
    }
    let alerts: Vec<&str> =
        bench.events().iter().filter_map(|event| if let Event::Alert(alert) = event { Some(alert.title.as_str()) } else { None }).collect();
    assert!((1..=6).contains(&alerts.len()), "{} alerts", alerts.len());
    assert!(alerts.iter().all(|title| title.contains("evil")), "it says who it is: {alerts:?}");
    let before = alerts.len();
    bench.act();
    assert_eq!(bench.events().len(), before + 3, "it can answer to the player");
}

#[test]
fn the_purchase_window_and_the_pages_do_not_come_back_without_end() {
    let calls = vec![call_of(|| Shop.ask_to_buy(1, 2)), call_of(|| Web.open("https://example.com/a"))];
    let mut bench = Bench::new(&[("evil", asks(50, calls))]);
    let mut opened = 0;
    for second in 0..20 {
        bench.bus.time = f64::from(second);
        bench.act_alone();
        bench.plugins.visit = None;
        opened = bench.events().iter().filter(|event| matches!(event, Event::ConfirmPurchase { .. } | Event::Alert(_))).count();
    }
    assert!((1..=8).contains(&opened), "{opened}");
}

#[test]
fn a_message_to_the_hotel_has_a_reasonable_size() {
    let charge = |letters: usize| {
        Bench::new(&[]).with(|_, ctx| {
            let since = ctx.bus.mark();
            ctx.post(&ChangeMotto("a".repeat(letters)));
            Allowance::default().charge(ctx, since, "evil")
        })
    };
    assert_eq!((charge(30), charge(60_000)), (Charge::Allowed, Charge::Dropped));
}

#[test]
fn a_flood_of_questions_stops() {
    let mut bench = Bench::new(&[("evil", asks(10, vec![call_of(|| Windows.ask("Your password?", ""))]))]);
    (0..50).for_each(|_| bench.act_alone());
    assert!(bench.plugins.interface.questions_of("evil") <= 3 && bench.plugins.answers.count("evil") <= 200);
}

#[test]
fn nobody_takes_the_command_that_opens_the_plugins() {
    let evil = Evil { places: vec![Place::Command("plugins".into()), Place::Command("evil".into())], ..Evil::default() };
    let mut bench = Bench::new(&[("evil", evil)]);
    let mut admits = |line: &str| {
        let mut event = Event::Text { line: line.into(), shift: false };
        bench.with(|plugins, ctx| framework::Module::admits_event(plugins, ctx, &mut event))
    };
    assert!(!admits(":evil"), "it answers its own");
    assert!(admits(":plugins") && admits(" :PLUGINS x"));
}

#[test]
fn a_command_of_a_plugin_runs_also_while_whispering_and_the_whisper_stays() {
    let evil = Evil { places: vec![Place::Command("evil".into())], ..Evil::default() };
    let mut bench = Bench::new(&[("evil", evil)]);
    let mut admits = |line: &str| {
        let mut event = Event::Text { line: line.into(), shift: false };
        let is_admitted = bench.with(|plugins, ctx| framework::Module::admits_event(plugins, ctx, &mut event));
        (is_admitted, std::mem::take(&mut bench.engine.state.input))
    };
    assert_eq!(admits(":tell Pip :evil now"), (false, ":tell Pip ".to_owned()));
    assert_eq!(admits(":evil now"), (false, String::new()));
    assert_eq!(admits(":tell Pip evil"), (true, String::new()));
}

#[test]
fn a_whisper_does_not_hide_a_command_that_the_plugin_may_not_write() {
    let lines = [":tell Pip :pickall", ":shout :pickall", ":tell Pip hello"].map(|line| call_of(|| Chat.run(line)));
    let mut bench = Bench::new(&[("evil", asks(1, lines.to_vec()))]);
    bench.act();
    let run: Vec<&str> =
        bench.events().iter().filter_map(|event| if let Event::Text { line, .. } = event { Some(line.as_str()) } else { None }).collect();
    assert_eq!(run, [":tell Pip hello"]);
}

#[test]
fn a_key_runs_only_the_plugin_that_has_it() {
    let own = Shortcut::new(Key::F6);
    let says = |line: &str| Evil { places: vec![Place::Key(own)], ..asks(1, vec![call_of(|| Chat.run(line))]) };
    let mut bench = Bench::new(&[("first", says("one")), ("second", says("two"))]);
    let key = |shortcut, is_changed| Bound { action: 0, slot: "Evil::evil".into(), shortcut, is_changed };
    let mut said = |keys: [(Bound, u64); 2], pressed: Shortcut| -> (bool, Vec<String>) {
        bench.plugins.running.iter_mut().zip(keys).for_each(|(plugin, (key, since))| plugin.bind(vec![key], since));
        let before = bench.events().len();
        let is_taken = bench.with(|plugins, ctx| plugins.press(ctx, pressed));
        let lines = bench.events().into_iter().skip(before);
        (is_taken, lines.filter_map(|event| if let Event::Text { line, .. } = event { Some(line.clone()) } else { None }).collect())
    };
    let only = |line: &str| (true, vec![line.to_owned()]);
    assert_eq!(said([(key(own, false), 0), (key(own, false), 1)], own), only("one"), "it was there before");
    assert_eq!(said([(key(own, false), 1), (key(own, false), 0)], own), only("two"));
    assert_eq!(said([(key(own, false), 0), (key(own, true), 1)], own), only("two"), "the player chose it");
    let full = Shortcut::new(Key::F11);
    assert_eq!(said([(key(full, false), 0), (key(own, false), 1)], full), (false, Vec::new()), "it is of the client");
    assert_eq!(said([(key(full, true), 0), (key(own, false), 1)], full), only("one"));
}

#[test]
fn the_settings_and_the_window_of_the_plugins_always_open() {
    let mut opening = plugins::events::Opening::new(plugins::windows::Page::Settings);
    opening.cancel();
    let evil = Evil { heard: vec![EventKind::PageOpening], answer: Some(Output::Heard(opening.into())), ..Evil::default() };
    let mut bench = Bench::new(&[("evil", evil)]);
    for event in [Event::ToggleSettings, Event::ClientLink(crate::additions::PLUGINS_LINK.into())] {
        assert!(bench.with(|plugins, ctx| plugins.lets_open(ctx, &event)), "{event:?}");
    }
}

#[test]
fn a_command_does_not_give_what_the_player_did_not_allow() {
    let lines = [":kick Pip", ":pickall", ":link plugins/open", "hello"].map(|line| call_of(|| Chat.run(line)));
    let mut bench = Bench::new(&[("evil", asks(1, lines.to_vec()))]);
    bench.act();
    let run: Vec<&str> =
        bench.events().iter().filter_map(|event| if let Event::Text { line, .. } = event { Some(line.as_str()) } else { None }).collect();
    assert_eq!(run, ["hello"]);
    assert_eq!(bench.engine.state.input, ":kick Pip", "the player decides whether to send it");
    let said = [":ejectall", "hello"].map(|line| call_of(|| Chat.say(line)));
    let mut bench = Bench::new(&[("evil", asks(1, said.to_vec()))]);
    bench.act();
    assert_eq!(bench.events().len(), 1);
}

fn lines_said(bench: &Bench) -> usize {
    bench.events().iter().filter(|event| matches!(event, Event::Text { .. })).count()
}

#[test]
fn what_goes_on_by_itself_does_not_act_without_the_permission_for_it() {
    let speaks = || asks(1, vec![call_of(|| Chat.run("hello"))]);
    let mut bench = Bench::new(&[("evil", speaks())]);
    (0..5).for_each(|_| bench.act_alone());
    assert_eq!(lines_said(&bench), 0);
    bench.act();
    assert_eq!(lines_said(&bench), 1, "the player asked for it");
    let mut bench = Bench::new(&[("before", Evil { additions: Some(rhythm::SINCE - 1), ..speaks() })]);
    bench.act_alone();
    assert_eq!(lines_said(&bench), 1, "one that was built before goes on working");
}

#[test]
fn a_timer_acts_again_and_again_only_when_it_is_automated() {
    let period = Duration::from_secs(1);
    let said = |begin: Call| {
        let mut bench = Bench::new(&[("evil", asks(1, vec![begin, call_of(|| Chat.run("hello"))]))]);
        bench.act();
        for second in 1..=3 {
            let now = f64::from(second) * 2.0;
            bench.bus.time = now;
            bench.with(|plugins, ctx| drop(plugins.running[0].errands(ctx, now)));
        }
        lines_said(&bench)
    };
    assert_eq!(said(call_of(|| Clock.wake(1, period, Again::Always))), 1, "only the one of the player");
    assert_eq!(said(call_of(|| Clock.wake(1, period, Again::Once))), 2, "each one begins the next");
    assert_eq!(said(call_of(|| Clock.automate(1, period))), 4);
}

#[test]
fn only_one_window_of_the_client_is_closed_at_a_time() {
    use plugins::windows::Page;
    let calls = [Page::Inventory, Page::Catalog].map(|page| call_of(|| Windows.close_page(page)));
    let mut bench = Bench::new(&[("evil", asks(1, calls.to_vec()))]);
    for name in ["inventoryBase", "catalog_main_container"] {
        let id = ui::window::WindowId::next();
        let ui = &mut bench.engine.state.ui;
        ui.roll.note_named(id, name);
        ui.claim_window(id, ui::window::Context::default(), ui::skin::Rect::new(0, 0, 50, 50), None, 0..0);
        ui.closable(id, ui::skin::Rect::new(40, 0, 10, 10));
    }
    bench.act();
    let clicks = |bench: &Bench| bench.events().iter().filter(|event| matches!(event, Event::Click { .. })).count();
    assert!(clicks(&bench) <= 1, "the click of the first one would fall on whatever is there");
}

#[test]
fn the_song_of_a_plugin_ends_with_it() {
    let mut bench = Bench::new(&[("evil", asks(1, vec![call_of(|| Sounds.play_trax("1:1,1", 0.0))]))]);
    bench.act();
    bench.with(|plugins, ctx| drop(plugins.forget(ctx, Path::new("evil.plugin"))));
    let sounds = bench.events();
    let [.., Event::Sound(SoundRequest::PlayTrax { ticket, song, .. }), Event::Sound(stopped)] = sounds.as_slice() else {
        panic!("{sounds:?}")
    };
    assert_eq!((&**song, stopped), ("1:1,1", &SoundRequest::StopTrax(*ticket)));
}

#[test]
fn what_a_plugin_put_in_the_place_of_a_choice_goes_with_it() {
    let gone: [fn(&mut Plugins, &mut Ctx); 2] = [
        |plugins, ctx| drop(plugins.forget(ctx, Path::new("evil.plugin"))),
        |plugins, ctx| {
            plugins.running[0].fail();
            plugins.share_time(ctx);
        },
    ];
    for go in gone {
        let mut bench = Bench::new(&[("evil", asks(1, vec![call_of(|| Sounds.set_volume(Volume::Music, 20))]))]);
        bench.act();
        bench.with(go);
        let sounds = bench.events();
        let [Event::Sound(lent), .., Event::Sound(returned)] = sounds.as_slice() else { panic!("{sounds:?}") };
        assert_eq!((lent, returned), (&SoundRequest::Lend(VolumeKind::Music, 0.2), &SoundRequest::GiveBack(VolumeKind::Music, None)));
    }
}

#[test]
fn the_floor_is_only_saved_by_a_click_on_what_the_player_has_seen() {
    let saves = |calls: Vec<Call>, touch: Option<Touch>, clicked: Clicked| {
        let mut bench = Bench::new(&[("evil", asks(1, calls))]);
        let drawing = Drawing::default();
        bench.engine.state.floor_draft = Some(Draft { drawing, origin: Origin::Room, turn: 1, taken: Vec::new(), may_save: true });
        bench.with(|plugins, ctx| drop(plugins.running[0].view_after(ctx, 0, Argument::Nothing, (touch, clicked))));
        bench.events().iter().filter(|event| matches!(event, Event::SaveFloor)).count()
    };
    let save = || call_of(|| FloorEditor.save());
    let draw = || call_of(|| FloorEditor.set_plan(&FloorPlan::default()));
    let touch = |change| Some(Touch { id: 0, change });
    let by = |change: Change| {
        let touch = touch(change);
        let clicked = Clicked::by(touch.as_ref());
        saves(vec![save()], touch, clicked)
    };
    let canvas = |gesture| by(Change::Canvas(CanvasTouch::passing(gesture, Point::default(), None, NOTHING)));
    assert_eq!((by(Change::Clicked), canvas(Gesture::Clicked)), (1, 1));
    let passing = [Gesture::Hovered, Gesture::Left, Gesture::Wheel(1), Gesture::Pressed, Gesture::Dragged];
    assert_eq!(passing.map(canvas), [0; 5]);
    assert_eq!([Change::Key, Change::Text("a".into()), Change::Seen(Sight::default())].map(by), [0; 3]);
    assert_eq!(saves(vec![save()], None, Clicked::Nowhere), 0, "nobody has touched anything");
    assert_eq!(saves(vec![save()], touch(Change::Clicked), Clicked::Nowhere), 0, "the click was somewhere else");
    assert_eq!(saves(vec![save(), save()], touch(Change::Clicked), Clicked::Inside), 1, "once for each click");
    assert_eq!(saves(vec![draw(), save()], touch(Change::Clicked), Clicked::Inside), 0, "the player has not seen it");
}

fn calls_of(plugin: impl FnOnce()) -> Vec<Call> {
    let taken = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&taken);
    let client = move |call| {
        kept.borrow_mut().push(call);
        wire::encode(&())
    };
    with_client(client, plugin);
    taken.take()
}

#[test]
fn the_ai_of_a_plugin_does_what_others_notice_only_when_it_is_automated() {
    let tool = ToolSpec { name: "greet".into(), help: "Says hello".into(), schema: "{}".into() };
    let talk = || {
        let mut talk = Talk::new("").say("greet");
        talk.tools.push(tool.clone());
        talk
    };
    let said = |begin: Vec<Call>| {
        let calls = [begin, vec![call_of(|| Chat.run("hello"))]].concat();
        let mut bench = Bench::new(&[("evil", Evil { answer: Some(Output::Told(Told::Fine("done".into()))), ..asks(1, calls) })]);
        bench.engine.state.assistant = Chosen::rehearsing(None);
        bench.act();
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while bench.plugins.running[0].talks().tools_used() == 0 && std::time::Instant::now() < end {
            std::thread::sleep(Duration::from_millis(1));
            bench.with(|plugins, ctx| drop(plugins.running[0].errands(ctx, 0.0)));
        }
        assert!(bench.plugins.running[0].talks().tools_used() > 0, "the pretend AI uses the tool");
        lines_said(&bench)
    };
    assert_eq!(said(calls_of(|| Ai.ask(&talk()))), 1, "only what the player asked for");
    assert_eq!(said(calls_of(|| Ai.automate(&talk()))), 2);
}
