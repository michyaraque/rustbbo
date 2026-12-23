//! What a plugin keeps: the time that is left and what was saved by another version of it.

use plugins::prelude::*;
use plugins::testing::Client;

#[part]
struct Oven {
    #[skip]
    timer: Timer,
    #[skip]
    baked: u32,
}

#[actions]
impl Oven {
    #[command("bake")]
    fn bake(&mut self, seconds: u64) {
        self.timer.after(Duration::from_secs(seconds), |oven: &mut Self| oven.baked += 1);
    }

    #[command("knead")]
    fn knead(&mut self) {
        self.timer.every(Duration::from_secs(10), |oven: &mut Self| {
            oven.baked += 1;
            if oven.baked == 3 {
                oven.timer.stop();
            }
        });
    }

    #[command("nest")]
    fn nest(&mut self) {
        let mut inside = Timer::default();
        inside.after(Duration::from_secs(20), |oven: &mut Self| oven.baked += 10);
        self.timer.after(Duration::from_secs(30), move |_: &mut Self| drop(inside));
    }

    #[command("pause")]
    fn pause(&mut self) {
        self.timer.pause();
    }

    #[command("go")]
    fn go_on(&mut self) {
        self.timer.go_on();
    }

    #[window("Oven")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.text(&self.timer);
    }
}

#[plugin]
struct Kitchen {
    #[part]
    oven: Oven,
    #[skip]
    greeted: u32,
}

#[events]
impl Events for Kitchen {
    fn started(&mut self) {
        Clock.after(Duration::from_secs(1), |kitchen: &mut Self| kitchen.greeted += 1);
    }
}

fn kitchen() -> Client<Kitchen> {
    Client::with(Kitchen::default())
}

fn seconds(client: &mut Client<Kitchen>, seconds: u64) -> (u32, String) {
    client.wait(Duration::from_secs(seconds));
    (client.plugin().oven.baked, client.plugin().oven.timer.to_string())
}

#[test]
fn a_timer_counts_down_and_can_wait() {
    let mut client = kitchen();
    assert!(client.plugin().oven.timer.is_stopped());
    client.command("bake 100");
    assert_eq!(seconds(&mut client, 40), (0, "1:00".to_owned()));
    assert!((client.plugin().oven.timer.progress() - 0.4).abs() < 0.001);
    client.command("pause");
    assert_eq!(seconds(&mut client, 500), (0, "1:00".to_owned()));
    let timer = &client.plugin().oven.timer;
    assert!(!timer.is_running() && !timer.is_stopped());
    client.command("go");
    assert_eq!(seconds(&mut client, 59), (0, "0:01".to_owned()));
    assert_eq!(seconds(&mut client, 1), (1, "0:00".to_owned()));
    assert!(client.plugin().oven.timer.is_stopped());
    assert_eq!((seconds(&mut client, 500).0, client.plugin().greeted), (1, 1));
}

#[test]
fn a_timer_that_repeats_keeps_its_period_after_a_pause() {
    let mut client = kitchen();
    client.command("knead");
    assert_eq!(seconds(&mut client, 14), (1, "0:06".to_owned()));
    client.command("pause");
    client.wait(Duration::from_secs(60));
    client.command("go");
    assert_eq!(seconds(&mut client, 5), (1, "0:01".to_owned()));
    assert_eq!(seconds(&mut client, 1), (2, "0:10".to_owned()));
    assert_eq!(seconds(&mut client, 9).0, 2);
    assert_eq!(seconds(&mut client, 1).0, 3);
    assert_eq!(seconds(&mut client, 100).0, 3);
}

#[test]
fn starting_a_timer_again_forgets_what_it_did() {
    let mut client = kitchen();
    client.command("knead");
    client.command("bake 60");
    assert_eq!(seconds(&mut client, 59).0, 0);
    assert_eq!(seconds(&mut client, 100).0, 1);
}

#[test]
fn a_timer_inside_of_what_waits_stops_with_it() {
    let mut client = kitchen();
    client.command("nest");
    client.command("bake 10");
    assert_eq!(seconds(&mut client, 100).0, 1);
}

#[test]
fn what_shows_the_time_is_woken_every_second_and_nothing_else_is() {
    let mut client = kitchen();
    client.command("bake 90");
    assert!(client.open(Oven::PANEL).shows("1:30"));
    client.wait(Duration::from_secs(30));
    assert!(client.open(Oven::PANEL).shows("1:00"));
    assert!(client.done().is_empty());
}

#[saved]
struct Dish {
    name: String,
    #[default(4)]
    plates: u32,
    #[default(Sound::Credits)]
    sound: Sound,
    #[skip]
    is_hot: bool,
}

#[saved]
struct Carte(Vec<Dish>);

#[plugin]
struct Cook {
    menu: Carte,
    day: Day,
}

#[test]
fn a_struct_keeps_what_was_saved_when_its_fields_change() {
    let mut cook = Cook::default();
    let old = r#"{"menu":[{"name":"Soup","spoons":2},{"name":"Pie","plates":"many"},{"name":"Rice","plates":9}],"day":{"year":2025,"month":3,"day":14}}"#;
    assert!(cook.use_settings(old));
    let dish = |name: &str, plates| Dish { name: name.into(), plates, ..Dish::default() };
    assert_eq!(cook.menu, Carte(vec![dish("Soup", 4), dish("Pie", 4), dish("Rice", 9)]));
    assert_eq!(cook.day.to_string(), "2025-03-14");
    cook.menu.0[0].is_hot = true;
    let text = cook.settings();
    assert!(!text.contains("is_hot"));
    assert!(cook.use_settings(&text) && !cook.menu.0[0].is_hot);
}

#[part]
struct Pantry {
    #[was("spice")]
    #[was("herb")]
    pepper: String,
}

#[plugin]
struct Larder {
    #[was("jars")]
    #[default(2)]
    pots: u32,
    #[part]
    #[was("cupboard")]
    pantry: Pantry,
}

#[test]
fn a_setting_with_another_name_keeps_what_it_had() {
    let mut larder = Larder::default();
    assert!(larder.use_settings(r#"{"jars":7,"cupboard":{"herb":"mint"}}"#));
    assert_eq!((larder.pots, larder.pantry.pepper.as_str()), (7, "mint"));
    let text = larder.settings();
    assert!(!text.contains("jars") && !text.contains("herb"), "{text}");
    assert!(larder.use_settings(r#"{"jars":7,"pots":3}"#));
    assert_eq!((larder.pots, larder.pantry.pepper.as_str()), (3, ""));
}
