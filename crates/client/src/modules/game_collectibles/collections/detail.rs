use proto::messages::{CollectibleItem, NftCollection};
use ui::layout::Node;

use super::super::cells::{Cells, Face, Mark, Palette};
use super::super::nodes;
use super::super::stage::{Slots, Stage, text, text_with, with_catalogue};
use super::super::treasure;
use super::{PrizeKind, name, progress};
use crate::collectibles::names::{item_name, product_type};
use crate::collectibles::preview::{ProductPreview, icon};
use crate::content::dates;
use crate::host::{Ctx, State};
use crate::windows::view_panel::{friendly, has};

pub const CLAIM_BUTTON: &str = "claim_button";
const PREVIEW_SLOT: &str = "collection_preview";
const GRID: &str = "itemgrid_collection";
const CELL: &str = "collected:";
const NAME_BAR: &str = "product_name_container";
const INFO: &str = "product_info_container";
const INFO_LIST: &str = "product_info_list";
const PRIZE: &str = "bonus_or_reward_container";
const PRIZE_HEADER: &str = "completion_header_container";
const SCORE: &str = "collection_progress_container";
const ITEM_SCORE: &str = "product_progress_container";
const BAR: &str = "progress_bar";
const BAR_TOP: &str = "progress_bar_top";
const BAR_BOTTOM: &str = "progress_bar_bottom";
const BAR_TEXT: &str = "progress_bar_text";
const BAR_SPACE: &str = "progress_padded_bar";
const ACTIVE_BAR: (u32, u32) = (0x00_91_0A, 0x03_7C_00);
const EXPIRED_BAR: (u32, u32) = (0xFF_2D_2D, 0xB0_00_00);
const HEADER_HEIGHT: (i32, i32) = (38, 60);
const BAR_INTERVAL: f64 = 1.0;
const NEVER: i64 = -1;
const FRIENDLY_THRESHOLD: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Collection,
    Prize(PrizeKind),
    Item,
}

pub struct Detail {
    pub cells: Cells,
    entry: Node,
    preview: ProductPreview,
    shown: Shown,
    elapsed: f64,
    expired: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Window {
    Always,
    Closed,
    Open { left: f64, share: f64 },
}

fn claim_window(released: i64, snapshot: i64, now: i64) -> Window {
    if released == NEVER || snapshot == NEVER {
        return Window::Always;
    }
    if now >= snapshot {
        return Window::Closed;
    }
    let (left, whole) = ((snapshot - now) as f64, (snapshot - released) as f64);
    let share = if whole <= 0.0 { 1.0 } else { (left / whole).clamp(0.0, 1.0) };
    Window::Open { left: left / 1000.0, share }
}

fn offered_prize(collection: &NftCollection) -> Option<(PrizeKind, bool)> {
    let waiting = |kind: PrizeKind| kind.of(collection).is_some_and(|prize| !prize.claimed());
    match () {
        () if collection.bonus_claimable() => Some((PrizeKind::Bonus, true)),
        () if collection.reward_claimable() => Some((PrizeKind::Reward, true)),
        () if waiting(PrizeKind::Bonus) => Some((PrizeKind::Bonus, false)),
        () if waiting(PrizeKind::Reward) => Some((PrizeKind::Reward, false)),
        () => None,
    }
}

fn face(item: &CollectibleItem) -> Face {
    let owned = item.amount > 0;
    Face {
        product: icon(item),
        caption: format!("x{}", item.amount),
        palette: if owned { Palette::Owned } else { Palette::Missing },
        mark: Mark::Counted { owned },
    }
}

fn paint_bar(root: &mut Node, (top, bottom): (u32, u32), share: f64) {
    let width = (f64::from(nodes::width(root, BAR_SPACE)) * share) as i32;
    for (part, color) in [(BAR_TOP, top), (BAR_BOTTOM, bottom)] {
        nodes::colorize(root, part, color);
        nodes::set_width(root, part, width);
    }
}

impl Detail {
    pub fn new(root: &mut Node) -> Option<Self> {
        let entries = root.find_mut(INFO_LIST)?;
        let entry = (!entries.children.is_empty()).then(|| entries.children.remove(0))?;
        let cells = Cells::new(root, GRID, CELL)?;
        ProductPreview::prepare(root, PREVIEW_SLOT);
        let preview = ProductPreview::new(PREVIEW_SLOT);
        Some(Self { cells, entry, preview, shown: Shown::Collection, elapsed: 0.0, expired: false })
    }

    pub fn offered(&self) -> Option<PrizeKind> {
        match self.shown {
            Shown::Prize(kind) => Some(kind),
            Shown::Collection | Shown::Item => None,
        }
    }

    pub fn close(&mut self, root: &mut Node) {
        self.preview.clear(root);
        self.cells.fill(Vec::new());
        self.shown = Shown::Collection;
    }

