use ui::layout::Node;

use super::config::parse_int;
use crate::session::club::CENTER_LINK;
use super::kit::{Action, Kit, position_after_and_stretch};

const UNPORTED: [&str; 19] = [
    "promotedroombutton",
    "gotoroombutton",
    "requestbadgebutton",
    "requestbadgebuttonsecond",
    "requestbadgebuttonthird",
    "requestbadgebuttonfourth",
    "requestbadgebuttonfifth",
    "credithabbletbutton",
    "communitygoaltimer",
    "customtimer",
    "gotohomeroombutton",
    "gotocompetitionroombutton",
    "rewardbadge",
    "image",
    "submitcompetitionroom",
    "concurrentusersmeter",
    "concurrentusersinfo",
    "dailyquest",
    "communitygoalscore",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Caption,
    Subcaption,
    Bodytext,
    Title,
    Spacing,
    CatalogButton,
    Link,
    InternalLinkButton,
    BuyVipButton,
}

impl Kind {
    fn of(name: &str) -> Option<Self> {
        Some(match name {
            "caption" => Self::Caption,
            "subcaption" => Self::Subcaption,
            "bodytext" => Self::Bodytext,
            "title" => Self::Title,
            "spacing" => Self::Spacing,
            "catalogbutton" => Self::CatalogButton,
            "link" => Self::Link,
            "internallinkbutton" => Self::InternalLinkButton,
            "buyvipbutton" => Self::BuyVipButton,
            _ => return None,
        })
    }
}

pub struct Element {
    pub node: Node,
    pub floating: bool,
}

pub enum Outcome {
    Built(Box<Element>),
    Unported(String),
    Stop,
}

fn arg<'a>(params: &[&'a str], index: usize) -> &'a str {
    params.get(index).copied().unwrap_or_default()
}

fn caption_of(kit: &Kit, key: &str) -> String {
    kit.localize(key)
}

fn text(kit: &mut Kit, mut node: Node, params: &[&str]) -> Node {
    node.caption = caption_of(kit, arg(params, 1));
    if params.len() > 2 {
        let width = parse_int(params[2]).unwrap_or(0);
        node.resize(width, node.rect.h);
    }
    if params.len() > 3 && params[3] == "true" {
        node.vars.insert("border".into(), "true".into());
    }
    kit.autosize(node)
}

fn title(kit: &mut Kit, params: &[&str], wide: bool, pane: i32) -> Element {
    let mut node = kit.layouts().title.root.clone();
    let always_floating = params.len() > 2 && params[2] == "true";
    if let Some(title) = node.find_mut("title_txt") {
        title.caption = caption_of(kit, arg(params, 1));
    }
    let mut node = kit.autosize(node);
    position_after_and_stretch(&mut node, "title_txt", "hdr_line");
    let floating = wide || always_floating;
    if floating {
        node.resize(pane, node.rect.h);
    }
    Element { node, floating }
}

fn button(kit: &mut Kit, params: &[&str], action: Option<Action>) -> Node {
    let mut node = kit.layouts().button.root.clone();
    node.set_caption(&caption_of(kit, arg(params, 1)));
    if let Some(action) = action {
        node.name = kit.actions.register(action);
    }
    kit.autosize(node)
}

fn link(kit: &mut Kit, params: &[&str]) -> Node {
    let mut node = kit.layouts().link.root.clone();
    if let Some(label) = node.find_mut("link_txt") {
        label.caption = caption_of(kit, arg(params, 1));
    }
    node.name = kit.actions.register(Action::WebLink(arg(params, 2).to_string()));
    kit.autosize(node)
}

pub fn build(kit: &mut Kit, entry: &str, wide: bool, pane: i32) -> Outcome {
    let params: Vec<&str> = entry.split(',').collect();
    let name = arg(&params, 0);
    let Some(kind) = Kind::of(name) else {
        return if UNPORTED.contains(&name) { Outcome::Unported(name.to_string()) } else { Outcome::Stop };
    };
    let listed = |node: Node| Outcome::Built(Box::new(Element { node, floating: false }));
    match kind {
        Kind::Caption => listed(text(kit, kit.layouts().caption.root.clone(), &params)),
        Kind::Subcaption => listed(text(kit, kit.layouts().subcaption.root.clone(), &params)),
        Kind::Bodytext => listed(text(kit, kit.layouts().bodytext.root.clone(), &params)),
        Kind::Title => Outcome::Built(Box::new(title(kit, &params, wide, pane))),
        Kind::Spacing => {
            let mut node = kit.layouts().spacing.root.clone();
            if params.len() > 1 {
                node.resize(node.rect.w, parse_int(params[1]).unwrap_or(0));
            }
            listed(node)
        }
        Kind::CatalogButton => {
            let page = arg(&params, 2).to_string();
            listed(button(kit, &params, Some(Action::Catalog(page))))
        }
        Kind::InternalLinkButton => {
            let target = arg(&params, 2);
            let action = (!target.is_empty()).then(|| Action::ClientLink(target.to_string()));
            listed(button(kit, &params, action))
        }
        Kind::BuyVipButton => listed(button(kit, &params, Some(Action::ClientLink(CENTER_LINK.into())))),
        Kind::Link => listed(link(kit, &params)),
    }
}
