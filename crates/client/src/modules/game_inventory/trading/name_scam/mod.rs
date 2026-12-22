mod detector;

use avatar::compose::{Composer, Portrait, Scale};
use proto::messages::{GetExtendedProfile, UnitKind};
use render::Quad;
use ui::skin::State as Look;

use super::model::Party;
use crate::content::localization::fill;
use crate::host::{Ctx, Event, Frame, State};
use crate::imaging::likeness::{Cut, Likeness};
use crate::windows::text_height;
use crate::windows::view_panel::{Layer, Panel, has, is_close};

const VIEW: &str = "inventory_trading_name_scam_warning";
const CLOSE: &str = "close_button";
const HEADER_CLOSE: &str = "header_button_close";
const PROFILE: &str = "open_profile_button";
const COUNTDOWN: &str = "close_countdown_text";
const AVATAR: &str = "trader_avatar";
const LIST: &str = "content_list";
const ROOM_MATCHES: (&str, &str) = ("room_matches_section", "room_matches_text");
const FRIEND_MATCHES: (&str, &str) = ("friend_matches_section", "friend_matches_text");
const LOCK_SECONDS: i32 = 6;
const SECTION_PADDING: i32 = 6;
const SOUTH_EAST: u8 = 2;

struct Trader {
    id: i32,
    figure: String,
}

struct Warning {
    panel: Panel,
    trader: Trader,
    unlocks_at: f64,
    seconds: Option<i32>,
}

pub struct NameScam {
    open: Option<Warning>,
    face: Likeness,
}

impl Default for NameScam {
    fn default() -> Self {
        let portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: true };
        Self { open: None, face: Likeness::new(portrait, Cut::Whole) }
    }
}

fn text(ctx: &Ctx, key: &str) -> String {
    ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_default()
}

fn section(panel: &mut Panel, (section, label): (&str, &str), names: &[String]) {
    panel.show(section, !names.is_empty());
    panel.caption(label, names.join("\n"));
}

impl NameScam {
    pub fn check(&mut self, ctx: &mut Ctx, own: &Party, other: &Party) {
        self.open = None;
        let users = ctx.state.units.map.values().filter(|unit| unit.info.kind == UnitKind::User);
        let others = users.filter(|unit| unit.info.web_id != own.id && unit.info.web_id != other.id);
        let in_room = detector::similar(&other.name, others.map(|unit| unit.info.name.as_str()));
        let in_friends = detector::similar(&other.name, ctx.state.friends.values().map(|friend| friend.name.as_str()));
        if in_room.is_empty() && in_friends.is_empty() {
            return;
        }
        let trader = ctx.state.units.map.values().find(|unit| unit.info.web_id == other.id && unit.info.kind == UnitKind::User);
        let figure = trader.map(|unit| unit.info.figure.clone()).unwrap_or_default();
        let Some(mut panel) = Panel::open(ctx, VIEW, Layer::Window) else { return };
        panel.caption("warning_text", fill(&text(ctx, "inventory.trading.namescam.warning"), "trader_name", &other.name));
        panel.caption("trader_name_text", other.name.clone());
        section(&mut panel, ROOM_MATCHES, &in_room);
        section(&mut panel, FRIEND_MATCHES, &in_friends);
        for name in [CLOSE, HEADER_CLOSE] {
            panel.window.enable(name, false);
        }
        let unlocks_at = ctx.time() + f64::from(LOCK_SECONDS);
        self.open = Some(Warning { panel: panel.centred(), trader: Trader { id: other.id, figure }, unlocks_at, seconds: None });
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    pub fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(warning) = self.open.as_mut() else { return };
        let Some(path) = warning.panel.clicked(&ctx.state.ui, event) else { return };
        if has(&path, PROFILE) {
            ctx.post(&GetExtendedProfile { user_id: warning.trader.id, open: true });
        } else if (is_close(&path) || has(&path, CLOSE)) && ctx.time() >= warning.unlocks_at {
            self.open = None;
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, composer: &mut Composer) {
        let left = |unlocks_at: f64, now: f64| (unlocks_at - now).ceil().max(0.0) as i32;
        let Some(warning) = self.open.as_mut() else { return };
        let seconds = left(warning.unlocks_at, ctx.time());
        if warning.seconds.replace(seconds) != Some(seconds) {
            let locked = seconds > 0;
            warning.panel.show(COUNTDOWN, locked);
            if locked {
                let countdown = text(ctx, "inventory.trading.namescam.close_countdown");
                warning.panel.caption(COUNTDOWN, fill(&countdown, "seconds", &seconds.to_string()));
            }
            for name in [CLOSE, HEADER_CLOSE] {
                if let Some(button) = warning.panel.window.node_mut(name) {
                    button.state = if locked { Look::Disabled } else { Look::Default };
                }
            }
            warning.panel.settle(ctx.state);
            arrange(&mut warning.panel, ctx.state);
        }
        self.face.show(composer, ctx.state, &warning.trader.figure);
        let slots: [(&str, &[Quad]); 1] = [(AVATAR, self.face.quads())];
        warning.panel.draw(ctx, frame, &slots);
    }
}

fn arrange(panel: &mut Panel, state: &mut State) {
    let Some(boot) = state.boot.clone() else { return };
    let mut fit = |panel: &mut Panel, label: &str| {
        let Some(node) = panel.window.node_mut(label) else { return 0 };
        node.rect.h = text_height(&boot.content.ui, &mut state.text, node) + SECTION_PADDING;
        node.rect.y + node.rect.h
    };
    fit(panel, "warning_text");
    for (section, label) in [ROOM_MATCHES, FRIEND_MATCHES] {
        let bottom = fit(panel, label);
        if let Some(node) = panel.window.node_mut(section) {
            node.rect.h = bottom + SECTION_PADDING;
        }
    }
    panel.window.arrange();
    let Some(list) = panel.window.node_mut(LIST) else { return };
    let (height, growth) = (list.extent, list.extent - list.rect.h);
    let (width, outer) = (panel.window.root.rect.w, panel.window.root.rect.h);
    panel.window.root.resize(width, outer + growth);
    if let Some(list) = panel.window.node_mut(LIST) {
        list.rect.h = height;
    }
    panel.window.arrange();
}