    pub fn open(&mut self, ctx: &mut Ctx, stage: &mut Stage, collection: &NftCollection) {
        let (collected, total) = (collection.collected(), collection.items.len());
        let title = name(ctx.state, collection);
        stage.change(|root| {
            nodes::caption(root, "collection_name", title);
            if let Some(header) = root.find_mut("progress_header_container") {
                nodes::caption(header, "progress_text", format!("{collected}/{total}"));
                nodes::colorize(header, "progress_color", progress::color(collected, total));
            }
            if let Some(grid) = root.find_mut(GRID).and_then(|grid| grid.find_tag_mut("_ITEMGRID")) {
                grid.scroll = 0;
            }
        });
        self.cells.fill(collection.items.iter().map(face).collect());
        self.expired = false;
        self.show_collection(ctx, stage, collection);
    }

    pub fn claim_finished(&mut self, ctx: &mut Ctx, stage: &mut Stage, collection: &NftCollection) {
        if self.offered().is_some() {
            self.show_collection(ctx, stage, collection);
        }
    }

    fn show_collection(&mut self, ctx: &mut Ctx, stage: &mut Stage, collection: &NftCollection) {
        let complete = collection.collected() == collection.items.len();
        let offer = offered_prize(collection);
        let prize = offer.and_then(|(kind, claimable)| Some((kind, claimable, kind.of(collection)?)));
        self.shown = prize.map_or(Shown::Collection, |(kind, ..)| Shown::Prize(kind));
        let gamedata = ctx.state.boot.as_ref().map(|boot| &boot.gamedata);
        let prize_name = prize.zip(gamedata).map(|((_, _, prize), gamedata)| item_name(gamedata, &prize.item)).unwrap_or_default();
        stage.change(|root| {
            nodes::show(root, PRIZE, prize.is_some());
            nodes::show(root, SCORE, true);
            for part in [NAME_BAR, ITEM_SCORE, INFO] {
                nodes::show(root, part, false);
            }
            if let Some((kind, claimable, prize)) = prize {
                let timed = kind == PrizeKind::Bonus;
                nodes::caption(root, "reward_furni_name", prize_name);
                nodes::show(root, BAR, timed);
                set_header(root, timed);
                nodes::show(root, CLAIM_BUTTON, claimable);
                nodes::enable(root, CLAIM_BUTTON, !prize.claiming);
            }
        });
        let score = format!("<font color=\"#00FF12\">{}</font>", collection.score);
        let goal = collection.total_score.to_string();
        let boost = format!("<font color=\"#FFC800\">{}</font>", collection.boost_score);
        let score = text_with(ctx.state, "collectibles.preview.score", &[("progress", &score), ("goal", &goal)]);
        let reward = if complete { "collectibles.preview.reward_collected" } else { "collectibles.preview.reward" };
        let reward = text_with(ctx.state, reward, &[("amount", &boost)]);
        stage.html(ctx.state, "preview_score_text", "collection_score", &score);
        stage.html(ctx.state, "preview_reward_text", "collection_reward", &reward);
        self.update_bar(ctx.state, stage, collection);
        let preview = &mut self.preview;
        let found = stage.with(|root| match prize {
            Some((_, _, prize)) => preview.show(root, ctx.state, &prize.item),
            None => {
                preview.show_placeholder(root);
                None
            }
        });
        treasure::report(ctx, found.flatten());
    }

    pub fn select(&mut self, ctx: &mut Ctx, stage: &mut Stage, collection: &NftCollection, index: usize) {
        let Self { cells, preview, entry, .. } = self;
        let again = cells.selected() == Some(index);
        stage.with(|root| cells.select(root, (!again).then_some(index)));
        let (Some(item), Some(boot)) = (collection.items.get(index).filter(|_| !again), ctx.state.boot.clone()) else {
            return self.show_collection(ctx, stage, collection);
        };
        self.shown = Shown::Item;
        let title = item_name(&boot.gamedata, item);
        let entries = [
            ("collectibles.item.type", product_type(&boot.gamedata, item.product_type)),
            ("collectibles.item.rarity", item.rarity.clone()),
            ("collectibles.item.xp", item.score.to_string()),
        ];
        let entries: Vec<Node> = entries
            .into_iter()
            .map(|(key, value)| {
                let mut entry = entry.clone();
                nodes::caption(&mut entry, "product_info_key", text(ctx.state, key));
                nodes::caption(&mut entry, "product_info_value", value);
                entry
            })
            .collect();
        stage.change(|root| {
            for part in [PRIZE, SCORE] {
                nodes::show(root, part, false);
            }
            for part in [NAME_BAR, ITEM_SCORE] {
                nodes::show(root, part, true);
            }
            nodes::caption(root, "preview_furni_name", title);
            if let Some(list) = root.find_mut(INFO_LIST) {
                list.children = entries;
            }
        });
        let key = if item.amount > 0 { "collectibles.preview.product.complete" } else { "collectibles.preview.product.incomplete" };
        let amount = format!("<font color=\"#FFC800\">{}</font>", item.score);
        let score = text_with(ctx.state, key, &[("amount", &amount)]);
        stage.html(ctx.state, "procuct_score_text", "collection_item_score", &score);
        let found = stage.with(|root| preview.show(root, ctx.state, item));
        treasure::report(ctx, found.flatten());
    }

