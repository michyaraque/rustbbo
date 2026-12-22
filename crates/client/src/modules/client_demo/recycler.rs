use proto::messages::{PrizeProduct, RecyclerPrize, RecyclerPrizeContent, RecyclerPrizeLevel, write_recycler_prizes};
use proto::wire::Reader;

use super::room::Sink;
use super::stock::Stocked;

pub const HANDLED: [&str; 3] = ["GetRecyclerStatus", "GetRecyclerPrizes", "RecycleItems"];
const ENABLED: i32 = 1;
const DISABLED: i32 = 2;
const BREAK: &str = ":breakrecycler";
const FINISHED: i32 = 1;
const LEVELS: [(i32, i32, usize); 5] = [(5, 2000, 2), (4, 200, 4), (3, 40, 6), (2, 5, 12), (1, 1, 30)];

fn prizes(stock: &[Stocked]) -> Vec<RecyclerPrizeLevel> {
    let product = |index: usize| {
        let item = &stock[index % stock.len()];
        PrizeProduct { kind: if item.wall { "i" } else { "s" }.into(), type_id: item.kind.id }
    };
    let level = |(id, odds, count): (i32, i32, usize)| {
        let singles = (0..count).map(|index| RecyclerPrize {
            product_code: format!("prize_{index:02}"),
            content: RecyclerPrizeContent::Single(product(index * 3)),
        });
        let deal = RecyclerPrize { product_code: "z_deal".into(), content: RecyclerPrizeContent::Deal(vec![product(1), product(2)]) };
        RecyclerPrizeLevel { id, odds, prizes: singles.chain((id == 2).then_some(deal)).collect() }
    };
    LEVELS.map(level).into()
}

#[derive(Default)]
pub struct DemoRecycler {
    broken: bool,
}

impl DemoRecycler {
    pub fn command(&mut self, text: &str) -> bool {
        self.broken |= text == BREAK;
        text == BREAK
    }

    pub fn handle(&self, out: &mut impl Sink, stock: &[Stocked], name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "GetRecyclerStatus" => out.send("RecyclerStatus", |w| {
                w.int(if self.broken { DISABLED } else { ENABLED }).int(0);
            }),
            "GetRecyclerPrizes" => out.send("RecyclerPrizes", |w| write_recycler_prizes(w, &prizes(stock))),
            _ => {
                for _ in 0..r.int().map_err(|e| e.to_string())? {
                    let id = r.int().map_err(|e| e.to_string())?;
                    out.send("FurniListRemove", |w| {
                        w.int(id);
                    })?;
                }
                out.send("RecyclerFinished", |w| {
                    w.int(FINISHED).int(0);
                })
            }
        }
    }
}
