use plugins::prelude::*;
use plugins::testing::Client;

#[derive(Debug, Clone, PartialEq, ToolInput)]
struct Step {
    /// Which furni moves
    furni: Furni,
    to: Tile,
    side: Option<Direction>,
}

#[plugin]
struct Decorator {
    #[skip]
    said: Vec<String>,
    #[skip]
    used: Vec<String>,
    #[part]
    counter: Counter,
}

#[part]
struct Counter {
    #[skip]
    times: u32,
}

#[actions]
impl Counter {
    /// How many times it was asked.
    #[tool]
    fn times(&mut self) -> u32 {
        self.times += 1;
        self.times
    }
}

const WHO: &str = "You decorate rooms.";

#[actions]
impl Decorator {
    /// Moves some furni.
    #[tool]
    fn move_furni(&mut self, steps: Vec<Step>) -> Result<usize, String> {
        if steps.is_empty() {
            return Err("there is nothing to move".into());
        }
        steps.iter().for_each(|step| step.furni.move_to(step.to));
        Ok(steps.len())
    }

    /// Says hello to somebody.
    #[tool]
    #[command("hello")]
    fn hello(&mut self, name: String) {
        Chat.notice(format!("Hello {name}"));
    }

    #[command("ask")]
    fn ask(&mut self, words: String) {
        Ai.ask(&Talk::new(WHO).with(RoomTools).with(InventoryTools).say(words));
    }

    #[command("quick")]
    fn quick(&mut self, words: String) {
        let Some(last) = Ai.models().pop() else { return };
        Ai.ask(&Talk::new(WHO).model(last.name).say(words));
    }

    #[command("build")]
    fn build(&mut self, words: String) {
        Ai.automate(&Talk::new(WHO).named("build").say(words));
    }
}

#[events]
impl Events for Decorator {
    fn ai_reply(&mut self, reply: &AiReply) {
        self.said.push(reply.failure.clone().unwrap_or_else(|| reply.text.clone()));
    }

    fn ai_tool(&mut self, tool: &AiTool) {
        self.used.push(format!("{} {}", tool.tool, tool.is_fine));
    }
}

fn decorator() -> Client<Decorator> {
    Client::with(Decorator::default())
}

#[test]
fn a_talk_has_the_tools_of_the_plugin_of_its_parts_and_of_its_groups() {
    let mut client = decorator();
    client.command("ask Where do I put the sofa?");
    let talk = client.ai_hears();
    assert_eq!((talk.words.as_str(), talk.instructions.as_str()), ("Where do I put the sofa?", WHO));
    let names: Vec<&str> = talk.tools.iter().map(|tool| tool.name.as_str()).collect();
    let all = ["move_furni", "hello", "times", "look", "count_furni", "list_placeable"];
    assert_eq!(names, all);
    let moving: serde_json::Value = serde_json::from_str(&talk.tools[0].schema).expect("a schema");
    let step = &moving["properties"]["steps"]["items"];
    assert_eq!(
        (&step["required"], &step["properties"]["furni"]["description"]),
        (&serde_json::json!(["furni", "to"]), &"Which furni moves".into())
    );
    assert_eq!(talk.tools[0].help, "Moves some furni.");
}

