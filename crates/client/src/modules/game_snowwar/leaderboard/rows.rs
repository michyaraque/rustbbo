use avatar::figure::parse_figure;
use render::Quad;
use ui::layout::Node;

use crate::host::Ctx;
use crate::imaging::{group_badge, image_box};
use crate::modules::game_snowwar::slots::{Image, Slots};
use crate::modules::game_snowwar::{Board, ScoreTable};

const HIGHLIGHT: &str = "highlight";
const DIVIDER: &str = "divider";
const IMAGE: &str = "avatarImage";
const REGION: &str = "imageRegion";
const TEXTS: [&str; 3] = ["rank", "score", "name"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner {
    pub id: i32,
    pub is_group: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Shown {
    pub board: Board,
    pub own_user: i32,
    pub view_size: i32,
}

struct Badge {
    slot: String,
    code: String,
    area: (i32, i32),
    quads: Vec<Quad>,
}

#[derive(Default)]
pub struct Rows {
    pub images: Slots,
    owners: Vec<Owner>,
    badges: Vec<Badge>,
}

fn hide(node: &mut Node, name: &str) {
    if let Some(node) = node.find_mut(name) {
        node.visible = false;
    }
}

fn hide_last_divider(rows: &mut [Node]) {
    if let Some(last) = rows.last_mut() {
        hide(last, DIVIDER);
    }
}

fn keeps_divided(board: Board, is_own: bool, is_last: bool) -> bool {
    is_own && (is_last || !matches!(board, Board::Everyone | Board::Groups))
}

fn fillers(board: Board, shown: usize, view_size: i32) -> usize {
    let view_size = usize::try_from(view_size).unwrap_or(0);
    if matches!(board, Board::Friends | Board::WeeklyFriends) || view_size == 0 {
        return 0;
    }
    (shown % view_size).saturating_sub(1)
}

fn filler(template: &Node) -> Node {
    let mut row = template.clone();
    for name in TEXTS {
        if let Some(text) = row.find_mut(name) {
            text.set_caption("");
        }
    }
    hide(&mut row, HIGHLIGHT);
    hide(&mut row, DIVIDER);
    row.take(REGION);
    row
}

impl Rows {
    pub fn fill(&mut self, list: &mut Node, template: &Node, table: &ScoreTable, shown: Shown) -> bool {
        let Shown { board, own_user, view_size } = shown;
        self.images.clear();
        self.badges.clear();
        self.owners.clear();
        let count = table.visible_entries().count();
        if count == 0 {
            return false;
        }
        let mut rows: Vec<Node> = Vec::with_capacity(count);
        for (index, entry) in table.visible_entries().enumerate() {
            let mut row = template.clone();
            for (name, text) in TEXTS.into_iter().zip([entry.rank.to_string(), entry.score.to_string(), entry.name.clone()]) {
                if let Some(node) = row.find_mut(name) {
                    node.set_caption(&text);
                }
            }
            if let Some(image) = row.find_mut(IMAGE) {
                let slot = format!("{IMAGE}.{index}");
                let area = (image.rect.w, image.rect.h);
                image.name = slot.as_str().into();
                if entry.is_group() {
                    self.badges.push(Badge { slot, code: entry.figure.clone(), area, quads: Vec::new() });
                } else {
                    self.images.add(slot, area, Image::Head(parse_figure(&entry.figure)));
                }
            }
            if let Some(region) = row.find_mut(REGION) {
                region.name = format!("{REGION}.{index}").into();
            }
            let is_own = entry.owner_id == if entry.is_group() { table.favourite_group } else { own_user };
            if !keeps_divided(board, is_own, index + 1 == count) {
                hide(&mut row, HIGHLIGHT);
                hide(&mut row, DIVIDER);
                hide_last_divider(&mut rows);
            }
            self.owners.push(Owner { id: entry.owner_id, is_group: entry.is_group() });
            rows.push(row);
        }
        for _ in 0..fillers(board, count, view_size) {
            hide_last_divider(&mut rows);
            rows.insert(rows.len().saturating_sub(1), filler(template));
        }
        hide_last_divider(&mut rows);
        list.children = rows;
        true
    }

    pub fn owner_at(&self, path: &[String]) -> Option<Owner> {
        let index = path.iter().find_map(|name| name.strip_prefix(REGION)?.strip_prefix('.')?.parse::<usize>().ok())?;
        self.owners.get(index).copied()
    }

    pub fn update_badges(&mut self, ctx: &mut Ctx) {
        for badge in self.badges.iter_mut().filter(|badge| badge.quads.is_empty()) {
            group_badge::ensure(ctx, &badge.code);
            if let Some(image) = group_badge::image_for(&ctx.state.assets, &ctx.state.social, &badge.code, false) {
                badge.quads.push(Quad::sprite(image, 0.0, 0.0, false));
                image_box::centre(&mut badge.quads, badge.area);
            }
        }
    }

    pub fn bitmaps(&self) -> Vec<(&str, &[Quad])> {
        let mut bitmaps = self.images.bitmaps();
        bitmaps.extend(self.badges.iter().map(|badge| (badge.slot.as_str(), badge.quads.as_slice())));
        bitmaps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_own_entry_is_highlighted_and_only_at_the_bottom_of_the_all_time_boards() {
        assert!(keeps_divided(Board::Friends, true, false));
        assert!(!keeps_divided(Board::Everyone, true, false));
        assert!(keeps_divided(Board::Groups, true, true));
        assert!(!keeps_divided(Board::WeeklyFriends, false, true));
    }

    #[test]
    fn incomplete_pages_get_one_blank_row_less_than_their_remainder() {
        assert_eq!(fillers(Board::Everyone, 3, 8), 2);
        assert_eq!(fillers(Board::Everyone, 8, 8), 0);
        assert_eq!(fillers(Board::Friends, 3, 8), 0);
    }
}
