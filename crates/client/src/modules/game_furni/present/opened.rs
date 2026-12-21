use assets::gamedata::Variables;
use ui::layout::Node;
use ui::window::Window;

use super::card::{set_asset, set_return_gift, set_title};
use super::contents::Contents;
use super::sender::Sender;
use crate::content::localization::fill;

pub const GIFT_IMAGE: &str = "gift_image";
pub const GIFT_IMAGE_SIZE: (i32, i32) = (81, 80);
const RETURN_BUTTON: &str = "give_gift_button";
const BACKGROUND: &str = "image_bg";
const BACKGROUND_ASSET: &str = "gift_icon_background";

fn centre_return_button(root: &mut Node) {
    if let Some(button) = root.find(RETURN_BUTTON).map(|node| node.rect) {
        root.resize_child(RETURN_BUTTON, button.w, button.h);
    }
}

pub fn build(layout: &Node, texts: &Variables, sender: &Sender, contents: &Contents) -> Window {
    let mut root = layout.clone();
    set_title(&mut root, texts, sender);
    set_asset(&mut root, BACKGROUND, BACKGROUND_ASSET);
    set_return_gift(&mut root, texts, sender);
    centre_return_button(&mut root);
    let message = if contents.is_club() {
        contents.name.clone()
    } else {
        let key = if contents.space { "widget.furni.present.spaces.message_opened" } else { "widget.furni.present.message_opened" };
        fill(&texts.get(key).unwrap_or_default(), "product", &contents.name)
    };
    let mut window = Window::new(root);
    window.caption("gift_message", message);
    let known = sender.name.is_some();
    window.show("give_gift_button", known);
    window.show("give_container", known);
    window.show("separator", !known);
    show_choices(&mut window, contents);
    window
}

pub fn show_choices(window: &mut Window, contents: &Contents) {
    let choices = contents.choices();
    window.show("keep_in_room_button", choices.keep_in_room);
    window.show("place_in_room_button", choices.place_in_room);
    window.show("put_in_inventory_button", choices.put_in_inventory);
    window.show("close_button", choices.close);
}
