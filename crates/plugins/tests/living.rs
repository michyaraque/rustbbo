use plugins::prelude::*;
use plugins::testing::Client;

#[plugin]
struct Steward {
    #[skip]
    seats: Vec<String>,
    #[skip]
    steps: u32,
    #[skip]
    votes: u32,
}

#[events]
impl Events for Steward {
    fn moved(&mut self, moved: &Moved) {
        self.steps += u32::from(moved.is_walking);
    }

    fn user_arrived(&mut self, arrived: &UserArrived) {
        if arrived.tile == (Tile { x: 3, y: 4 }) {
            arrived.user.whisper("welcome to the bar");
        }
    }

    fn user_posed(&mut self, posed: &Posed) {
        if posed.pose == Pose::Sit {
            self.seats.push(posed.user.name.clone());
        }
    }

    fn doorbell(&mut self, bell: &mut Doorbell) {
        if Friends.named(&bell.name).is_some() {
            bell.let_in();
            bell.cancel();
        }
    }

    fn user_signed(&mut self, signed: &Signed) {
        self.votes += u32::from(signed.sign == Sign::Heart);
    }

    fn wired_value(&mut self, change: &WiredValueChange) {
        if change.name() == "points" && change.now.as_ref().is_some_and(|now| now.value >= 10) {
            Sound::CuckooClock.play();
        }
    }

    fn collections(&mut self, found: &Collections) {
        for collection in found.collections.iter().filter(|collection| !collection.is_complete()) {
            log!("{} lacks {}", collection.name, collection.missing().count());
        }
    }
}

#[actions]
impl Steward {
    #[menu(Menu::Friend, "Invite to the bar", if friend.is_online)]
    #[command("bar")]
    fn invite(&mut self, friend: Friend) {
        friend.invite("come to the bar");
    }
}

#[test]
fn the_steps_of_everybody_are_told() {
    let mut client = Client::with(Steward::default());
    let pip = client.is_here("Pip");
    client.walks("Pip", (3, 4));
    client.walks("Me", (5, 5));
    client.poses("Pip", Pose::Sit);
    assert!(client.did(|| pip.whisper("welcome to the bar")));
    assert_eq!((client.plugin().steps, client.plugin().seats.as_slice()), (1, &["Pip".to_owned()][..]));
}

#[test]
fn a_friend_who_rings_is_let_in() {
    let mut client = Client::with(Steward::default());
    client.has_friend("Pip");
    assert!(client.rings("Pip").is_cancelled() && !client.rings("Leo").is_cancelled());
    assert_eq!((client.did(|| Room.let_in("Pip")), client.did(|| Room.let_in("Leo"))), (true, false));
}

#[test]
fn signs_can_be_counted() {
    let mut client = Client::with(Steward::default());
    client.is_here("Pip");
    client.holds_sign("Pip", Sign::Heart);
    client.holds_sign("Me", Sign::Skull);
    assert_eq!(client.plugin().votes, 1);
}

#[test]
fn a_value_is_told_when_it_is_another_one() {
    let mut client = Client::with(Steward::default());
    let pip = client.is_here("Pip");
    client.wired_value(&pip, "points", 9);
    assert!(!client.did(|| Sound::CuckooClock.play()));
    client.wired_value(&pip, "points", 10);
    assert!(client.did(|| Sound::CuckooClock.play()));
}

#[test]
fn an_entry_of_the_menu_of_a_friend_receives_them() {
    let mut client = Client::with(Steward::default());
    let pip = client.has_friend("Pip");
    assert_eq!(client.menu_of(&pip), ["Invite to the bar"]);
    client.choose("Invite to the bar", &pip);
    assert!(client.did(|| pip.invite("come to the bar")));
    client.command("bar Pip");
    let away = Friend { is_online: false, ..pip };
    assert!(client.menu_of(&away).is_empty());
}

#[test]
fn a_collection_says_what_it_lacks() {
    let mut client = Client::with(Steward::default());
    let one = |amount| Collectible { name: "Owl".into(), score: 5, amount, rarity: String::new() };
    let birds = Collection { name: "Birds".into(), items: vec![one(1), one(0)], score: 5, total_score: 10, has_prize: false };
    client.happens(Collections { collections: vec![birds], score: CollectorScore::default() });
    assert_eq!(client.logged(), ["Birds lacks 1"]);
}
