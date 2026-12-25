use plugins::prelude::*;
use plugins::testing::Client;

#[derive(Debug, Clone, Copy, PartialEq, Choice)]
enum Mood {
    Calm,
    VeryLoud,
}

#[plugin]
struct Porter {
    still: bool,
    #[default("ping")]
    word: String,
    #[default(80)]
    light: u8,
    #[default(Mood::Calm)]
    mood: Mood,
    #[skip]
    seen: u32,
    #[skip]
    is_sure: bool,
}

#[events]
impl Events for Porter {
    fn walk(&mut self, step: &mut Walk) {
        if self.still {
            step.cancel();
        }
        step.tile.x += 1;
    }

    fn chat(&mut self, line: &mut Line) {
        if line.contains(&self.word) {
            log!("{} rang", line.name);
            Sound::CuckooClock.play();
        }
    }

    fn user_entered(&mut self, user: &User) {
        self.seen += 1;
        if Users.all().len() > 2 && Purse.credits() >= 10 {
            user.whisper("Welcome");
        }
        Clock.after(Duration::from_secs(5), |plugin: &mut Self| plugin.seen = 0);
    }

    fn answered(&mut self, answer: &Answered) {
        self.is_sure = answer.is_yes_to("Sure?");
    }
}

#[actions]
impl Porter {
    #[key(Key::F6)]
    #[command("still", if self.light > 0)]
    fn toggle_still(&mut self) {
        self.still = !self.still;
    }

    #[menu(Menu::User, "Copy the look", if !user.is_friend)]
    #[command("clone")]
    fn copy_look(&mut self, user: User) {
        user.copy_look();
    }

    #[command("doubt")]
    fn doubt(&mut self) {
        Windows.confirm("Sure?");
    }

    #[command("rename")]
    #[ask("Which word?")]
    fn rename(&mut self, word: String) {
        self.word = word;
    }

    #[every(Duration::from_secs(1))]
    fn tick(&mut self) {
        self.light = self.light.saturating_sub(1);
    }

    #[overlay]
    fn marks(&mut self, over: &mut Overlay) {
        for user in Users.all().iter().filter(|user| user.is_friend) {
            over.user(user.index).text("Friend");
        }
    }

    #[window("Porter")]
    #[command("porter")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.tab("Door", |ui| {
            ui.toggle("Stand still", &mut self.still);
            ui.input("Word", &mut self.word);
        });
        ui.tab("Room", |ui| {
            ui.slider("Light", &mut self.light, 0..=100);
            ui.choice("Mood", &mut self.mood);
            if ui.button("Reset").confirm("Lose it all?").clicked() {
                self.light = 80;
            }
        });
    }
}

fn client() -> Client<Porter> {
    Client::with(Porter::default())
}

#[test]
fn asking_about_a_ghost_does_not_create_another_one() {
    let mut client = client();
    let chair = FurniClass { code: "chair".into(), ..FurniClass::default() };
    let stack = || chair.show_ghost((2, 3), Direction::East, 0);
    let raised = || Scenery.show_ghost("chair", (2, 3, 1.5), Direction::East, 0);
    assert!(!client.did(stack));
    let first = stack().expect("stack");
    assert!(client.did(stack));
    assert!(!client.did(raised));
    assert_eq!(chair.show_ghost((2, 3, f32::NAN), Direction::East, 0), None);
    for _ in 1..plugins::limits::MOST_GHOSTS {
        assert!(raised().is_some());
    }
    assert!(client.did(raised));
    assert_eq!(stack(), None);
    Scenery.remove_ghosts();
    assert_ne!(stack().expect("after clearing"), first);
    Scenery.clean_all();
    assert!(raised().is_some());
    client.enter_room("Another room");
    assert!(stack().is_some());
}

#[test]
fn events_are_changed_and_cancelled() {
    let mut client = client();
    let step = client.walk((4, 5));
    assert_eq!((step.tile.x, step.is_cancelled()), (5, false));
    client.press(Key::F6);
    assert!(client.walk((4, 5)).is_cancelled());
}

#[test]
fn what_the_plugin_does_is_asked_as_it_writes_it() {
    let mut client = client();
    client.says("Pip", "hello");
    assert!(!client.did(|| Sound::CuckooClock.play()));
    client.says("Pip", "a PING");
    assert!(client.did(|| Sound::CuckooClock.play()));
    assert_eq!(client.logged(), ["Pip rang"]);
    client.forget();
    assert!(client.done().is_empty());
}

#[test]
fn the_plugin_sees_what_the_test_describes() {
    let mut client = client();
    client.has(50, Currency::Credits);
    client.enters("Pip");
    assert!(!client.did(|| Chat.whisper("Pip", "Welcome")));
    client.enters("Ana");
    assert!(client.did(|| Chat.whisper("Ana", "Welcome")));
    client.when(|| Purse.credits(), 5);
    client.enters("Leo");
    assert!(!client.did(|| Chat.whisper("Leo", "Welcome")));
}

