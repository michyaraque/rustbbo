mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{TALENT_HELPER, TalentLevelUp, TalentProduct};
use proto::wire::Reader;
use ui::layout::Node;

use crate::content::localization::fill;
use crate::host::{Client, Ctx, Event, Frame};
use crate::session::talents;
use crate::widgets::badge;
use crate::windows::view_panel::{Layer, Panel, has, is_close};

const VIEW: &str = "level_up";
const REWARDS: &str = "reward_list";
const VIP_DAYS: &str = "catalog.vip.item.header.days";

#[derive(Default)]
pub struct LevelUp {
    panel: Option<Panel>,
    track: String,
}

impl ModuleDef<Client> for LevelUp {
    const MANIFEST: Manifest = Manifest::new("game_talent_level_up")
        .views(views::VIEWS)
        .describe("Window with the rewards of a new talent level")
        .deps(&["game_talent"])
        .autoload(41)
        .packets(&["TalentLevelUp"])
        .layer(98);
}

struct Templates {
    plus: Node,
    product: Node,
    vip: Node,
    perk: Node,
}

impl Templates {
    fn take(list: &mut Node) -> Option<Self> {
        Some(Self {
            plus: list.take("plus_template")?,
            product: list.take("reward_product_template")?,
            vip: list.take("reward_vip_template")?,
            perk: list.take("reward_perk_template")?,
        })
    }

    fn perk(&self, code: &str, name: String) -> Node {
        let mut node = self.perk.clone();
        if let Some(picture) = node.find_mut("perk_image") {
            badge::show(picture, code);
        }
        if let Some(label) = node.find_mut("perk_name") {
            label.caption = name;
        }
        node
    }

    fn product(&self, product: &TalentProduct, days: impl FnOnce(i32) -> String) -> Node {
        if product.vip_days == 0 {
            let mut node = self.product.clone();
            node.vars.insert("asset_uri".into(), product_picture(&product.code).into());
            return node;
        }
        let mut node = self.vip.clone();
        if let Some(label) = node.find_mut("vip_length") {
            label.caption = days(product.vip_days);
        }
        node
    }
}

fn product_picture(code: &str) -> String {
    format!("${{image.library.url}}talent/reward_product_{}.png", code.to_lowercase().replace(' ', "_"))
}

fn joined(rewards: Vec<Node>, plus: &Node) -> Vec<Node> {
    let mut items = Vec::with_capacity(rewards.len() * 2);
    for reward in rewards {
        if !items.is_empty() {
            items.push(plus.clone());
        }
        items.push(reward);
    }
    items
}

impl LevelUp {
    fn open(&mut self, ctx: &mut Ctx, up: &TalentLevelUp) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        let Some(mut panel) = Panel::open(ctx, VIEW, Layer::Window).map(Panel::centred) else { return };
        badge::build(&mut panel.window.root);
        let (track, level) = (&up.track, up.level);
        panel.image("level_decoration", format!("${{image.library.url}}talent/{track}_levelup_{level}.png"));
        panel.caption("level_up_message", text(&format!("talent.track.{track}.levelup.message")));
        panel.caption("level_title", text(&format!("talent.track.{track}.level.{level}.title")));
        panel.caption("level_description", text(&format!("talent.track.{track}.level.{level}.description")));
        let Some(list) = panel.window.node_mut(REWARDS) else { return };
        let Some(templates) = Templates::take(list) else { return };
        let perks = up.rewards.perks.iter().map(|perk| templates.perk(perk, text(&format!("perk.{perk}.name"))));
        let days = |days: i32| fill(&text(VIP_DAYS), "num_days", &days.to_string());
        let products = up.rewards.products.iter().map(|product| templates.product(product, days));
        list.children = joined(perks.chain(products).collect(), &templates.plus);
        if list.children.is_empty() {
            panel.show("level_rewards", false);
        }
        self.track.clone_from(track);
        self.panel = Some(panel);
    }
}

impl Module<Client> for LevelUp {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, r: &mut Reader) {
        let Ok(up) = TalentLevelUp::parse(r) else { return };
        let starts_as_citizen = up.level == 1 && up.track == TALENT_HELPER && talents::citizenship_enabled(ctx.state);
        if talents::enabled(ctx.state) && !starts_as_citizen {
            self.open(ctx, &up);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(path) = self.panel.as_mut().and_then(|panel| panel.clicked(&ctx.state.ui, event)) else { return };
        let checks = has(&path, "talent_button");
        if checks || is_close(&path) || has(&path, "close_button") {
            self.panel = None;
        }
        if checks {
            talents::open_track(ctx, &self.track, "levelup");
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(panel) = self.panel.as_mut() {
            panel.draw(ctx, frame, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewards_are_joined_by_a_plus() {
        let node = |name: &str| Node { name: name.into(), ..Node::default() };
        let items = joined(vec![node("a"), node("b"), node("c")], &node("+"));
        assert_eq!(items.iter().map(|item| &*item.name).collect::<Vec<_>>(), ["a", "+", "b", "+", "c"]);
        assert!(joined(Vec::new(), &node("+")).is_empty());
    }

    #[test]
    fn product_pictures_are_named_after_their_code() {
        assert_eq!(product_picture("Test Lamp"), "${image.library.url}talent/reward_product_test_lamp.png");
    }
}
