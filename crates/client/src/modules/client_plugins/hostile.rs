use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use framework::Bus;
use glam::DVec3;
use plugin_host::{About, Machine, Package};
use plugins::actions::{Action, Argument, Place};
use plugins::api::{Call, Chat, Notifications, Scenery, Shop, Sounds, Trade, Volume, Web, Windows};
use plugins::color::Color;
use plugins::events::{AlertSource, Click, Event as Heard, EventKind, HotelAlert, KeyPress, ModeratorAlert, UserAway};
use plugins::guest::native::with_client;
use plugins::keys::Key;
use plugins::message::{Description, Output};
use plugins::objects::{Gender, Look, User};
use plugins::permission::Permission;
use plugins::room::{Direction, FurniClass, Ghost, Held, Paint, Painted, Target};
use plugins::wire;
use proto::messages::{ChangeMotto, HeightMap};
use room::heightmap::FloorMap;
use serde_json::json;
use ui::window::Pointer;

use super::disk::{Files, News};
use super::kept::{Allowance, Charge};
use super::manager::handed::{self, Useless};
use super::manager::shelf::{Trouble, Trust};
use super::opened::Opened;
use super::running::{Cause, Running};
use super::store::Saved;
use super::{Pace, Plugins};
use crate::engine::Engine;
use crate::host::{Client, Ctx, Event};
use crate::modules::game_room::RoomView;
use crate::modules::game_sound::{SoundRequest, VolumeKind};
use crate::scene::dressing::Place as GhostPlace;
use crate::scene::painter::UNDYED;
use crate::wired::effects::glow_kind;

const ANSWER_AT: usize = 1024;
const CALL_AT: usize = 40_000;
const EVENT_AT: usize = 50_000;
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
        program.extend(plugins::API_STAMP);
        program
    }
}

fn call_of(plugin: impl FnOnce()) -> Call {
    call_with_reply(plugin, wire::encode(&()))
}

fn call_with_reply(plugin: impl FnOnce(), reply: Vec<u8>) -> Call {
    let taken = Rc::new(RefCell::new(None));
    let kept = Rc::clone(&taken);
    let client = move |call| {
        *kept.borrow_mut() = Some(call);
        reply.clone()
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
            let plugin = Running::start(machine, path, Package::empty(about), "en", bench.plugins.shared(), kept).expect("it starts");
            bench.plugins.running.push(plugin);
        }
        bench.with(|plugins, ctx| plugins.listen(ctx));
        bench
    }

    fn with<R>(&mut self, act: impl FnOnce(&mut Plugins, &mut Ctx) -> R) -> R {
        act(&mut self.plugins, &mut Ctx { state: &mut self.engine.state, bus: &mut self.bus, module: "test" })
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
        let handed = handed::take(&dropped, &folder.join("plugins"), "en");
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
    let plugin = Running::start(machine, "evil.plugin".into(), package, "en", bench.plugins.shared(), kept).expect("it starts");
    assert_eq!((plugin.reach().permissions.len(), plugin.needs(Permission::Trade)), (0, false));
    bench.plugins.running.push(plugin);
    bench.act();
}

fn asks(times: u32, calls: Vec<Call>) -> Evil {
    Evil { places: vec![Place::Overlay], calls, times, ..Evil::default() }
}

fn ghost_call(show: impl FnOnce() -> Option<Ghost>) -> Call {
    let reply = Some(Ghost { id: 91 });
    call_with_reply(|| assert_eq!(show(), reply), wire::encode(&reply))
}

#[test]
fn floor_ghosts_use_the_stack_or_the_height_the_plugin_gives() {
    let chair = FurniClass { code: "chair".into(), ..FurniClass::default() };
    let at = |height| ghost_call(|| chair.show_ghost((2, 2, height), Direction::East, 0));
    let stack = ghost_call(|| Scenery.show_ghost("chair", (2, 2), Direction::East, 0));
    let calls = vec![stack, at(0.0), at(f32::NAN), at(1.5), at(f32::INFINITY)];
    let mut bench = Bench::new(&[("preview", asks(1, calls))]);
    let mut view = RoomView::new(1, "model_test".into());
    view.set_floor(FloorMap::parse("xxxxx\rx000x\rx000x\rx000x\rxxxxx\r", false, -1));
    view.set_stack(HeightMap { width: 5, heights: vec![3 * 256; 25] });
    bench.engine.state.room = Some(view);
    bench.act();
    bench.with(|plugins, ctx| plugins.scenery.refresh(ctx, &plugins.running));
    let places: Vec<_> = bench.engine.state.dressing.ghosts.iter().map(|ghost| ghost.place).collect();
    assert_eq!(places, [3.0, 0.0, 1.5].map(|z| GhostPlace::Floor(DVec3::new(2.0, 2.0, z))));
}

