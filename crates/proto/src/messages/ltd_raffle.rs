use crate::wire::{Reader, WireResult, Writer};

const WON: i8 = 0;
const LOST: i8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaffleOutcome {
    Won,
    Lost,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LtdRaffleResult {
    pub class_name: String,
    pub outcome: RaffleOutcome,
}

impl LtdRaffleResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let class_name = r.string()?;
        let outcome = if r.byte()? == WON { RaffleOutcome::Won } else { RaffleOutcome::Lost };
        Ok(Self { class_name, outcome })
    }

    pub fn write(&self, w: &mut Writer) {
        let code = match self.outcome {
            RaffleOutcome::Won => WON,
            RaffleOutcome::Lost => LOST,
        };
        w.str(&self.class_name).byte(code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_first_code_wins_the_raffle() {
        let outcome = |code: i8| {
            let mut data = Vec::new();
            let mut w = Writer::begin(&mut data, 0);
            w.str("ltd_lamp").byte(code);
            w.finish();
            LtdRaffleResult::parse(&mut Reader::new(&data[6..])).unwrap().outcome
        };
        assert_eq!([0, 1, 2, 3].map(outcome), [RaffleOutcome::Won, RaffleOutcome::Lost, RaffleOutcome::Lost, RaffleOutcome::Lost]);
    }
}