    fn update_bar(&mut self, state: &State, stage: &mut Stage, collection: &NftCollection) {
        self.elapsed = 0.0;
        if self.shown != Shown::Prize(PrizeKind::Bonus) {
            return;
        }
        let window = claim_window(collection.released_ms, collection.snapshot_ms, platform::clock::unix_millis());
        self.expired = window == Window::Closed;
        let caption = match window {
            Window::Always => String::new(),
            Window::Closed => {
                let key = "collectibles.preview.bonus_claim_ended";
                let date = dates::day(collection.snapshot_ms);
                let known = state.boot.as_ref().is_some_and(|boot| boot.gamedata.texts.get(key).is_some());
                if known { text_with(state, key, &[("date", &date)]) } else { format!("Bonus item claim period ended - {date}") }
            }
            Window::Open { left, .. } => {
                format!("{}: {}", text(state, "collectibles.preview.time_left"), friendly(state, left, "", FRIENDLY_THRESHOLD))
            }
        };
        stage.change(|root| {
            nodes::show(root, BAR, window != Window::Always);
            set_header(root, window != Window::Always);
            nodes::caption(root, BAR_TEXT, caption);
            match window {
                Window::Always => {}
                Window::Closed => paint_bar(root, EXPIRED_BAR, 1.0),
                Window::Open { share, .. } => paint_bar(root, ACTIVE_BAR, share),
            }
        });
    }

    pub fn hover(&mut self, root: &mut Node, path: &[String]) {
        self.cells.hover(root, self.cells.index_of(path));
        nodes::show(root, INFO, has(path, NAME_BAR));
    }

    pub fn draw(&mut self, ctx: &mut Ctx, stage: &mut Stage, collection: Option<&NftCollection>, elapsed: f64) {
        self.elapsed += elapsed;
        if let Some(collection) = collection {
            let now = platform::clock::unix_millis();
            let closing = !self.expired && claim_window(collection.released_ms, collection.snapshot_ms, now) == Window::Closed;
            if self.elapsed >= BAR_INTERVAL || (closing && self.shown == Shown::Prize(PrizeKind::Bonus)) {
                self.update_bar(ctx.state, stage, collection);
            }
        }
        let cells = &mut self.cells;
        let rebuilt = with_catalogue(ctx.state, |catalogue| stage.with(|root| cells.refresh(root, catalogue)));
        if rebuilt.flatten() == Some(true) {
            stage.panel.resettle();
        }
        self.cells.draw(ctx.state);
        self.preview.draw(ctx.state, ctx.time() * 1000.0);
    }

    pub fn slots<'a>(&'a self, slots: &mut Slots<'a>) {
        slots.push((self.preview.slot(), self.preview.quads()));
        slots.extend(self.cells.bitmaps());
    }
}

fn set_header(root: &mut Node, timed: bool) {
    if let Some(header) = root.find_mut(PRIZE_HEADER) {
        header.rect.h = if timed { HEADER_HEIGHT.1 } else { HEADER_HEIGHT.0 };
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{ItemClaim, Prize};

    use super::*;

    fn prize(claimed: i32, status: i16) -> Prize {
        Prize { claim: ItemClaim { claimed, limit: 1, status, ..ItemClaim::default() }, ..Prize::default() }
    }

    #[test]
    fn what_can_be_claimed_is_offered_before_what_is_missing() {
        let offer = |bonus, reward| offered_prize(&NftCollection { bonus, reward, ..NftCollection::default() });
        assert_eq!(offer(Some(prize(0, 1)), Some(prize(0, 0))), Some((PrizeKind::Reward, true)));
        assert_eq!(offer(Some(prize(0, 1)), Some(prize(0, 1))), Some((PrizeKind::Bonus, false)));
        assert_eq!(offer(Some(prize(1, 0)), Some(prize(0, 1))), Some((PrizeKind::Reward, false)));
        assert_eq!(offer(Some(prize(1, 0)), None), None);
    }

    #[test]
    fn the_claim_window_shrinks_until_the_snapshot() {
        assert_eq!(claim_window(NEVER, 100, 0), Window::Always);
        assert_eq!(claim_window(0, 4000, 1000), Window::Open { left: 3.0, share: 0.75 });
        assert_eq!(claim_window(0, 4000, 4000), Window::Closed);
    }
}
