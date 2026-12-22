use assets::gamedata::Variables;
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

use super::sender::{Sender, Trust};
use crate::content::localization::fill;

pub const AVATAR_IMAGE: &str = "avatar_image";
const AVATAR_CONTAINER: &str = "avatar_image_container";
const AVATAR_REGION: &str = "avatar_image_region";
const STAFF_IMAGE: &str = "staff_image";
const GIFT_CARD: &str = "gift_card";
const GIFT_CARD_VARIABLE: &str = "catalog.gift_wrapping_new.gift_card";
const STAFF_CARD: &str = "catalogue_giftcard_staff";
const INCOGNITO: &str = "gift_incognito";
const INCOGNITO_SIZE: (i32, i32) = (37, 48);
const ALERT_ICON: &str = "catalogue_icon_alert_s";
const ALERT_RECT: Rect = Rect { x: 22, y: 12, w: 26, h: 26 };
const UNTRUSTED_COLOR: u32 = 0xB1_004C;
const UNTRUSTED_NAME: &str = "not trusted gift sender";
const TRUSTED_DIVISOR: f64 = 1.5;
const UNTRUSTED_DIVISOR: f64 = 2.0;
const ASSET: &str = "asset_uri";
const LIST_LEFT: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Owner,
    Visitor,
    Stored,
}

pub struct Card<'a> {
    pub sender: &'a Sender,
    pub message: &'a str,
    pub access: Access,
}

fn text(texts: &Variables, key: &str) -> String {
    texts.get(key).unwrap_or_default()
}

pub fn set_asset(root: &mut Node, name: &str, asset: &str) {
    if let Some(node) = root.find_mut(name) {
        node.vars.insert(ASSET.into(), asset.into());
    }
}

pub fn set_title(root: &mut Node, texts: &Variables, sender: &Sender) {
    if let Some(name) = &sender.name {
        root.set_caption(&fill(&text(texts, "widget.furni.present.window.title_from"), "name", name));
    }
}

pub fn set_return_gift(root: &mut Node, texts: &Variables, sender: &Sender) {
    if let (Some(name), Some(button)) = (&sender.name, root.find_mut("give_gift_button")) {
        button.set_caption(&fill(&text(texts, "widget.furni.present.give_gift"), "name", name));
    }
}

pub fn place_avatar(window: &mut Window, sender: &Sender, (w, h): (i32, i32)) {
    let Some(container) = window.root.find(AVATAR_CONTAINER).map(|n| n.rect) else { return };
    let divisor = if sender.trust == Trust::Trusted { TRUSTED_DIVISOR } else { UNTRUSTED_DIVISOR };
    let y = f64::from(container.h) / divisor - f64::from(h) / 2.0;
    if let Some(image) = window.node_mut(AVATAR_IMAGE) {
        image.rect = Rect::new((container.w - w) / 2, y as i32, w, h);
    }
}

fn show_unknown_sender(window: &mut Window, sender: &Sender) {
    if sender.trust == Trust::Untrusted {
        set_asset(&mut window.root, AVATAR_IMAGE, INCOGNITO);
        place_avatar(window, sender, INCOGNITO_SIZE);
        return;
    }
    let Some(container) = window.root.find(AVATAR_CONTAINER).map(|n| n.rect.h) else { return };
    let avatar = window.root.find(AVATAR_IMAGE).map_or(0, |n| n.rect.h);
    if let Some(staff) = window.node_mut(STAFF_IMAGE) {
        staff.rect.y = (container - avatar) / 2;
    }
}

fn warn_about_sender(root: &mut Node, texts: &Variables) {
    if let Some(border) = root.find_mut("warning_foreground_border") {
        border.color = Some(UNTRUSTED_COLOR);
    }
    set_asset(root, "warning_icon", ALERT_ICON);
    if let Some(icon) = root.find_mut("warning_icon") {
        icon.rect = ALERT_RECT;
    }
    if let Some(warning) = root.find_mut("warning_text") {
        warning.caption = fill(&text(texts, "gift.untrusted.banner.text"), "name", UNTRUSTED_NAME);
    }
}

pub fn build(layout: &Node, texts: &Variables, variables: &Variables, card: &Card) -> Window {
    let mut root = layout.clone();
    let sender = card.sender;
    set_title(&mut root, texts, sender);
    if sender.trust == Trust::Trusted {
        set_asset(&mut root, GIFT_CARD, STAFF_CARD);
    } else {
        if let Some(name) = variables.get(GIFT_CARD_VARIABLE).filter(|name| !name.is_empty()) {
            set_asset(&mut root, GIFT_CARD, &format!("${{image.library.url}}Giftcards/{name}.png"));
        }
        warn_about_sender(&mut root, texts);
        root.take(STAFF_IMAGE);
    }
    if let Some(message) = root.find_mut("message_text") {
        card.message.clone_into(&mut message.caption);
    }
    set_return_gift(&mut root, texts, sender);
    if let Some(list) = root.find_mut("element_list") {
        list.rect.x = LIST_LEFT;
    }
    let mut window = Window::new(root);
    match &sender.name {
        Some(name) => window.caption("message_from", fill(&text(texts, "widget.furni.present.message_from"), "name", name)),
        None => {
            window.show("message_from", false);
            window.enable(AVATAR_REGION, false);
            show_unknown_sender(&mut window, sender);
        }
    }
    window.show("give_gift_button", card.access != Access::Visitor && sender.name.is_some());
    window.show("open_gift_button", card.access == Access::Owner);
    window
}
