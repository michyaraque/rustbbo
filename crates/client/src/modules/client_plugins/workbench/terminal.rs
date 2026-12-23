use std::io::BufRead;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use platform::task;

/// What somebody writes in the terminal that opened the client.
pub struct Terminal(Receiver<String>);

pub enum Written {
    Nothing,
    Line(String),
    /// The terminal is gone, and the client goes with it.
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
