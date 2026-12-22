use assets::gamedata::color_index;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use proto::messages::OfferReward;
use render::Quad;
use ui::layout::Node;

use crate::content::localization::locale_time;
use crate::host::{Boot, Ctx, Event, Frame, State};
use crate::imaging::furni_image::{FurniImages, item_class};
use crate::windows::lists::items_mut;
use crate::windows::view_panel::{Layer, Panel, is_close};

const VIEW: &str = "offer_center";
const LIST: &str = "reward_list";
const DATE: &str = "reward_date";
const NAME: &str = "reward_name";
const ICON: &str = "reward_icon";
const ICON_CENTER: [f32; 2] = [40.0, 28.0];
const CLUB_ICON: &str = "icon_hc";
const FLOOR: &str = "s";
const WALL: &str = "i";
const EFFECT: &str = "e";
const CLUB: &str = "h";

struct Icon {
    slot: String,
    class: String,
    color: u16,
    quads: Vec<Quad>,
    epoch: Option<u64>,
}

pub struct Center {
    panel: Panel,
    template: Node,
    icons: Vec<Icon>,
    furni: FurniImages,
    shown: usize,
}

fn asset(reward: &OfferReward) -> Option<String> {
    match reward.content_type.as_str() {
        EFFECT => Some(format!("fx_icon_{}_png", reward.class_id)),
        CLUB => Some(CLUB_ICON.to_owned()),
        _ => None,
    }
}

fn furni_class(reward: &OfferReward, boot: &Boot) -> Option<String> {
    let wall = match reward.content_type.as_str() {
        FLOOR => false,
        WALL => true,
        _ => return None,
    };
    item_class(&boot.gamedata.furnidata, wall, reward.class_id, "")
}

impl Center {
    pub fn open(ctx: &mut Ctx, rewards: &[OfferReward]) -> Option<Self> {
        let boot = ctx.state.boot.clone()?;
        let mut panel = Panel::open(ctx, VIEW, Layer::Window)?.centred();
        let list = items_mut(&mut panel.window.root, LIST)?;
        let template = (!list.children.is_empty()).then(|| list.children.remove(0))?;
        let mut center = Self { panel, template, icons: Vec::new(), furni: FurniImages::default(), shown: 0 };
        for reward in rewards {
            center.add(reward, &boot);
        }
        Some(center)
    }

    pub fn add(&mut self, reward: &OfferReward, boot: &Boot) {
        let mut row = self.template.clone();
        if let Some(date) = row.find_mut(DATE) {
            date.caption = locale_time(Timestamp::now().as_millisecond(), &TimeZone::system());
        }
        if let Some(name) = row.find_mut(NAME) {
            name.caption.clone_from(&reward.name);
        }
        if let Some(icon) = row.find_mut(ICON) {
            if let Some(asset) = asset(reward) {
                icon.kind = "static_bitmap".into();
                icon.vars.insert("asset_uri".into(), asset.into());
            } else if let Some(class) = furni_class(reward, boot) {
                let slot = format!("{ICON}_{}", self.shown);
                icon.name = slot.as_str().into();
                self.icons.push(Icon { slot, color: color_index(&class), class, quads: Vec::new(), epoch: None });
            }
        }
        self.shown += 1;
        if let Some(list) = items_mut(&mut self.panel.window.root, LIST) {
            list.children.insert(0, row);
        }
        self.panel.resettle();
    }

    pub fn closes(&mut self, state: &State, event: &Event) -> bool {
        self.panel.clicked(&state.ui, event).is_some_and(|path| is_close(&path))
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(boot) = ctx.state.boot.as_ref() {
            let epoch = ctx.state.assets.epoch();
            for icon in self.icons.iter_mut().filter(|icon| icon.quads.is_empty() || icon.epoch != Some(epoch)) {
                icon.quads.clear();
                icon.epoch = Some(epoch);
                self.furni.icon(&mut ctx.state.assets, &boot.gamedata, &icon.class, icon.color, ICON_CENTER, &mut icon.quads);
            }
        }
        let slots: Vec<(&str, &[Quad])> = self.icons.iter().map(|icon| (icon.slot.as_str(), icon.quads.as_slice())).collect();
        self.panel.draw(ctx, frame, &slots);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_and_club_days_have_an_icon_of_their_own() {
        let reward = |kind: &str| OfferReward { content_type: kind.into(), class_id: 12, ..OfferReward::default() };
        assert_eq!(asset(&reward("e")).as_deref(), Some("fx_icon_12_png"));
        assert_eq!(asset(&reward("h")).as_deref(), Some("icon_hc"));
        assert_eq!([asset(&reward("s")), asset(&reward("b"))], [None, None]);
    }
}