#[test]
fn time_passes_at_will() {
    let mut client = client();
    client.enters("Pip");
    client.wait(Duration::from_secs(4));
    assert_eq!((client.plugin().seen, client.plugin().light), (1, 75));
    client.wait(Duration::from_secs(1));
    assert_eq!(client.plugin().seen, 0);
}

#[test]
fn menus_and_overlays_follow_their_conditions() {
    let mut client = client();
    client.has_friend("Ana");
    let pip = client.is_here(User { look: Look::new("hd-180-1", Gender::Male), ..User::from("Pip") });
    client.is_here("Ana");
    assert_eq!(client.menu_of("Pip"), ["Copy the look"]);
    assert!(client.menu_of("Ana").is_empty());
    client.choose("Copy the look", "Pip");
    assert!(client.did(|| Me.wear(&pip.look)));
    assert_eq!(client.me().look, pip.look);
    assert!(client.draws("Friend"));
}

#[test]
fn windows_are_used_by_what_they_say() {
    let mut client = client();
    client.command("porter");
    assert!(client.is_open(Porter::PANEL));
    client.open(Porter::PANEL).toggle("Stand still").write("Word", "pong").tab("Room").slide("Light", 20).pick("Mood", "Very loud");
    let Porter { still, word, light, mood, .. } = client.plugin();
    assert_eq!((*still, word.as_str(), *light, *mood), (true, "pong", 20, Mood::VeryLoud));
    let mut window = client.open(Porter::PANEL);
    assert_eq!((window.value("Mood"), window.value("Light")), ("Very loud".to_owned(), "20".to_owned()));
    window.click("Reset");
    assert_eq!((client.question().as_deref(), client.plugin().light), (Some("Lose it all?"), 20));
    client.say_yes();
    assert_eq!(client.plugin().light, 80);
}

#[test]
fn questions_are_answered() {
    let mut client = client();
    client.command("rename");
    client.reply("pong");
    assert_eq!(client.plugin().word, "pong");
    client.command("doubt");
    client.say_no();
    assert!(!client.plugin().is_sure);
    client.command("doubt");
    client.say_yes();
    assert!(client.plugin().is_sure);
}

#[test]
fn a_command_with_a_false_condition_does_nothing() {
    let mut client = Client::with(Porter { light: 0, ..Porter::default() });
    client.command("still");
    assert!(!client.plugin().still);
}

#[test]
fn only_what_is_saved_remains() {
    let mut client = client();
    client.enters("Pip");
    client.command("still");
    client.restart();
    assert_eq!((client.plugin().still, client.plugin().seen), (true, 0));
}

fn complaint(test: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let error = std::panic::catch_unwind(test).expect_err("it should fail");
    error.downcast_ref::<String>().cloned().unwrap_or_default()
}

#[test]
fn a_failure_says_what_there_was() {
    let missing = complaint(|| _ = client().open(Porter::PANEL).toggle("Light"));
    assert!(
        missing.contains("no switch \"Light\"") && missing.contains("switch \"Stand still\"") && missing.contains("\"Room\""),
        "{missing}"
    );
    let command = complaint(|| client().command("stil"));
    assert_eq!(command, "the plugin has no command stil. It has: still, clone, doubt, rename, porter");
    let user = complaint(|| client().command("clone Pip"));
    assert!(user.contains("client.is_here(\"Pip\")"), "{user}");
    let unknown = complaint(|| {
        let _client = client();
        Trade.state();
    });
    assert!(unknown.contains("client.when(|| Trade.state(), …)"), "{unknown}");
}

#[plugin]
struct Lamp {
    #[default(90)]
    light: u8,
    #[skip]
    times: u32,
}

#[events]
impl Events for Lamp {
    fn settings_changed(&mut self) {
        self.times += 1;
        Scenery.light(Color::BLUE, self.light);
    }

    fn user_entered(&mut self) {
        self.light = 10;
    }

    fn arrived(&mut self) {
        self.times += 100;
    }
}

#[actions]
impl Lamp {
    #[command("lamp")]
    fn shine(&mut self, light: u8) {
        self.light = light;
    }

    #[window("Lamp")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.slider("Light", &mut self.light, 0..=255);
    }
}

#[test]
fn the_settings_are_applied_at_the_start_and_only_when_one_changes() {
    let mut client = Client::with(Lamp::default());
    assert!(client.did(|| Scenery.light(Color::BLUE, 90)));
    client.command("lamp 40");
    assert!(client.did(|| Scenery.light(Color::BLUE, 40)));
    client.command("lamp 40");
    assert_eq!(client.plugin().times, 2);
    client.open(Lamp::PANEL).slide("Light", 200);
    assert!(client.did(|| Scenery.light(Color::BLUE, 200)));
    client.enters("Pip");
    assert!(client.did(|| Scenery.light(Color::BLUE, 10)));
    client.happens(Arrived { tile: Tile { x: 1, y: 1 } });
    assert_eq!(client.plugin().times, 104);
    client.restart();
    assert_eq!((client.plugin().light, client.plugin().times), (10, 1));
}
