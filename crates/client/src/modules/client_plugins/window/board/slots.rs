use plugins::ui::{Change, Kind, SlotLook, SlotTouch, Touch};
use render::Quad;
use ui::layout::Node;
use ui::skin::State;

use super::super::names::Name;
use super::super::slot::SLOT;
use super::{Board, Outcome};
use crate::host::Ctx;
use crate::modules::client_plugins::desk::carried_by;

const PULL: i32 = 4;
const EDGE: u8 = 0x6B;
const ACTIVE_EDGE: u32 = 0xFF52_B6E2;
const TARGET_EDGE: u32 = 0xFF6E_D65C;
const GROUND: u8 = 0x26;
const ACTIVE_GROUND: u32 = 0xFF20_4252;
const HOVERED: u8 = 0x4A;
const PRESSED: u8 = 0x1C;
const CELL: u32 = 0xFFCA_CACA;
const ACTIVE_CELL: u32 = 0xFFA9_DCF2;
const TARGET_CELL: u32 = 0xFFB4_E8A6;
const HOVERED_CELL: u32 = 0xFFE4_E4E4;
const PRESSED_CELL: u32 = 0xFFB4_B4B4;
const OPAQUE: u32 = 0xFF00_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lifted {
    id: u32,
    from: (i32, i32),
    is_pulled: bool,
}

fn carries_something(ctx: &Ctx) -> bool {
    ctx.state.placing.is_some() && ctx.state.placing != ctx.state.quiet_placing && carried_by(ctx.state).is_some()
}

impl Board {
    fn slot(&self, id: u32) -> Option<&SlotLook> {
        let widget = self.find(id).filter(|widget| widget.is_enabled)?;
        if let Kind::Slot(look) = &widget.kind { Some(look) } else { None }
    }

    fn slot_at(&self, path: Option<&[String]>) -> Option<u32> {
        let Name::Widget(id) = Name::touched(path?)? else { return None };
        self.slot(id).map(|_| id)
    }

    fn dropped(&mut self, ctx: &mut Ctx, id: u32) -> Option<Outcome> {
        if !carries_something(ctx) {
            return None;
        }
        let carried = carried_by(ctx.state)?;
        ctx.state.placing = None;
        ctx.state.builders_club.insert = None;
        Some(Outcome::Touched(Touch { id, change: Change::Slot(SlotTouch::Dropped(carried)) }))
    }

    pub fn press_slot(&mut self, ctx: &Ctx, path: Option<&[String]>, at: (i32, i32)) {
        let id = self.slot_at(path).filter(|&id| !carries_something(ctx) && self.slot(id).is_some_and(|look| look.picture.is_some()));
        self.lifted = id.map(|id| Lifted { id, from: at, is_pulled: false });
    }

    pub fn click_slot(&mut self, ctx: &mut Ctx, id: u32) -> Option<Outcome> {
        if self.lifted.is_some_and(|lifted| lifted.is_pulled) {
            return None;
        }
        self.dropped(ctx, id).or(Some(Outcome::Touched(Touch { id, change: Change::Slot(SlotTouch::Clicked) })))
    }

    pub fn right_click_slot(&self, path: Option<&[String]>) -> Option<Outcome> {
        self.slot_at(path).map(|id| Outcome::Touched(Touch { id, change: Change::Slot(SlotTouch::ClickedRight) }))
    }

    pub fn hover_slot(&mut self, ctx: &Ctx, path: Option<&[String]>, (x, y): (i32, i32)) {
        if let Some(lifted) = &mut self.lifted {
            lifted.is_pulled |= (x - lifted.from.0).abs().max((y - lifted.from.1).abs()) > PULL;
        }
        self.over_field = path.and_then(Name::touched).and_then(|name| match name {
            Name::Widget(id) | Name::Field(id) => Some(id),
            _ => None,
        });
        let is_carrying = self.lifted.is_some_and(|lifted| lifted.is_pulled) || carries_something(ctx);
        self.target = self.slot_at(path).filter(|_| is_carrying);
    }

    pub fn pull_out(&mut self) -> Option<Outcome> {
        let lifted = self.lifted.take_if(|lifted| lifted.is_pulled)?;
        self.is_pulled_out = true;
        Some(Outcome::Touched(Touch { id: lifted.id, change: Change::Slot(SlotTouch::PulledOut) }))
    }

