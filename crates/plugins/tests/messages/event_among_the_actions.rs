use plugins::prelude::*;

#[plugin]
struct Listener {
    heard: u32,
}

#[actions]
impl Listener {
    #[command("listen")]
    fn listen(&mut self) {
        self.heard = 0;
    }

    fn chat(&mut self, line: &mut Line) { //~ `chat` is an event: move it to `#[events] impl Events for Listener { … }`
        self.heard += u32::from(line.is_mine);
    }
}

fn main() {}
