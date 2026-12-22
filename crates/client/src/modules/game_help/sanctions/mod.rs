mod texts;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GetMySanctionStatus, Sanction, parse_sanctions};
use proto::wire::Reader;
use ui::layout::Node;

use super::panel::{Layer, Panel, has, is_close};
use crate::engine::browser;
use crate::host::{Client, Ctx, Event, Frame};
use crate::session::notification::HelpRequest;
use crate::windows::text_height;

const VIEW: &str = "sanction_info";
const LIST: &str = "main_contents_list";
const DIVIDER: &str = "divider";
const ITEMLIST: &str = "_ITEMLIST";
const FAQ_URL: &str = "cfh.faq.url";
const TEXT_PADDING: i32 = 10;
const LOGIN_REMINDER: &str = "show.sanction.info.on.login";
const LOGIN_REMINDER_ODDS: u64 = 5;

#[derive(Default)]
pub struct Sanctions {
    panel: Option<Panel>,
}

impl ModuleDef<Client> for Sanctions {
    const MANIFEST: Manifest = Manifest::new("game_help_sanctions")
        .views(views::VIEWS)
        .describe("Information about the own sanctions")
        .deps(&["game_help"])
        .autoload(40)
        .packets(&["MySanctionStatus"])
        .layer(97);
}

fn reminds_on_login(ctx: &Ctx) -> bool {
    let enabled = ctx.state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(LOGIN_REMINDER));
    enabled && ahash::RandomState::new().hash_one(LOGIN_REMINDER).is_multiple_of(LOGIN_REMINDER_ODDS)
}

fn spaced(index: usize, count: usize, text: &str) -> String {
    let before = if index > 0 { "\n" } else { "" };
    let after = match (index > 0, index + 1 < count) {
        (true, true) => "\n\n",
        (false, false) => "",
        _ => "\n",
    };
    format!("{before}{text}{after}")
}

impl Sanctions {
    fn open(&mut self, ctx: &mut Ctx, sanctions: &[Sanction]) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(mut panel) = Panel::open(ctx, VIEW, Layer::Window).map(Panel::centred) else { return };
        let list = panel.window.node_mut(LIST).and_then(|list| list.find_tag_mut(ITEMLIST));
        let Some(list) = list else { return };
        let mut templates = std::mem::take(&mut list.children);
        let divider = templates.iter().position(|node| *node.name == *DIVIDER).map(|at| templates.remove(at));
        let Some(template) = templates.into_iter().next() else { return };
        let texts = &boot.gamedata.texts;
        let descriptions = texts::describe(sanctions, |key| texts.get(key).unwrap_or_else(|| key.to_owned()));
        let mut block = |text: String| {
            let mut node = Node { caption: text, ..template.clone() };
            node.vars.remove("auto_size");
            node.rect.h = text_height(&boot.content.ui, &mut ctx.state.text, &node) + TEXT_PADDING;
            node
        };
        if descriptions.is_empty() {
            list.children.push(block(texts.get(texts::NOTHING).unwrap_or_else(|| texts::NOTHING.to_owned())));
        }
        for (index, text) in descriptions.iter().enumerate() {
            if index > 0 {
                list.children.extend(divider.clone());
            }
            list.children.push(block(spaced(index, descriptions.len(), text)));
        }
        self.panel = Some(panel);
    }
}

impl Module<Client> for Sanctions {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, r: &mut Reader) {
        if let Ok(sanctions) = parse_sanctions(r) {
            self.open(ctx, &sanctions);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let asked = match event {
            Event::Help(HelpRequest::Sanctions) => true,
            Event::Authenticated { .. } => reminds_on_login(ctx),
            _ => false,
        };
        if asked {
            return ctx.post(&GetMySanctionStatus);
        }
        let Some(path) = self.panel.as_mut().and_then(|panel| panel.clicked(&ctx.state.ui, event)) else { return };
        if has(&path, "faq_link") {
            let url = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(FAQ_URL)).unwrap_or_default();
            if url.starts_with("http") {
                browser::open(&url);
            }
        } else if is_close(&path) || has(&path, "ok_button") {
            self.panel = None;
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
    fn blocks_are_spaced_around_their_dividers() {
        assert_eq!(spaced(0, 1, "a"), "a");
        assert_eq!([0, 1, 2].map(|index| spaced(index, 3, "a")), ["a\n", "\na\n\n", "\na\n"]);
    }
}
