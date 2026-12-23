use std::io::BufRead;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use platform::task;

pub struct Terminal(Receiver<String>);

pub enum Written {
    Nothing,
    Line(String),
    Gone,
}

impl Terminal {
    pub fn open() -> Self {
        let (sender, lines) = channel();
        task::spawn("terminal", async move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    return;
                }
            }
        });
        Self(lines)
    }

    pub fn next(&self) -> Written {
        match self.0.try_recv() {
            Ok(line) => Written::Line(line),
            Err(TryRecvError::Empty) => Written::Nothing,
            Err(TryRecvError::Disconnected) => Written::Gone,
        }
    }
}