    pub fn drops_in_the_room(&mut self, ctx: &Ctx, (x, y): (f32, f32)) -> bool {
        std::mem::take(&mut self.is_pulled_out) && ctx.state.placing.is_some() && !ctx.state.over_ui(x, y)
    }

    pub fn release_slot(&mut self, ctx: &mut Ctx, path: Option<&[String]>) -> Option<Outcome> {
        let lifted = self.lifted.take().filter(|lifted| lifted.is_pulled);
        self.target = None;
        let id = self.slot_at(path)?;
        let Some(lifted) = lifted else { return self.dropped(ctx, id) };
        let from = self.slot(lifted.id).filter(|_| lifted.id != id)?.number;
        Some(Outcome::Touched(Touch { id, change: Change::Slot(SlotTouch::Moved(from)) }))
    }

    pub fn paint_slots(&self, root: &mut Node) {
        let coat = self.coat();
        let toned = |grey: u8| OPAQUE | coat.tone(grey).number();
        super::visit(&self.widgets, &mut |widget| {
            let Kind::Slot(look) = &widget.kind else { return };
            let Some(node) = root.find_mut(&Name::Widget(widget.id).to_string()) else { return };
            if let Some(cell) = node.children.first_mut().filter(|first| &*first.kind == "border") {
                cell.color = Some(match node.state {
                    _ if self.target == Some(widget.id) => TARGET_CELL,
                    State::Hovering => HOVERED_CELL,
                    State::Pressed => PRESSED_CELL,
                    _ if look.is_active => ACTIVE_CELL,
                    _ => CELL,
                });
                return;
            }
            let edge = match () {
                () if self.target == Some(widget.id) => TARGET_EDGE,
                () if look.is_active => ACTIVE_EDGE,
                () => toned(EDGE),
            };
            let ground = match node.state {
                State::Hovering => toned(HOVERED),
                State::Pressed => toned(PRESSED),
                _ if look.is_active => ACTIVE_GROUND,
                _ => toned(GROUND),
            };
            for (part, color) in node.children.iter_mut().zip([edge, edge, ground]) {
                part.color = Some(color);
            }
        });
    }

    pub fn paint_quiet_fields(&self, ctx: &Ctx, root: &mut Node) {
        let focused = self.focused(ctx);
        super::visit(&self.widgets, &mut |widget| {
            let Kind::Input { .. } = &widget.kind else { return };
            if let Some(shown) = root.find_mut(&Name::Widget(widget.id).to_string()).and_then(|field| field.children.first_mut()) {
                shown.visible = [focused, self.over_field].contains(&Some(widget.id));
            }
        });
    }

    pub fn pulled(&self, (x, y): (i32, i32)) -> Vec<Quad> {
        let Some(lifted) = self.lifted.filter(|lifted| lifted.is_pulled) else { return Vec::new() };
        let name = Name::Picture(lifted.id).to_string();
        let quads = self.pictures.bitmaps().find(|(known, _)| *known == name).map(|(_, quads)| quads.to_vec()).unwrap_or_default();
        let (left, top) = ((x - SLOT / 2) as f32, (y - SLOT / 2) as f32);
        quads.into_iter().map(|quad| Quad { origin: [quad.origin[0] + left, quad.origin[1] + top], ..quad }).collect()
    }
}

#[cfg(test)]
mod tests {
    use plugins::belongings::Carried;
    use plugins::ui::{SlotPicture, Widget};

    use super::*;
    use crate::engine::Engine;
    use crate::host::{Placement, Settings};
    use crate::modules::client_plugins::NAME;

    const FULL: u32 = 20;
    const EMPTY: u32 = 21;

    fn board() -> Board {
        let slot = |id, number, picture| Widget::new(id, Kind::Slot(SlotLook { number, picture, ..SlotLook::default() }));
        let throne = Some(SlotPicture::Furni("throne".into()));
        Board { widgets: vec![slot(FULL, 1, throne), slot(EMPTY, 2, None)], ..Board::new() }
    }

    #[test]
    fn only_a_bar_paints_its_slots_with_the_colour_of_its_frame() {
        let ground = |is_bar| {
            let mut board = Board { is_bar, ..board() };
            board.widgets.push(Widget::new(30, Kind::Frame(plugins::color::Color::of(0x20_40_80))));
            let slot = Node { name: Name::Widget(EMPTY).to_string().into(), children: vec![Node::default(); 3], ..Node::default() };
            let mut root = Node { children: vec![slot], ..Node::default() };
            board.paint_slots(&mut root);
            root.children[0].children[2].color
        };
        assert_eq!((ground(false), ground(true)), (Some(0xFF26_2626), Some(0xFF14_2953)));
    }

