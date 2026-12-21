use proto::messages::{RewardTrack, RewardTrackPrize};
use render::Quad;
use ui::layout::Node;

use super::super::locale::Locale;
use super::super::nodes::show;
use super::bar::{MainBar, Motion};
use super::prize_layout::{Measures, PrizeLayout};
use crate::host::State;
use crate::imaging::product_icon::{Catalogue, Product, ProductIcons};
use crate::windows::{disable_section, disable_section_by};

const CONTENT: &str = "prize_content";
const POINTS: &str = "points_indicator";
const TRACK: &str = "track";
const BAR: &str = "loading_bar";
const FREE_TEMPLATE: &str = "prize_template";
const PREMIUM_TEMPLATE: &str = "prize_template_premium";
const POINT_TEMPLATE: &str = "point_indicator_template";
const PRIZE_PREFIX: &str = "prize_";
const POINT_PREFIX: &str = "points_";
const REGION: &str = "click_region";
const PRODUCT: &str = "product_icon";
const QUANTITY: &str = "quantity_container";
const QUANTITY_SHIFT: i32 = 3;
const SPACING: f64 = 15.0;
const UNREACHED_BLEND: f32 = 0.75;
pub const PREVIOUS: &str = "previous_btn";
pub const NEXT: &str = "next_btn";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Previous,
    Next,
}

pub struct PrizeTrack {
    layout: PrizeLayout,
    page: usize,
    bar: MainBar,
    free: Node,
    premium: Node,
    point: Node,
    icons: ProductIcons,
}

fn prize_name(index: usize) -> String {
    format!("{PRIZE_PREFIX}{index}")
}

pub fn prize_of(name: &str) -> Option<usize> {
    name.strip_prefix(PRIZE_PREFIX)?.parse().ok()
}

fn tool_tip(prize: &RewardTrackPrize, track: &RewardTrack) -> &'static str {
    if prize.claimed {
        "reward_track.rewards.reward_tooltip.claimed"
    } else if prize.is_locked(track) {
        "reward_track.rewards.reward_tooltip.premium"
    } else if prize.is_reached(track) {
        "reward_track.rewards.reward_tooltip.claim"
    } else {
        "reward_track.rewards.reward_tooltip.not_enough_points"
    }
}

fn refresh_prize(node: &mut Node, prize: &RewardTrackPrize, track: &RewardTrack, locale: &Locale) {
    show(node, "claimed_icon", prize.claimed);
    show(node, "locked_icon", prize.is_locked(track));
    if let Some(region) = node.find_mut(REGION) {
        region.vars.insert("tool_tip_caption".into(), locale.key(tool_tip(prize, track)).into());
    }
    disable_section_by(node, !prize.is_reached(track), UNREACHED_BLEND);
}

fn set_point_icon(node: &mut Node, reached: bool) {
    let icon = if reached { "reward_track_available_icon" } else { "reward_track_not_available_icon" };
    super::super::nodes::asset(node, "available_icon", icon);
}

fn centre(node: &mut Node, x: f64) {
    node.rect.x = (x - f64::from(node.rect.w) / 2.0).round() as i32;
}

impl PrizeTrack {
    pub fn new(root: &mut Node, track: &RewardTrack) -> Option<Self> {
        let content = root.find_mut(CONTENT)?;
        let (free, premium) = (content.take(FREE_TEMPLATE)?, content.take(PREMIUM_TEMPLATE)?);
        let measures = Measures { visible_width: content.rect.w.into(), prize_width: free.rect.w.into(), spacing: SPACING };
        let layout = PrizeLayout::new(&track.prizes, measures);
        let point = root.find_mut(POINTS)?.take(POINT_TEMPLATE)?;
        let bar = MainBar::new(root.find(TRACK)?.find(BAR)?);
        Some(Self { page: layout.page(track.points), layout, bar, free, premium, point, icons: ProductIcons::default() })
    }

    pub fn show_page(&mut self, root: &mut Node, track: &RewardTrack, catalogue: &Catalogue, now: f64) {
        let locale = Locale::new(catalogue.gamedata);
        self.icons.clear();
        let mut prizes = Vec::new();
        let mut points: Vec<i32> = Vec::new();
        for (index, prize) in track.prizes.iter().enumerate() {
            if self.layout.page(prize.required_points) != self.page {
                continue;
            }
            let mut node = self.prize_node(index, prize, catalogue);
            refresh_prize(&mut node, prize, track, &locale);
            prizes.push(node);
            if !points.contains(&prize.required_points) {
                points.push(prize.required_points);
            }
        }
        if let Some(content) = root.find_mut(CONTENT) {
            content.children = prizes;
        }
        if let Some(indicator) = root.find_mut(POINTS) {
            indicator.children = points.into_iter().map(|required| self.point_node(required, track)).collect();
        }
        if let Some(button) = root.find_mut(PREVIOUS) {
            disable_section(button, self.page == 0);
        }
        if let Some(button) = root.find_mut(NEXT) {
            disable_section(button, self.page + 1 >= self.layout.pages());
        }
        self.show_unclaimed(root, track);
        self.move_bar(root, track, Motion::Snapped, now);
    }

