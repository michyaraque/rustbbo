use super::Outgoing;
use super::users::empty_message;
use crate::wire::{Reader, WireResult, Writer};

const DISABLED: i32 = 2;
const TIMEOUT: i32 = 3;
const FINISHED_OK: i32 = 1;
const FINISHED_FAIL: i32 = 2;

empty_message!(GetRecyclerPrizes, GetRecyclerStatus);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecycleItems(pub Vec<i32>);

impl Outgoing for RecycleItems {
    const NAME: &'static str = "RecycleItems";
    fn write(&self, w: &mut Writer) {
        w.int(self.0.len() as i32);
        for id in &self.0 {
            w.int(*id);
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RecyclerMode {
    Enabled,
    #[default]
    Disabled,
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecyclerStatus {
    pub mode: RecyclerMode,
    pub timeout_seconds: i32,
}

impl RecyclerStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let mode = match r.int()? {
            DISABLED => RecyclerMode::Disabled,
            TIMEOUT => RecyclerMode::Timeout,
            _ => RecyclerMode::Enabled,
        };
        Ok(Self { mode, timeout_seconds: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecyclerOutcome {
    Done,
    Failed,
    Other(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecyclerFinished {
    pub outcome: RecyclerOutcome,
    pub prize_id: i32,
}

impl RecyclerFinished {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let outcome = match r.int()? {
            FINISHED_OK => RecyclerOutcome::Done,
            FINISHED_FAIL => RecyclerOutcome::Failed,
            other => RecyclerOutcome::Other(other),
        };
        Ok(Self { outcome, prize_id: r.int()? })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrizeProduct {
    pub kind: String,
    pub type_id: i32,
}

impl PrizeProduct {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { kind: r.string()?, type_id: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecyclerPrizeContent {
    Single(PrizeProduct),
    Deal(Vec<PrizeProduct>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecyclerPrize {
    pub product_code: String,
    pub content: RecyclerPrizeContent,
}

impl RecyclerPrize {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let (product_code, count) = (r.string()?, r.int()?);
        let content = if count > 1 {
            RecyclerPrizeContent::Deal((0..count).map(|_| PrizeProduct::parse(r)).collect::<WireResult<_>>()?)
        } else {
            RecyclerPrizeContent::Single(PrizeProduct::parse(r)?)
        };
        Ok(Self { product_code, content })
    }

    fn write(&self, w: &mut Writer) {
        w.str(&self.product_code);
        let products = match &self.content {
            RecyclerPrizeContent::Single(product) => std::slice::from_ref(product),
            RecyclerPrizeContent::Deal(products) => products,
        };
        w.int(products.len() as i32);
        for product in products {
            w.str(&product.kind).int(product.type_id);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecyclerPrizeLevel {
    pub id: i32,
    pub odds: i32,
    pub prizes: Vec<RecyclerPrize>,
}

impl RecyclerPrizeLevel {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, odds) = (r.int()?, r.int()?);
        let mut prizes = (0..r.int()?.max(0)).map(|_| RecyclerPrize::parse(r)).collect::<WireResult<Vec<_>>>()?;
        prizes.sort_by_cached_key(|prize| prize.product_code.to_lowercase());
        Ok(Self { id, odds, prizes })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.id).int(self.odds).int(self.prizes.len() as i32);
        for prize in &self.prizes {
            prize.write(w);
        }
    }
}

pub fn parse_recycler_prizes(r: &mut Reader) -> WireResult<Vec<RecyclerPrizeLevel>> {
    (0..r.int()?.max(0)).map(|_| RecyclerPrizeLevel::parse(r)).collect()
}

pub fn write_recycler_prizes(w: &mut Writer, levels: &[RecyclerPrizeLevel]) {
    w.int(levels.len() as i32);
    for level in levels {
        level.write(w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    fn product(type_id: i32) -> PrizeProduct {
        PrizeProduct { kind: "s".into(), type_id }
    }

    #[test]
    fn prizes_are_sorted_by_their_code_without_minding_the_case() {
        let single = |code: &str| RecyclerPrize { product_code: code.into(), content: RecyclerPrizeContent::Single(product(4)) };
        let deal = RecyclerPrize { product_code: "Bundle".into(), content: RecyclerPrizeContent::Deal(vec![product(1), product(2)]) };
        let level = RecyclerPrizeLevel { id: 2, odds: 40, prizes: vec![single("chair"), deal.clone(), single("apple")] };
        let bytes = body(|w| write_recycler_prizes(w, &[level]));
        let levels = parse_recycler_prizes(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(levels[0].prizes, vec![single("apple"), deal, single("chair")]);
    }

    #[test]
    fn the_status_tells_a_closed_recycler_from_a_waiting_one() {
        let status = |mode| {
            let bytes = body(|w| {
                w.int(mode).int(9);
            });
            RecyclerStatus::parse(&mut Reader::new(&bytes)).unwrap().mode
        };
        assert_eq!([1, 2, 3].map(status), [RecyclerMode::Enabled, RecyclerMode::Disabled, RecyclerMode::Timeout]);
    }
}
