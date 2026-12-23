#![deny(warnings)]
#![expect(dead_code)]
use plugins::prelude::*;

#[plugin]
struct Case {
    #[default(3)]
    count: u32,
    #[default(-1)]
    below: i32,
    #[default("text")]
    text: String,
    #[default(Key::F6)]
    key: Key,
    #[default(vec![1, 2])]
    list: Vec<u8>,
    #[skip]
    #[default(std::time::Duration::from_secs(1))]
    wait: Duration,
}

#[saved]
struct Kept {
    #[default(Sound::Credits)]
    sound: Sound,
    name: String,
    #[skip]
    is_new: bool,
}

#[actions]
impl Case {
    /// Goes.
    #[command("go", if self.count > 0)]
    #[key(Key::F6, if self.count > 0)]
    fn go(&mut self) {
        self.count = 0;
    }

    #[overlay(if self.count > 0)]
    fn over(&mut self, over: &mut Overlay) {
        over.tile((1, 1)).text(&*self.text);
    }

    /// Forgets a furni.
    #[menu(Menu::Furni, "Forget", if furni.state > 0)]
    fn forget(&mut self, furni: Furni) {}

    /// Writes to somebody.
    #[command("write")]
    #[menu(Menu::User, "Write", if self.count > 0)]
    fn write(&mut self, _: User, text: Option<String>) {
        drop(text);
    }

    #[panel(Panel::User, "Go")]
    fn panel(&mut self, ui: &mut Ui, user: User) {
        ui.text(user.name);
    }
}

fn main() {}
