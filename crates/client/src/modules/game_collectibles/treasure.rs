use crate::collectibles::preview::Treasure;
use crate::host::Ctx;

pub fn report(ctx: &mut Ctx, found: Option<Treasure>) {
    if let Some(Treasure { clue, answer }) = found {
        ctx.send("ProgressTreasureHunt", |w| {
            w.str(clue).str(answer);
        });
    }
}
