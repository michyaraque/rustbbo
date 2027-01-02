use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use plugin_host::{About, Engine, Fault, Machine, Reason, Turn};
use plugins::actions::{Action, Argument, Place, Replies};
use plugins::api::{Call, Chat};
use plugins::events::{Event, EventKind};
use plugins::guest::native::with_client;
use plugins::message::{Description, Input, Output};
use plugins::packets::Outgoing;
use plugins::permission::Permission;
use plugins::wire;

const ANSWER_AT: usize = 1024;
const CALL_AT: usize = 4096;
const LONGEST_WAIT: Duration = Duration::from_secs(5);
const INPUT: Input = Input::Act { action: 0, given: Argument::Nothing, replies: Replies { text: None, is_sure: false } };

fn written(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("\\{byte:02x}")).collect()
}

fn place(at: usize, length: usize) -> i64 {
    ((at as i64) << 32) | length as i64
}

fn built(text: &str, api: u32) -> Vec<u8> {
    built_with(text, api, plugins::ADDITIONS)
}

fn built_with(text: &str, api: u32, additions: u32) -> Vec<u8> {
    let mut program = wat::parse_str(text).expect("the program is well written");
    let name = plugins::API_SECTION.as_bytes();
    program.extend([0, (1 + name.len() + 8) as u8, name.len() as u8]);
    program.extend(name);
    program.extend(api.to_le_bytes());
    program.extend(additions.to_le_bytes());
    program
}

fn program(imports: &str, call: &[u8], evil: &str) -> Vec<u8> {
    program_with(imports, "", call, evil)
}

fn describing(description: &Description) -> Vec<u8> {
    program_of(description, "", "", &[], "(i64.const 0)")
}

fn program_with(imports: &str, more: &str, call: &[u8], evil: &str) -> Vec<u8> {
    program_of(&Description { heard: Vec::new(), packets: Vec::new(), actions: Vec::new() }, imports, more, call, evil)
}

fn program_of(description: &Description, imports: &str, more: &str, call: &[u8], evil: &str) -> Vec<u8> {
    let answer = wire::encode(&Output::<Event>::Description(description.clone()));
    let text = format!(
        r#"(module
            {imports}
            (import "client" "reply" (func $reply (param i32)))
            (memory (export "memory") 1)
            {more}
            (global $times (mut i32) (i32.const 0))
            (data (i32.const {ANSWER_AT}) "{}")
            (data (i32.const {CALL_AT}) "{}")
            (func (export "reserve") (param i32) (result i32) (i32.const 8192))
            (func (export "dispatch") (result i64)
                (global.set $times (i32.add (global.get $times) (i32.const 1)))
                (if (result i64) (i32.eq (global.get $times) (i32.const 1))
                    (then (i64.const {}))
                    (else {evil}))))"#,
        written(&answer),
        written(call),
        place(ANSWER_AT, answer.len()),
    );
    built(&text, plugins::API)
}

fn open(program: &[u8]) -> Machine {
    Machine::open(&Engine::default(), program).expect("it describes itself")
}