#[test]
fn the_room_is_counted_by_the_client_and_not_by_the_ai() {
    let mut client = decorator();
    client.room_has("chair");
    client.room_has("chair");
    client.room_has("lamp");
    client.command("ask How many chairs are there?");
    let counted = client.ai_uses("count_furni", r#"{"words": "chair"}"#).expect("a count");
    assert!(counted.contains("total 2"), "{counted}");
    let area = client.ai_uses("look", r#"{"area": "3,1"}"#).expect("a list");
    assert!(area.contains("lamp") && !area.contains("chair"), "{area}");
    assert!(client.ai_uses("look", "{}").expect("a map").contains("000000000000"));
    client.ai_says("There are 2 chairs");
    assert_eq!(
        (client.plugin().said.as_slice(), client.plugin().used[0].as_str()),
        (["There are 2 chairs".to_owned()].as_slice(), "count_furni true")
    );
}

#[test]
fn a_tool_says_what_was_wrong_so_that_the_ai_tries_again() {
    let mut client = decorator();
    let chair = client.room_has("chair");
    client.command("build a row of chairs");
    assert_eq!(client.ai_uses("move_furni", r#"{"steps": []}"#), Err("there is nothing to move".into()));
    let why = client
        .ai_uses("move_furni", r#"{"steps": [{"furni": "999", "to": {"x": 1, "y": 2}}]}"#)
        .expect_err("there is no such furni");
    assert!(why.contains("steps") && why.contains("furni") && why.contains("999"), "{why}");
    let given = format!(r#"{{"steps": [{{"furni": "{}", "to": {{"x": 3, "y": 2}}, "side": "East"}}]}}"#, chair.id);
    assert_eq!(client.ai_uses("move_furni", &given), Ok("1".into()));
    assert!(client.did(|| chair.move_to((3, 2))));
}

#[test]
#[should_panic(expected = "Ai.automate")]
fn what_others_notice_needs_to_be_automated() {
    let mut client = decorator();
    let chair = client.room_has("chair");
    client.command("ask Move it");
    let given = format!(r#"{{"steps": [{{"furni": "{}", "to": {{"x": 3, "y": 2}}}}]}}"#, chair.id);
    let _ = client.ai_uses("move_furni", &given);
}

#[test]
fn a_method_can_be_a_tool_and_a_command() {
    let mut client = decorator();
    client.command("hello Pip");
    client.command("ask Greet them");
    assert_eq!(client.ai_uses("hello", r#"{"name": "Ana"}"#), Ok("Done".into()));
    assert!(client.did(|| Chat.notice("Hello Pip")) && client.did(|| Chat.notice("Hello Ana")));
    assert_eq!((client.ai_uses("times", ""), client.ai_uses("times", "")), (Ok("1".into()), Ok("2".into())));
}

#[test]
fn a_talk_can_ask_for_one_of_the_models_there_are() {
    let mut client = decorator();
    client.has_model("large");
    client.has_model("small");
    client.command("quick Hello");
    assert_eq!(client.ai_hears().model.as_deref(), Some("small"));
    client.ai_says("Hi");
    client.command("ask Hello");
    assert_eq!(client.ai_hears().model, None);
}

#[test]
fn a_talk_that_fails_says_why_and_can_go_on() {
    let mut client = decorator();
    client.command("ask Hello");
    client.ai_fails("there is no internet");
    client.command("ask Hello again");
    client.ai_says("Hi");
    assert_eq!(client.plugin().said, ["there is no internet", "Hi"]);
}

#[plugin]
struct Builder {
    #[skip]
    asked: u32,
}

#[actions]
impl Builder {
    #[command("build")]
    fn build(&mut self, words: String) {
        Ai.automate(&Talk::new(WHO).with(RoomTools).with(FurniTools).with(FloorTools).with(WiredTools).with(UserTools).say(words));
    }

    /// Takes its time.
    #[tool]
    fn slow(&mut self) -> std::task::Poll<u32> {
        self.asked += 1;
        if self.asked < 3 { std::task::Poll::Pending } else { std::task::Poll::Ready(self.asked) }
    }
}

fn builder(furni: &[&str]) -> (Client<Builder>, Vec<Furni>) {
    let mut client = Client::with(Builder::default());
    client.room_obeys();
    let furni = furni.iter().map(|class| client.room_has(class)).collect();
    client.command("build it");
    (client, furni)
}

impl Builder {
    fn orders(client: &mut Client<Self>, orders: &str) -> Result<String, String> {
        client.ai_uses("build", &serde_json::json!({ "orders": orders }).to_string())
    }
}

fn now(client: &mut Client<Builder>, words: &str) -> String {
    let told = client.ai_uses("look", &serde_json::json!({ "words": words }).to_string()).expect("a room");
    let without_numbers = |line: &str| match line.split_once(": ") {
        Some((kind, pieces)) => format!("{kind}: {}", pieces.split(' ').filter_map(|piece| piece.find('@').map(|at| &piece[at..])).collect::<Vec<_>>().join(" ")),
        None => line.to_owned(),
    };
    told.lines().skip(1).map(without_numbers).collect::<Vec<_>>().join("|")
}

#[test]
fn a_tool_that_takes_its_time_is_asked_again() {
    let (mut client, _) = builder(&[]);
    assert_eq!(client.ai_uses("slow", ""), Ok("3".into()));
}

#[test]
fn a_furni_is_raised_with_the_stacking_tile_which_goes_back_to_its_place() {
    let (mut client, furni) = builder(&["bed", "tile_stackmagic"]);
    let (bed, pad) = (&furni[0], &furni[1]);
    let before = now(&mut client, "stackmagic");
    assert_eq!(Builder::orders(&mut client, &format!("{} ^2.5", bed.id)), Ok("1 of 1 done".into()));
    assert_eq!(now(&mut client, "bed"), "bed: @1,1N^2.5");
    assert_eq!(now(&mut client, "stackmagic"), before, "{}", pad.id);
    assert_eq!(Builder::orders(&mut client, &format!("{} E", bed.id)), Ok("1 of 1 done".into()));
    assert_eq!(now(&mut client, "bed"), "bed: @1,1E^2.5", "what is only turned stays as high");
    assert_eq!(Builder::orders(&mut client, "undo"), Ok("1 of 1 done".into()));
    assert_eq!(Builder::orders(&mut client, "undo"), Ok("1 of 1 done".into()));
    assert_eq!(now(&mut client, "bed"), "bed: @1,1N");
    assert!(Builder::orders(&mut client, "undo").is_err(), "there is nothing else to undo");
}

#[test]
fn without_a_stacking_tile_it_says_what_is_missing() {
    let (mut client, furni) = builder(&["bed"]);
    let why = Builder::orders(&mut client, &format!("{} ^2", furni[0].id)).expect_err("it has none");
    assert!(why.contains("needs a stacking tile"), "{why}");
}

#[test]
fn what_is_placed_gets_its_height_its_state_and_its_id() {
    let (mut client, _) = builder(&[]);
    client.has_furni("lamp");
    client.builders_lend("tile_stackmagic");
    client.builders_lend("block");
    let told = Builder::orders(&mut client, "+lamp 4,4 E ^3 #2\n+block 6,6..7,7\n+lamp 5,5").expect("most of it is done");
    assert!(told.starts_with("5 of 6 done") && told.contains("new lamp: ") && told.contains("+lamp 5,5: the player has none"), "{told}");
    assert!(now(&mut client, "lamp").ends_with("@4,4E^3#2"), "{}", now(&mut client, "lamp"));
    assert_eq!(now(&mut client, "block"), "block: @6,6..7,7N", "what fills an area is told together");
    assert_eq!(now(&mut client, "stackmagic"), "", "what was lent for the height goes back");
    assert_eq!(Builder::orders(&mut client, "undo"), Ok("5 of 5 done".into()));
    assert_eq!(now(&mut client, "block"), "");
}

#[test]
fn what_rests_on_others_is_not_left_on_the_stacking_tile() {
    let (mut client, furni) = builder(&["bed", "table", "tile_stackmagic"]);
    let orders = format!("{} 5,5 ^4\n{} 5,5", furni[0].id, furni[1].id);
    assert_eq!(Builder::orders(&mut client, &orders), Ok("2 of 2 done".into()));
    assert_eq!(now(&mut client, "table"), "table: @5,5N^5");
}

#[test]
fn what_cannot_be_done_is_told_and_the_rest_is_done() {
    let (mut client, furni) = builder(&["bed"]);
    let orders = format!("999 4,4\n{} up\n{} 3,3 S", furni[0].id, furni[0].id);
    let told = Builder::orders(&mut client, &orders).expect("one is done");
    let twice = Builder::orders(&mut client, &format!("{} 4,4\n{} 3,3", furni[0].id, furni[0].id)).expect("both are done");
    assert!(twice.contains("moved more than once"), "{twice}");
    assert!(told.starts_with("1 of 2 done") && told.contains("999: it is not in the room") && told.contains("`up` is not"), "{told}");
    assert_eq!(now(&mut client, "bed"), "bed: @3,3S");
}

#[test]
fn a_block_is_painted_with_the_nearest_colour_it_has_and_its_colour_is_seen() {
    let (mut client, furni) = builder(&["block_recolorable", "block_recolorable", "sofa"]);
    let block = furni[0].clone();
    assert!(now(&mut client, "block").starts_with("block_recolorable =#ffffff: "), "one colour is said once");
    assert_eq!(Builder::orders(&mut client, &format!("{} =#0000ee", block.id)), Ok("1 of 1 done".into()));
    assert!(client.did(|| block.recolor(Color::BLUE)));
    assert!(now(&mut client, "block").contains("@1,1N=#0055cc"), "{}", now(&mut client, "block"));
    assert_eq!(Builder::orders(&mut client, "all block_recolorable =red"), Ok("2 of 2 done".into()));
    assert!(now(&mut client, "block").starts_with("block_recolorable =#cc0000: "));
    assert!(Builder::orders(&mut client, "all sofa =red").is_err_and(|why| why.contains("only the blocks")));
    assert_eq!(Builder::orders(&mut client, "undo"), Ok("2 of 2 done".into()));
    assert_eq!(Builder::orders(&mut client, "undo"), Ok("1 of 1 done".into()));
    assert!(now(&mut client, "block").starts_with("block_recolorable =#ffffff: "));
}

#[test]
fn only_the_blocks_of_a_colour_are_painted_and_all_at_once_when_nothing_else_is_like_them() {
    let (mut client, furni) = builder(&["block_recolorable"; 8]);
    let paint = |client: &mut Client<Builder>, orders: &str| Builder::orders(client, orders);
    let colors = |client: &mut Client<Builder>| {
        let blocks = now(client, "block");
        [blocks.matches("#0055cc").count(), blocks.matches("#cc0000").count()]
    };
    let two = format!("{} =blue\n{} =blue", furni[0].id, furni[1].id);
    assert_eq!(paint(&mut client, &two), Ok("2 of 2 done".into()));
    assert_eq!(paint(&mut client, "all *=white =red"), Ok("6 of 6 done".into()));
    assert!(client.did(|| furni[2].recolor_alike(Alike::KindAndColor, Color::named("#cc0000").expect("a colour"))));
    assert!(now(&mut client, "block").contains("#0055cc"), "the blue ones stay: {:?}", colors(&mut client));
    assert_eq!(paint(&mut client, "undo"), Ok("6 of 6 done".into()));
    let five: Vec<String> = furni[2..7].iter().map(|furni| furni.id.to_string()).collect();
    let told = paint(&mut client, &format!("{} =red", five.join(","))).expect("they are painted one by one");
    assert!(told.starts_with("5 of 5 done"), "{told}");
    let white = now(&mut client, "block").matches("#ffffff").count();
    assert_eq!(white, 1, "the last one is like them and was not asked for: {}", now(&mut client, "block"));
    assert!(paint(&mut client, "all *=white 30,30..31,31 =red").is_err_and(|why| why.contains("none there")));
}

#[test]
fn all_of_a_kind_change_together_in_an_area_or_in_the_whole_room() {
    let (mut client, _) = builder(&["lamp", "lamp", "lamp", "sofa", "tile_stackmagic"]);
    assert_eq!(Builder::orders(&mut client, "all lamp 1,1..2,1 #1"), Ok("2 of 2 done".into()));
    assert!(now(&mut client, "lamp").contains("@1,1..2,1N#1"), "{}", now(&mut client, "lamp"));
    assert_eq!(Builder::orders(&mut client, "-all *"), Ok("4 of 4 done".into()));
    assert!(now(&mut client, "stackmagic").contains('@'), "the stacking tile stays");
    assert!(Builder::orders(&mut client, "-all chair").is_err());
}

#[test]
fn the_floor_is_drawn_in_the_editor_and_the_player_saves_it() {
    let (mut client, _) = builder(&["lamp"]);
    let told = client.ai_uses("draw_floor", r#"{"orders": "1,1..3,2 2\n0,5..11,11 x\ndoor 0,2 E\nhere 4"}"#).expect("it is drawn");
    assert!(told.contains("door 0,2 E") && told.contains("y1 0022") && told.contains("y2 0222"), "{told}");
    assert!(told.contains("1 tiles stay") && told.contains("`here 4` is not") && told.contains("Tell the player to save it"), "{told}");
    let told = client.ai_uses("draw_floor", r#"{"orders": "reset"}"#).expect("it is as it was");
    assert!(told.contains("y0-11 000000000000"), "{told}");
}

#[test]
fn the_variables_of_the_wired_are_read_and_changed() {
    let (mut client, furni) = builder(&["lamp"]);
    client.wired_value(WiredOwner::Room, "score", 3);
    client.wired_value(&furni[0], "power", 1);
    let told = client.ai_uses("look_wired", "{}").expect("the variables");
    assert_eq!(told, "of the room: score\nof each furni: power\nvalues of room: score=3");
    let changes = format!(r#"{{"changes": "score = 7\\npower of {} = 9\\nother = 1"}}"#, furni[0].id).replace("\\\\", "\\");
    let told = client.ai_uses("set_wired", &changes).expect("two of them change");
    assert!(told.starts_with("2 of 3 done") && told.contains("There is: score"), "{told}");
    let told = client.ai_uses("look_wired", &format!(r#"{{"of": "{}"}}"#, furni[0].id)).expect("the furni");
    assert!(told.ends_with("power=9"), "{told}");
}

#[test]
fn the_ai_knows_the_furni_by_short_numbers() {
    let (mut client, furni) = builder(&["lamp", "sofa", "lamp", "lamp"]);
    let told = client.ai_uses("look", "{}").expect("a room");
    assert!(told.contains("lamp: f1@1,1N f2,f3@3,1..4,1N") && told.contains("sofa: f4@2,1N"), "{told}");
    assert_eq!(Builder::orders(&mut client, "f1..f3 #1\nf4 6,6"), Ok("4 of 4 done".into()));
    assert!(client.did(|| furni[1].move_to((6, 6))) && client.did(|| furni[3].use_it()));
    assert!(client.ai_uses("look", r#"{"words": "sofa"}"#).is_ok_and(|told| told.ends_with("f4@6,6N")), "they keep their number");
    assert!(Builder::orders(&mut client, "-1,3").is_err_and(|why| why.contains("can be a tile")), "it may mean a tile");
}

#[test]
fn a_room_too_large_to_be_told_is_told_by_its_kinds() {
    let (mut client, _) = builder(&[]);
    for at in 0..1500 {
        let kind = format!("kind_{:02}_with_a_long_name", at % 50);
        let furni = client.room_has(&kind);
        client.change_furni(furni.id, |furni| furni.height = (at % 37) as f32);
    }
    let told = client.ai_uses("look", "{}").expect("a room");
    assert!(told.contains("furni 1500 are too many") && told.contains("kind_07_with_a_long_name x30"), "{}", &told[..300]);
    assert!(told.len() < 10_000, "{}", told.len());
    let some = client.ai_uses("look", r#"{"words": "kind_07"}"#).expect("some of them");
    assert!(some.contains("furni 30\n") && some.contains('@'), "{some}");
}

#[test]
fn the_player_does_what_the_ai_says_and_the_others_are_seen() {
    let (mut client, _) = builder(&[]);
    client.enters("Pip");
    let told = client.ai_uses("look_users", "{}").expect("who is there");
    assert!(told.starts_with("users 2\n") && told.contains("Pip ") && told.contains(" the player"), "{told}");
    let given = r#"{"orders": "look 3,3\ndance Normal\nexpress Wave\nfly 4,4"}"#;
    let told = client.ai_uses("act_as_player", given).expect("most of it");
    assert!(told.starts_with("3 done\n") && told.contains("`fly 4,4` is not"), "{told}");
    assert!(client.did(|| Me.look_at((3, 3))) && client.did(|| Me.dance(Dance::Normal)) && client.did(|| Me.express(Expression::Wave)));
    assert!(client.ai_uses("act_as_player", r#"{"orders": "fly"}"#).is_err());
}

fn lever_box(furni: FurniId) -> WiredBox {
    let choice = WiredFieldValue::Choice { options: vec!["On".into(), "Off".into()], chosen: Some(0) };
    let field = |number, title: &str, value| WiredField { number, title: title.into(), value };
    WiredBox {
        furni,
        kind: WiredKind::Effect,
        name: "Change state".into(),
        picks_furni: true,
        picks_twice: false,
        most_furni: 5,
        picked: Vec::new(),
        picked_second: Vec::new(),
        fields: vec![
            field(3, "State", choice),
            field(5, "Delay", WiredFieldValue::Number { text: "0".into(), least: "0".into(), most: "60".into() }),
            field(6, "Who", WiredFieldValue::Marks { options: vec![("Me".into(), true), ("Others".into(), false)] }),
        ],
    }
}

#[test]
fn the_boxes_of_the_wired_are_read_and_set_up() {
    let (mut client, furni) = builder(&["wf_effect", "door", "lever"]);
    client.room_has_box(lever_box(furni[0].id));
    client.ai_uses("look", "{}").expect("a room");
    let told = client.ai_uses("look_boxes", r#"{"boxes": "f3"}"#).expect("the box");
    assert!(told.contains("Change state, effect\nfurni: none (5 at most)\n[3] State: 1 of: 1 On, 2 Off"), "{told}");
    assert!(told.contains("[5] Delay: 0 (0 to 60)\n[6] Who: 1 marked of: 1 Me, 2 Others"), "{told}");
    let changes = r#"{"changes": "f3 furni=f1 [3]=off [5]=1.5 [6]=2\nf1 [3]=1\nf3 [3]=9"}"#;
    let told = client.ai_uses("set_boxes", changes).expect("one of them");
    assert!(told.starts_with("f3 saved\n") && told.contains("f1 not saved") && told.contains("is not one of its 2 options"), "{told}");
    let now = client.box_of(furni[0].id).expect("it is there");
    assert_eq!(now.picked, [furni[1].id]);
    assert!(matches!(&now.field("state").expect("a field").value, WiredFieldValue::Choice { chosen: Some(1), .. }));
    assert!(matches!(&now.field("delay").expect("a field").value, WiredFieldValue::Number { text, .. } if text == "1.5"));
    assert!(matches!(&now.fields[2].value, WiredFieldValue::Marks { options } if !options[0].1 && options[1].1));
}