    fn prize_node(&mut self, index: usize, prize: &RewardTrackPrize, catalogue: &Catalogue) -> Node {
        let mut node = if prize.premium { &self.premium } else { &self.free }.clone();
        node.name = prize_name(index).into();
        centre(&mut node, self.layout.x(prize.required_points, self.page));
        let many = prize.amount > 1;
        if let Some(widget) = node.find_mut(PRODUCT) {
            if many {
                widget.rect.y -= QUANTITY_SHIFT;
            }
            let product = Product::reward(prize.product_type, &prize.reward_type, &prize.extra);
            self.icons.show(widget, &format!("prize_icon_{index}"), &product, catalogue);
        }
        if let Some(quantity) = node.find_mut(QUANTITY) {
            quantity.visible = many;
            if let Some(text) = quantity.children.first_mut() {
                text.caption = prize.amount.to_string();
            }
        }
        node
    }

    fn point_node(&self, required: i32, track: &RewardTrack) -> Node {
        let mut node = self.point.clone();
        node.name = format!("{POINT_PREFIX}{required}").into();
        centre(&mut node, self.layout.x(required, self.page));
        super::super::nodes::caption(&mut node, "points_txt", &required.to_string());
        set_point_icon(&mut node, track.points >= required);
        node
    }

    pub fn refresh(&mut self, root: &mut Node, track: &RewardTrack, locale: &Locale, motion: Motion, now: f64) {
        if let Some(content) = root.find_mut(CONTENT) {
            for node in &mut content.children {
                if let Some(prize) = prize_of(&node.name).and_then(|index| track.prizes.get(index)) {
                    refresh_prize(node, prize, track, locale);
                }
            }
        }
        if let Some(indicator) = root.find_mut(POINTS) {
            for node in &mut indicator.children {
                if let Some(required) = node.name.strip_prefix(POINT_PREFIX).and_then(|value| value.parse::<i32>().ok()) {
                    set_point_icon(node, track.points >= required);
                }
            }
        }
        self.show_unclaimed(root, track);
        self.move_bar(root, track, motion, now);
    }

    fn move_bar(&mut self, root: &mut Node, track: &RewardTrack, motion: Motion, now: f64) {
        self.bar.set_x(self.layout.x(track.points, self.page), motion, now);
        self.render_bar(root);
    }

    fn render_bar(&self, root: &mut Node) {
        if let Some(container) = root.find_mut(TRACK).and_then(|track| track.find_mut(BAR)) {
            self.bar.render(container);
        }
    }

    fn show_unclaimed(&self, root: &mut Node, track: &RewardTrack) {
        let waiting = |on_side: fn(usize, usize) -> bool| {
            track
                .prizes
                .iter()
                .filter(|prize| prize.is_claimable(track) && on_side(self.layout.page(prize.required_points), self.page))
                .count()
        };
        for (side, count) in [("previous", waiting(|page, shown| page < shown)), ("next", waiting(|page, shown| page > shown))] {
            show(root, &format!("{side}_unclaimed_indicator"), count > 0);
            super::super::nodes::caption(root, &format!("{side}_unclaimed_count"), &count.to_string());
        }
    }

    pub fn turn(&mut self, turn: Turn) -> bool {
        let page = match turn {
            Turn::Previous => self.page.checked_sub(1),
            Turn::Next => Some(self.page + 1).filter(|page| *page < self.layout.pages()),
        };
        self.page = page.unwrap_or(self.page);
        page.is_some()
    }

    pub fn advance(&mut self, root: &mut Node, now: f64) -> bool {
        let moved = self.bar.advance(now);
        if moved {
            self.render_bar(root);
        }
        moved
    }

    pub fn draw(&mut self, state: &mut State) {
        self.icons.draw(state);
    }

    pub fn bitmaps(&self) -> impl Iterator<Item = (&str, &[Quad])> {
        self.icons.bitmaps()
    }
}
