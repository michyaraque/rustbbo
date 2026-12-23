//! A program with one plugin, as almost all of them: its timers know which one it is, and its tests describe the room and use its
//! window with little to write.

use plugins::prelude::*;
use plugins::testing::Client;

#[plugin]
struct Shelf {
    #[skip]
    search: String,
    #[skip]
    taken: Vec<String>,
    visits: u32,
    #[skip]
    timer: Timer,
    #[skip]
    ticks: u32,
}

#[events]
impl Events for Shelf {
    fn room_entered(&mut self, entered: &RoomEntered) {
        self.visits += u32::from(!entered.was_here);
    }
}

#[actions]
impl Shelf {
    #[command("wait")]
    fn wait(&mut self) {
        self.timer.every(Duration::from_secs(1), |shelf| shelf.ticks += 1);
        Clock.after(Duration::from_secs(5), Self::rest);
    }

    #[command("mine")]
    fn mine(&mut self) {
        Chat.notice(if Room.is_mine() { "Mine" } else { "Of another" });
    }

    #[window("Shelf")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.input("", &mut self.search).placeholder("Look for a furni");
        for user in Users.all().iter().filter(|user| !user.is_me) {
            ui.avatar(&user.look);
        }
        for OwnedKind { class, count } in Inventory.kinds() {
            let row = ui.row(|ui| {
                ui.furni_icon(&class.code);
                ui.text(&class.name);
                ui.text(format!("x{count}"));
                if ui.button("Drop").clicked() {
                    self.taken.clear();
                }
            });
            if row.clicked() {
                self.taken.push(class.name);
            }
        }
    }
}

impl Shelf {
    fn rest(&mut self) {
        self.timer.stop();
    }
}

fn shelf() -> Client<Shelf> {
    let mut client = Client::with(Shelf::default());
    for class in ["throne", "lamp", "throne"] {
        client.has_furni(class);
    }
    client
}

#[test]
fn a_timer_knows_its_plugin_without_its_type() {
    let mut client = shelf();
    client.command("wait");
    client.wait(Duration::from_secs(20));
    assert_eq!(client.plugin().ticks, 5);
}

#[test]
fn only_a_room_that_is_entered_counts_as_a_visit() {
    let mut client = shelf();
    client.restart();
    assert_eq!(client.plugin().visits, 0);
    client.enter_room("The cave");
    assert_eq!(client.plugin().visits, 1);
}

#[test]
fn a_test_says_whose_the_room_is() {
    let mut client = shelf();
    client.command("mine");
    assert!(client.did(|| Chat.notice("Of another")));
    client.room_is_mine();
    client.change_room(|room| room.name = "The cave".into());
    client.command("mine");
    assert!(client.did(|| Chat.notice("Mine")));
    client.is_here("Pip");
    assert!(client.change_user("Pip", |user| user.is_friend = true).is_friend && client.user("Pip").is_friend);
}

#[test]
fn a_row_is_clicked_whole_and_what_is_in_it_on_its_own() {
    let mut client = shelf();
    let mut window = client.open(Shelf::PANEL);
    window.click("lamp").click("throne");
    assert!(window.shows("x2"));
    assert_eq!(client.plugin().taken, ["lamp", "throne"]);
    client.open(Shelf::PANEL).row("lamp").click("Drop");
    assert!(client.plugin().taken.is_empty());
}

#[test]
fn what_has_no_label_is_found_and_listed_by_what_it_is() {
    let mut client = shelf();
    client.is_here("Pip");
    let mut window = client.open(Shelf::PANEL);
    window.write("Look for a furni", "thr");
    let story = window.story();
    for line in ["field \"Look for a furni\"", "avatar without a name", "row \"lamp\"", "furni \"throne\"", "button \"Drop\""] {
        assert!(story.contains(line), "{line} is not in {story}");
    }
    assert_eq!(client.plugin().search, "thr");
}
