use ui::layout::Node;

const ERROR_BACKGROUND: u32 = 0xF18F9B;
const POPUP_PREFIX: &str = "error_popup_";
const TEXT: &str = "error_text";
const BORDER: &str = "border";
const ARROW: &str = "popup_arrow_down";
const ARROW_ASSET: &str = "popup_arrow_down_png";
const TEXT_PAD: i32 = 5;
const POPUP_PAD: i32 = 15;
const OVERLAP: i32 = 3;

fn parent_of<'a>(node: &'a mut Node, name: &str) -> Option<&'a mut Node> {
    if node.children.iter().any(|c| &*c.name == name) {
        return Some(node);
    }
    node.children.iter_mut().find_map(|c| parent_of(c, name))
}

fn popup_name(input: &str) -> String {
    format!("{POPUP_PREFIX}{input}")
}

pub type Originals = Vec<(&'static str, Option<u32>)>;

pub fn display(root: &mut Node, template: &Node, field: &'static str, message: String, text_width: i32, original: &mut Originals) {
    let Some(parent) = parent_of(root, field) else { return };
    let Some(input) = parent.children.iter_mut().find(|c| &*c.name == field) else { return };
    if !original.iter().any(|(f, _)| *f == field) {
        original.push((field, input.color));
    }
    input.color = Some(ERROR_BACKGROUND);
    input.background = true;
    let at = input.rect;
    let name = popup_name(field);
    if !parent.children.iter().any(|c| *c.name == *name) {
        let mut popup = template.clone();
        popup.name = name.clone().into();
        if let Some(arrow) = popup.find_mut(ARROW) {
            arrow.vars.insert("asset_uri".into(), ARROW_ASSET.into());
        }
        parent.children.push(popup);
    }
    let Some(popup) = parent.children.iter_mut().find(|c| *c.name == *name) else { return };
    let text_w = text_width + TEXT_PAD;
    let width = text_w + POPUP_PAD;
    if let Some(text) = popup.find_mut(TEXT) {
        text.caption = message;
        text.rect.w = text_w;
    }
    if let Some(border) = popup.find_mut(BORDER) {
        border.rect.w = width;
    }
    popup.rect.w = width;
    if let Some(arrow) = popup.find_mut(ARROW) {
        arrow.rect.x = width / 2 - arrow.rect.w / 2;
    }
    popup.rect.x = at.x + (at.w - width) / 2;
    popup.rect.y = at.y - popup.rect.h + OVERLAP;
    popup.visible = true;
}

pub fn restore_background(root: &mut Node, original: &Originals, field: &str) {
    if let (Some((_, color)), Some(input)) = (original.iter().find(|(f, _)| *f == field), root.find_mut(field)) {
        input.color = *color;
    }
}

pub fn clear(root: &mut Node, original: &mut Originals) {
    for (field, color) in original.drain(..) {
        if let Some(input) = root.find_mut(field) {
            input.color = color;
        }
        if let Some(popup) = root.find_mut(&popup_name(field)) {
            popup.visible = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    #[test]
    fn errors_colour_the_field_and_centre_a_popup_above_it() {
        let input = Node {
            kind: "input".into(),
            name: "room_name".into(),
            rect: Rect::new(0, 14, 300, 20),
            color: Some(0xFBFBF9),
            ..Node::default()
        };
        let mut root = Node { children: vec![Node { name: "tab".into(), children: vec![input], ..Node::default() }], ..Node::default() };
        let text = Node { name: TEXT.into(), ..Node::default() };
        let template = Node { rect: Rect::new(0, 0, 184, 33), children: vec![text], ..Node::default() };
        let mut original = Vec::new();
        display(&mut root, &template, "room_name", "Bad".into(), 40, &mut original);
        let popup = root.find("error_popup_room_name").unwrap();
        assert_eq!((popup.rect.x, popup.rect.y, popup.rect.w), (120, -16, 60));
        assert_eq!(root.find("room_name").unwrap().color, Some(ERROR_BACKGROUND));
        clear(&mut root, &mut original);
        assert_eq!(root.find("room_name").unwrap().color, Some(0xFBFBF9));
        assert!(!root.find("error_popup_room_name").unwrap().visible);
    }
}