#[test]
fn floor_ghosts_at_any_height_share_the_plugins_limit() {
    let stack = ghost_call(|| Scenery.show_ghost("table", (2, 2), Direction::East, 0));
    let raised = ghost_call(|| Scenery.show_ghost("lamp", (2, 2, 1.5), Direction::East, 0));
    let mut bench = Bench::new(&[("preview", asks(101, vec![stack, raised]))]);
    bench.engine.state.room = Some(RoomView::new(1, "model_test".into()));
    bench.act();
    bench.with(|plugins, ctx| plugins.scenery.refresh(ctx, &plugins.running));
    let ghosts = &bench.engine.state.dressing.ghosts;
    assert_eq!(ghosts.len(), 200);
    assert_eq!(ghosts.iter().filter(|ghost| ghost.class == "lamp").count(), 100);
}

#[test]
fn painting_a_ghost_only_changes_that_copy_and_keeps_clicks_going_through() {
    let make = |height| ghost_call(|| Scenery.show_ghost("chair", ((2, 2), height), Direction::East, 0));
    let first = Ghost { id: 1 };
    let calls = vec![
        make(Some(1.5)),
        make(None),
        make(Some(2.0)),
        make(Some(3.0)),
        call_of(|| first.paint(&Paint::new().opacity(50).tint(Color::RED).clickable())),
        call_of(|| first.outline(Color::GREEN)),
        call_of(|| Ghost { id: 2 }.hide()),
        call_of(|| Ghost { id: 2 }.show()),
        call_of(|| Ghost { id: 3 }.opacity(0)),
        call_of(|| Ghost { id: 4 }.hide()),
    ];
    let mut bench = Bench::new(&[("preview", asks(1, calls)), ("other", asks(1, vec![make(Some(1.5))]))]);
    bench.engine.state.room = Some(RoomView::new(1, "model_test".into()));
    bench.act();
    bench.with(|plugins, ctx| {
        plugins.act(ctx, 1, 0, Argument::Nothing);
        plugins.scenery.refresh(ctx, &plugins.running);
    });
    let ghosts = &bench.engine.state.dressing.ghosts;
    assert_eq!(ghosts.len(), 5);
    let look = &ghosts[0].look;
    assert!(look.click_through && glow_kind(&look.highlight).is_some());
    assert_eq!((look.layer_alpha(255), ghosts[0].dye, look.highlight.color), (127, Color::RED.number(), Color::GREEN.number()));
    assert_eq!((ghosts[2].look.layer_alpha(255), ghosts[3].look.layer_alpha(255)), (0, 0));
    for ghost in [&ghosts[1], &ghosts[4]] {
        let look = &ghost.look;
        assert_eq!((look.layer_alpha(255), ghost.dye, glow_kind(&look.highlight).is_some()), (255, UNDYED, false));
    }
}

#[test]
fn a_plugin_that_shares_out_its_work_is_paused_too() {
    let mut bench = Bench::new(&[("evil", Evil { places: vec![Place::Overlay], waste: 1_000, ..Evil::default() })]);
    bench.act();
    let plugin = &mut bench.plugins.running[0];
    assert!(plugin.is_well() && !plugin.effort().is_zero(), "what it runs counts");
    let turns = (0..500).take_while(|_| {
        plugin.count(Duration::from_millis(3));
        plugin.is_well()
    });
    assert!((200..400).contains(&turns.count()), "no turn is long");
}

#[test]
fn several_plugins_together_leave_time_for_the_client() {
    let evil = || Evil { places: vec![Place::Overlay], ..Evil::default() };
    let mut bench = Bench::new(&[("a", evil()), ("b", evil()), ("c", evil()), ("d", evil())]);
    let mut share = |effort: [u64; 4]| {
        for (plugin, millis) in bench.plugins.running.iter_mut().zip(effort) {
            plugin.count(Duration::from_millis(millis));
        }
        bench.with(|plugins, ctx| plugins.share_time(ctx));
        bench.plugins.running.iter().map(Running::is_well).collect::<Vec<_>>()
    };
    assert_eq!(share([300; 4]), [true; 4]);
    assert_eq!(share([10, 90, 10, 10]), [true, false, true, true], "the one that takes the most");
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
fn what_a_plugin_put_in_the_place_of_a_choice_goes_with_it() {
    let gone: [fn(&mut Plugins, &mut Ctx); 2] = [
        |plugins, ctx| drop(plugins.forget(ctx, Path::new("evil.plugin"))),
        |plugins, ctx| {
            plugins.running[0].tire();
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