    fn over(id: u32) -> Vec<String> {
        vec![Name::Widget(id).to_string()]
    }

    fn change(outcome: Option<Outcome>) -> Option<(u32, Change)> {
        outcome.map(|outcome| match outcome {
            Outcome::Touched(touch) | Outcome::Left(touch) | Outcome::Asked { touch, .. } => (touch.id, touch.change),
        })
    }

    #[test]
    fn a_slot_is_dragged_to_another_and_a_short_move_is_a_click() {
        let mut engine = Engine::new(Settings::default(), |_| {});
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: NAME };
        let mut board = board();
        board.press_slot(&ctx, Some(&over(FULL)), (10, 10));
        board.hover_slot(&ctx, Some(&over(FULL)), (12, 11));
        assert_eq!(change(board.click_slot(&mut ctx, FULL)), Some((FULL, Change::Slot(SlotTouch::Clicked))));
        assert_eq!(board.release_slot(&mut ctx, Some(&over(FULL))), None);
        board.press_slot(&ctx, Some(&over(FULL)), (10, 10));
        board.hover_slot(&ctx, Some(&over(EMPTY)), (60, 10));
        assert_eq!((board.target, board.click_slot(&mut ctx, FULL)), (Some(EMPTY), None));
        assert_eq!(change(board.release_slot(&mut ctx, Some(&over(EMPTY)))), Some((EMPTY, Change::Slot(SlotTouch::Moved(1)))));
        board.press_slot(&ctx, Some(&over(EMPTY)), (60, 10));
        assert_eq!(board.lifted, None, "there is nothing in it");
    }

    #[test]
    fn a_slot_that_is_dragged_out_is_left_in_the_room_where_the_button_is_released() {
        let mut engine = Engine::new(Settings::default(), |_| {});
        let ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: NAME };
        let mut board = board();
        board.press_slot(&ctx, Some(&over(FULL)), (10, 10));
        assert_eq!(board.pull_out(), None, "it has not moved");
        board.hover_slot(&ctx, None, (10, 90));
        assert_eq!(change(board.pull_out()), Some((FULL, Change::Slot(SlotTouch::PulledOut))));
        assert_eq!(board.pull_out(), None);
        ctx.state.placing = Some(Placement::Bot(7));
        assert!(board.drops_in_the_room(&ctx, (10.0, 90.0)));
        assert!(!board.drops_in_the_room(&ctx, (10.0, 90.0)), "only once");
    }

    #[test]
    fn a_slot_of_a_popup_is_dragged_out_and_is_not_clicked() {
        let mut engine = Engine::new(Settings::default(), |_| {});
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: NAME };
        let Board { widgets, .. } = board();
        let mut board = Board { widgets: vec![Widget::new(30, Kind::Popup(widgets))], ..Board::new() };
        board.press_slot(&ctx, Some(&over(FULL)), (10, 10));
        board.hover_slot(&ctx, None, (60, 10));
        assert_eq!(board.click_slot(&mut ctx, FULL), None, "it was dragged");
        assert_eq!(change(board.pull_out()), Some((FULL, Change::Slot(SlotTouch::PulledOut))));
    }

    #[test]
    fn what_the_player_carries_is_left_on_a_slot_but_not_what_the_plugin_took() {
        let mut engine = Engine::new(Settings::default(), |_| {});
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: NAME };
        let mut board = board();
        ctx.state.placing = Some(Placement::Bot(7));
        assert_eq!(
            change(board.release_slot(&mut ctx, Some(&over(EMPTY)))),
            Some((EMPTY, Change::Slot(SlotTouch::Dropped(Carried::Bot(7)))))
        );
        assert_eq!(ctx.state.placing, None);
        (ctx.state.placing, ctx.state.quiet_placing) = (Some(Placement::Bot(7)), Some(Placement::Bot(7)));
        assert_eq!(change(board.click_slot(&mut ctx, FULL)), Some((FULL, Change::Slot(SlotTouch::Clicked))));
        assert_eq!(change(board.right_click_slot(Some(&over(FULL)))), Some((FULL, Change::Slot(SlotTouch::ClickedRight))));
    }
}
