use plugins::prelude::*;
use plugins::testing::Client;

const PERIOD: Duration = Duration::from_secs(5);

#[plugin]
struct Greeter {
    #[skip]
    timer: Timer,
}

#[actions]
impl Greeter {
    #[command("greet")]
    fn greet(&mut self) {
        self.timer.automate(PERIOD, |_: &mut Self| Chat.say("Welcome"));
    }

    #[command("repeat")]
    fn repeat(&mut self) {
        self.timer.every(PERIOD, |_: &mut Self| Chat.say("Welcome"));
    }

    #[command("chain")]
    fn chain(&mut self) {
        Clock.after(PERIOD, Self::chained);
    }

    #[command("ring")]
    fn ring(&mut self) {
        self.timer.every(PERIOD, |_: &mut Self| Sound::CuckooClock.play());
    }

    #[command("pause")]
    fn pause(&mut self) {
        self.timer.pause();
        self.timer.go_on();
    }

    fn chained(&mut self) {
        Chat.say("Welcome");
        Clock.after(PERIOD, Self::chained);
    }
}

fn times(client: &Client<Greeter>, start: &str) -> usize {
    client.done().iter().filter(|done| done.starts_with(start)).count()
}

#[test]
fn an_automated_timer_acts_each_time_also_after_a_pause() {
    let mut client = Client::with(Greeter::default());
    client.command("greet");
    client.wait(PERIOD * 2);
    assert_eq!(times(&client, "Chat.say"), 2);
    client.command("pause");
    client.wait(PERIOD * 2);
    assert_eq!(times(&client, "Chat.say"), 4);
}

#[test]
#[should_panic(expected = "timer.automate")]
fn a_timer_that_repeats_does_not_speak() {
    let mut client = Client::with(Greeter::default());
    client.command("repeat");
    client.wait(PERIOD);
}

#[test]
fn something_that_is_done_once_later_needs_nothing() {
    let mut client = Client::with(Greeter::default());
    client.command("chain");
    client.wait(PERIOD);
    assert_eq!(times(&client, "Chat.say"), 1);
}

#[test]
#[should_panic(expected = "timer.automate")]
fn a_timer_that_begins_the_next_one_repeats_too() {
    let mut client = Client::with(Greeter::default());
    client.command("chain");
    client.wait(PERIOD * 2);
}

#[test]
fn what_only_the_player_notices_is_repeated_freely() {
    let mut client = Client::with(Greeter::default());
    client.command("ring");
    client.wait(PERIOD * 3);
    assert_eq!(times(&client, "Sounds.play"), 3);
}
