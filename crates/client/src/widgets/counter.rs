use ui::layout::Node;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::text::TextCache;

const COUNTER: &str = "unseen_counter";
const TEXT: &str = "count";

pub fn set(icon: &mut Node, count: i32, template: &Node, margin: i32) {
    let width = icon.rect.w;
    if !icon.children.iter().any(|c| &*c.name == COUNTER) {
        let mut counter = template.clone();
        counter.name = COUNTER.into();
        counter.rect.x = width - counter.rect.w - margin;
        counter.rect.y = margin;
        icon.children.push(counter);
    }
    let Some(counter) = icon.children.iter_mut().find(|c| &*c.name == COUNTER) else { return };
    counter.visible = count != 0;
    if let Some(text) = counter.find_mut(TEXT) {
        text.caption = if count < 0 { " ".to_string() } else { count.to_string() };
    }
}

pub fn pin(icon: &mut Node, count: i32, ui: &UiContent, text: &mut TextCache, right: i32) {
    let template = &ui.unseen_counter.root;
    let mut holder = Node { rect: icon.rect, ..Node::default() };
    set(&mut holder, count, template, right);
    let mut window = Window::new(holder);
    crate::windows::autosize(&mut window, ui, text);
    fit(&mut window.root, template, right);
    icon.children.retain(|child| &*child.name != COUNTER);
    icon.children.extend(window.root.children.pop().map(|mut counter| {
        counter.rect.y = 0;
        counter
    }));
}

pub fn fit(root: &mut Node, template: &Node, margin: i32) {
    if let Some(text) = template.find(TEXT) {
        fit_children(root, template.rect.w - text.rect.x - text.rect.w, margin);
    }
}

fn fit_children(node: &mut Node, padding: i32, margin: i32) {
    let width = node.rect.w;
    for child in &mut node.children {
        if &*child.name == COUNTER {
            if let Some(text) = child.find(TEXT) {
                child.rect.w = text.rect.x + text.rect.w + padding;
                child.rect.x = width - child.rect.w - margin;
            }
        } else {
            fit_children(child, padding, margin);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn template() -> Node {
        let text = Node { name: TEXT.into(), rect: Rect::new(4, 0, 21, 16), ..Node::default() };
        Node { rect: Rect::new(3, 0, 29, 18), children: vec![text], ..Node::default() }
    }

    #[test]
    fn counters_hug_their_number_and_keep_the_right_edge() {
        let template = template();
        let mut icon = Node { rect: Rect::new(0, 0, 60, 48), ..Node::default() };
        set(&mut icon, 3, &template, 5);
        set(&mut icon, 4, &template, 5);
        assert_eq!(icon.children.len(), 1);
        icon.find_mut(TEXT).unwrap().rect.w = 9;
        fit(&mut icon, &template, 5);
        let counter = icon.find(COUNTER).unwrap();
        assert_eq!((counter.rect.x, counter.rect.y, counter.rect.w), (60 - 17 - 5, 5, 17));
        assert_eq!(counter.find(TEXT).unwrap().caption, "4");
        set(&mut icon, 0, &template, 5);
        assert!(!icon.find(COUNTER).unwrap().visible);
    }
}
