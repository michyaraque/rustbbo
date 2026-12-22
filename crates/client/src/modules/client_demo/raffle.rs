use proto::messages::{LtdRaffleResult, RaffleOutcome};

use super::room::Sink;

const WAIT_TICKS: u32 = 8;

#[derive(Clone, Default)]
pub struct DemoRaffle {
    waiting: Option<u32>,
    class_name: String,
    drawn: u32,
}

impl DemoRaffle {
    pub fn enter(&mut self, out: &mut impl Sink, class_name: &str) -> Result<(), String> {
        self.class_name = class_name.to_owned();
        self.waiting = Some(WAIT_TICKS);
        out.send("LtdRaffleEntered", |w| {
            w.str(class_name);
        })
    }

    pub fn tick(&mut self, out: &mut impl Sink) -> Result<(), String> {
        self.waiting = self.waiting.map(|ticks| ticks.saturating_sub(1));
        if self.waiting.take_if(|ticks| *ticks == 0).is_none() {
            return Ok(());
        }
        self.drawn += 1;
        let outcome = if self.drawn % 2 == 1 { RaffleOutcome::Won } else { RaffleOutcome::Lost };
        let result = LtdRaffleResult { class_name: self.class_name.clone(), outcome };
        out.send("LtdRaffleResult", |w| result.write(w))
    }
}