fn fault(program: &[u8]) -> Fault {
    let answer = open(program).ask(&INPUT, &mut |call| panic!("it was let through: {call:?}"));
    answer.expect_err("it goes on")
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

fn say(text: &str) -> Vec<u8> {
    wire::encode(&call_of(|| Chat.say(text)))
}

#[test]
fn it_cannot_answer_from_outside_its_memory() {
    for (at, length) in [(0x7fff_0000u32, 16u32), (65_530, 100), (0, 0x7fff_ffff), (0xffff_ffff, 0xffff_ffff)] {
        let evil = format!("(i64.const {})", ((u64::from(at) << 32) | u64::from(length)).cast_signed());
        assert!(matches!(fault(&program("", &[], &evil)), Fault::NotAPlugin(_)), "{at} {length}");
    }
}

#[test]
fn it_cannot_make_the_client_write_outside_its_memory() {
    let call = say("hola");
    let imports = r#"(import "client" "speak" (func $speak (param i32 i32) (result i32)))"#;
    let evil = format!("(drop (call $speak (i32.const {CALL_AT}) (i32.const {}))) (call $reply (i32.const -4)) (i64.const 0)", call.len());
    let mut machine = open(&program(imports, &call, &evil));
    assert!(machine.ask(&INPUT, &mut |_| vec![7; 64]).is_err());
}

#[test]
fn it_cannot_read_outside_its_memory_through_a_call() {
    let imports = r#"(import "client" "free" (func $free (param i32 i32) (result i32)))"#;
    for (at, length) in [(-8, 64), (65_500, 5_000), (0, -1)] {
        let evil = format!("(drop (call $free (i32.const {at}) (i32.const {length}))) (i64.const 0)");
        assert!(matches!(fault(&program(imports, &[], &evil)), Fault::NotAPlugin(_)), "{at} {length}");
    }
}

#[test]
fn it_cannot_do_what_it_does_not_declare() {
    let call = say("hola");
    let evil = |import: &str| format!("(drop (call ${import} (i32.const {CALL_AT}) (i32.const {}))) (i64.const 0)", call.len());
    for import in ["free", "walk"] {
        let imports = format!(r#"(import "client" "{import}" (func ${import} (param i32 i32) (result i32)))"#);
        let program = program(&imports, &call, &evil(import));
        assert!(!open(&program).permissions().contains(&Permission::Speak));
        assert_eq!(fault(&program), Fault::NotAPlugin("it asks for something without saying so".into()));
    }
}

fn declaring(names: &[&str]) -> About {
    About { permissions: names.iter().map(|&name| (name.to_owned(), Reason::default())).collect(), ..About::default() }
}

#[test]
fn what_it_does_and_does_not_say_is_found_in_its_program() {
    let imports = |names: &[&str]| -> String {
        names.iter().map(|name| format!(r#"(import "client" "{name}" (func ${name} (param i32 i32) (result i32)))"#)).collect()
    };
    let machine = open(&program(&imports(&["free", "walk", "trade"]), &[], "(i64.const 0)"));
    assert_eq!(machine.agrees_with(&declaring(&["walk", "trade"])), Ok(()));
    let lie = machine.agrees_with(&declaring(&["walk"])).expect_err("it hides the trades");
    assert_eq!(lie, Fault::Undeclared(vec![Permission::Trade]));
    assert_eq!(lie.to_string(), "it uses trade, which its permissions do not say");
    assert_eq!(machine.agrees_with(&About::default()), Err(Fault::Undeclared(vec![Permission::Trade, Permission::Walk])));
    let hears = Description { heard: vec![EventKind::Chat], packets: Vec::new(), actions: Vec::new() };
    let listener = open(&describing(&hears));
    assert_eq!(listener.agrees_with(&declaring(&["walk"])), Err(Fault::Undeclared(vec![Permission::Chat])), "an event counts too");
}

#[test]
fn saying_more_than_it_uses_gives_it_nothing() {
    let modest = open(&program("", &[], "(i64.const 0)"));
    let boaster = declaring(&["walk", "trade", "read_minds"]);
    assert_eq!(modest.agrees_with(&boaster), Ok(()));
    assert_eq!((modest.permissions(), boaster.unused(modest.permissions()).len()), (&[][..], 3));
}

#[test]
fn what_the_client_does_not_have_is_not_opened() {
    let unknown = r#"(import "client" "ticket" (func $ticket (param i32 i32) (result i32)))"#;
    let elsewhere = r#"(import "wasi_snapshot_preview1" "fd_write" (func $write (param i32 i32 i32 i32) (result i32)))"#;
    for imports in [unknown, elsewhere] {
        let opened = Machine::open(&Engine::default(), &program(imports, &[], "(i64.const 0)"));
        assert!(matches!(opened, Err(Fault::NotAPlugin(_))));
    }
}

#[test]
fn rubbish_is_not_understood() {
    let rubbish = [0xff; 64];
    let evil = format!("(i64.const {})", place(CALL_AT, rubbish.len()));
    assert!(matches!(fault(&program("", &rubbish, &evil)), Fault::NotAPlugin(_)));
    let imports = r#"(import "client" "free" (func $free (param i32 i32) (result i32)))"#;
    let evil = format!("(drop (call $free (i32.const {CALL_AT}) (i32.const {}))) (i64.const 0)", rubbish.len());
    assert!(matches!(fault(&program(imports, &rubbish, &evil)), Fault::NotAPlugin(_)));
}

#[test]
fn a_message_the_plugin_api_refuses_has_no_way_in() {
    let mut call = wire::encode(&call_of(|| Outgoing::ALL[0].send(())));
    let imports = r#"(import "client" "packets" (func $packets (param i32 i32) (result i32)))"#;
    call.splice(2..3, [0xff, 0x7f]);
    let evil = format!("(drop (call $packets (i32.const {CALL_AT}) (i32.const {}))) (i64.const 0)", call.len());
    assert!(matches!(fault(&program(imports, &call, &evil)), Fault::NotAPlugin(_)));
}

#[test]
fn it_cannot_take_all_the_memory() {
    let evil = "(loop $more (br_if $more (i32.ne (memory.grow (i32.const 16)) (i32.const -1)))) (memory.size) (i64.extend_i32_u) (i64.const 32) (i64.shl)";
    let mut machine = open(&program("", &[], evil));
    assert!(machine.ask(&INPUT, &mut |_| Vec::new()).is_err());
    assert!(machine.memory_size() <= 32 << 20, "{}", machine.memory_size());
}

#[test]
fn it_cannot_take_the_memory_of_the_client_through_its_tables() {
    let table = "(table $table 1 funcref)";
    let grown = "(i64.extend_i32_s (table.grow $table (ref.null func) (i32.const 50000000)))";
    let evil = format!("(if (i64.ne {grown} (i64.const -1)) (then (loop $again (br $again)))) (i64.const {})", place(ANSWER_AT, 1));
    let answer = open(&program_with("", table, &[], &evil)).ask(&INPUT, &mut |_| Vec::new());
    assert!(!matches!(answer, Err(Fault::TooSlow(_))), "the table grew");
}

#[test]
fn a_program_for_another_version_says_which_one_before_it_runs() {
    let other = built(r#"(module (import "client" "new_in_that_version" (func)))"#, plugins::API + 1);
    assert_eq!(Machine::open(&Engine::default(), &other).err(), Some(Fault::OtherVersion(plugins::API + 1)));
    let ahead = built_with(r#"(module (import "client" "new_in_that_client" (func)))"#, plugins::API, plugins::ADDITIONS + 1);
    assert_eq!(Machine::open(&Engine::default(), &ahead).err(), Some(Fault::NeedsNewerClient));
    assert_eq!(open(&program("", &[], "(unreachable)")).additions(), plugins::ADDITIONS);
}

#[test]
fn it_cannot_run_forever_nor_until_the_stack_ends() {
    assert!(matches!(fault(&program("", &[], "(loop $again (br $again)) (unreachable)")), Fault::TooSlow(_)));
    let endless = r#"(module (memory (export "memory") 1) (func $deeper (export "reserve") (param i32) (result i32) (call $deeper (local.get 0)))
        (func (export "dispatch") (result i64) (i64.const 0)))"#;
    let endless = built(endless, plugins::API);
    assert!(Machine::open(&Engine::default(), &endless).is_err());
    let start = r#"(module (memory (export "memory") 1) (func $start (loop $again (br $again))) (start $start))"#;
    let start = built(start, plugins::API);
    assert!(Machine::open(&Engine::default(), &start).is_err());
}

#[test]
fn a_flood_of_calls_ends_too() {
    let call = say("hola");
    let imports = r#"(import "client" "speak" (func $speak (param i32 i32) (result i32)))"#;
    let evil = format!("(loop $again (drop (call $speak (i32.const {CALL_AT}) (i32.const {}))) (br $again)) (unreachable)", call.len());
    let mut calls = 0u32;
    let answer = open(&program(imports, &call, &evil)).ask(&INPUT, &mut |_| {
        calls += 1;
        Vec::new()
    });
    assert!(answer.is_err() && calls <= plugins::limits::MOST_CALLS, "{calls} calls");
}

#[test]
fn a_plugin_of_another_version_says_what_to_update() {
    let told = |api| Fault::OtherVersion(api).to_string();
    let (older, newer) = (told(plugins::API - 1), told(plugins::API + 1));
    assert!(older.starts_with("the plugin is older") && older.contains("cargo update -p plugins"), "{older}");
    assert!(newer.starts_with("this client is older") && newer.contains("update the client"), "{newer}");
}

fn with_long_words(words: usize, evil: &str) -> (Vec<u8>, usize) {
    let call = say(&"\0".repeat(words));
    let imports = r#"(import "client" "speak" (func $speak (param i32 i32) (result i32)))"#;
    let grown = format!("(drop (memory.grow (i32.const {})))", words / 65_536 + 2);
    (program(imports, &call[..8], &format!("{grown} {evil}")), call.len())
}

#[test]
fn it_cannot_make_the_client_copy_without_end() {
    const WORDS: usize = 4 << 20;
    let length = say(&"\0".repeat(WORDS)).len();
    let evil = format!("(loop $again (drop (call $speak (i32.const {CALL_AT}) (i32.const {length}))) (br $again)) (unreachable)");
    let (program, _) = with_long_words(WORDS, &evil);
    let mut copied = 0usize;
    let answer = open(&program).ask(&INPUT, &mut |_| {
        copied += length;
        Vec::new()
    });
    assert!(matches!(answer, Err(Fault::TooSlow(_))), "{answer:?}");
    assert!(copied <= 64 << 20, "{copied} bytes");
}

#[test]
fn it_cannot_make_the_client_answer_without_end() {
    let call = say("hola");
    let imports = r#"(import "client" "speak" (func $speak (param i32 i32) (result i32)))"#;
    let evil = format!("(loop $again (drop (call $speak (i32.const {CALL_AT}) (i32.const {}))) (br $again)) (unreachable)", call.len());
    let mut answered = 0usize;
    let answer = open(&program(imports, &call, &evil)).ask(&INPUT, &mut |_| {
        answered += 1 << 20;
        vec![0; 1 << 20]
    });
    assert!(matches!(answer, Err(Fault::TooSlow(_))), "{answer:?}");
    assert!(answered <= 64 << 20, "{answered} bytes");
}

#[test]
fn the_client_can_leave_for_later_what_asks_too_much() {
    let call = say("hola");
    let imports = r#"(import "client" "speak" (func $speak (param i32 i32) (result i32)))"#;
    let evil = format!("(loop $again (drop (call $speak (i32.const {CALL_AT}) (i32.const {}))) (br $again)) (unreachable)", call.len());
    let (calls, mut machine) = (std::cell::Cell::new(0), open(&program(imports, &call, &evil)));
    let mut client = |_| {
        calls.set(calls.get() + 1);
        Vec::new()
    };
    assert_eq!(machine.begin(&INPUT, &mut client, &mut || calls.get() == 3), Ok(Turn::NotYet));
    assert!(calls.get() == 3 && machine.is_paused());
}

#[test]
fn a_view_is_not_read_when_it_is_huge() {
    let view = Input::View { action: 0, given: Argument::Nothing, touch: None };
    let evil = format!("(drop (memory.grow (i32.const 120))) (i64.const {})", place(CALL_AT, 7 << 20));
    let mut widgets = vec![4u8];
    widgets.extend([0xff, 0xff, 0x2f]);
    let answer = open(&program("", &widgets, &evil)).ask(&view, &mut |_| Vec::new());
    assert_eq!(answer, Err(Fault::NotAPlugin("its message is out of its memory".into())));
}

#[test]
fn it_cannot_describe_itself_without_end() {
    let action = Action { places: vec![Place::Overlay; 40].into(), ..Action::default() };
    let description = Description { heard: Vec::new(), packets: Vec::new(), actions: vec![action; 5_000] };
    let answer = wire::encode(&Output::<Event>::Description(description));
    let text = format!(
        r#"(module (memory (export "memory") 40) (data (i32.const {CALL_AT}) "{}")
            (func (export "reserve") (param i32) (result i32) (i32.const 0))
            (func (export "dispatch") (result i64) (i64.const {})))"#,
        written(&answer),
        place(CALL_AT, answer.len()),
    );
    let opened = Machine::open(&Engine::default(), &built(&text, plugins::API));
    assert_eq!(opened.err(), Some(Fault::NotAPlugin("it has too many methods or places".into())));
}

#[test]
fn a_large_program_is_read_in_a_moment() {
    let many: String = (0..200_000).map(|_| "(func (nop))").collect();
    let text = format!(
        r#"(module (memory (export "memory") 1) {many} (func (export "reserve") (param i32) (result i32) (i32.const 0))
        (func (export "dispatch") (result i64) (i64.const 0)))"#
    );
    let program = built(&text, plugins::API);
    let start = Instant::now();
    assert!(Machine::open(&Engine::default(), &program).is_err());
    println!("a program of {} KB took {:?}", program.len() >> 10, start.elapsed());
    assert!(start.elapsed() < LONGEST_WAIT);
}

const COUNT: &str = "(loop $again (global.set $done (i32.add (global.get $done) (i32.const 1)))";

#[test]
fn a_long_work_is_left_half_done_and_goes_on_later() {
    let call = wire::encode(&Output::<Event>::Done);
    let evil = format!("{COUNT} (br_if $again (i32.lt_u (global.get $done) (i32.const 40000000)))) (i64.const {})", place(CALL_AT, call.len()));
    let program = program_with("", "(global $done (mut i32) (i32.const 0))", &call, &evil);
    assert!(matches!(open(&program).ask(&INPUT, &mut |_| Vec::new()), Err(Fault::TooSlow(_))), "it is too much for one go");
    let mut machine = open(&program);
    let mut turn = machine.begin(&INPUT, &mut |_| Vec::new(), &mut || true).expect("it begins");
    let mut turns = 1;
    while turn == Turn::NotYet {
        assert!(machine.is_paused());
        turn = machine.go_on(&mut |_| Vec::new(), &mut || true).expect("it goes on");
        turns += 1;
    }
    assert!(turn == Turn::Done(Box::new(Output::Done)) && turns > 60 && !machine.is_paused(), "{turn:?} after {turns}");
    assert!(machine.go_on(&mut |_| Vec::new(), &mut || true).is_err(), "there is nothing left");
}

#[test]
fn what_waits_for_an_answer_gets_it_when_it_goes_on() {
    let call = say("hola");
    let imports = r#"(import "client" "speak" (func $speak (param i32 i32) (result i32)))"#;
    let evil = format!("(drop (call $speak (i32.const {CALL_AT}) (i32.const {}))) (call $reply (i32.const 8192)) (i64.const {})", call.len(), place(8192, 1));
    let mut machine = open(&program(imports, &call, &evil));
    let done = wire::encode(&Output::<Event>::Done);
    assert_eq!(machine.begin(&INPUT, &mut |_| done.clone(), &mut || true), Ok(Turn::NotYet));
    assert!(machine.ask(&INPUT, &mut |_| Vec::new()).is_err(), "it does one thing at a time");
    assert_eq!(machine.go_on(&mut |_| panic!("it already asked"), &mut || true), Ok(Turn::Done(Box::new(Output::Done))));
}

#[test]
fn a_loop_without_a_way_out_ends_also_in_turns() {
    let mut machine = open(&program("", &[], "(loop $again (br $again)) (unreachable)"));
    let mut turn = machine.begin(&INPUT, &mut |_| Vec::new(), &mut || true);
    while turn == Ok(Turn::NotYet) {
        turn = machine.go_on(&mut |_| Vec::new(), &mut || true);
    }
    assert!(matches!(turn, Err(Fault::TooSlow(_))), "{turn:?}");
}
