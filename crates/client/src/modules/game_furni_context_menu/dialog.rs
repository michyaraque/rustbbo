use ui::layout::Node;
use ui::window::Window;

pub const AVATAR_PREVIEW: &str = "avatar_preview";
const CONTENT: &str = "_CONTENT";
const TITLE_KEY: &str = "useproduct.widget.title.bind_clothing";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Save,
    Close,
}

pub struct ClothingDialog {
    pub window: Window,
    pub furni_id: i32,
    pub furni_class: String,
    pub figure: String,
    pub drag: Option<(i32, i32)>,
}

pub struct Texts<'a> {
    pub title: &'a str,
    pub product: &'a str,
}

pub const fn title_key() -> &'static str {
    TITLE_KEY
}

pub fn window(frame: &Node, controller: &Node, texts: Texts, screen: (i32, i32)) -> Window {
    let mut root = frame.clone();
    root.set_caption(&texts.title.replace("%name%", texts.product));
    let mut content = controller.clone();
    if let Some(preview) = content.find_mut(AVATAR_PREVIEW) {
        preview.kind = "bitmap".into();
    }
    for node in ["description", "info"] {
        if let Some(n) = content.find_mut(node) {
            n.caption = n.caption.replace("%productName%", texts.product);
        }
    }
    if let Some(holder) = root.find_tag_mut(CONTENT) {
        holder.children.push(content);
    }
    let mut window = Window::new(root);
    window.arrange();
    let rect = window.root.rect;
    window.origin = ((screen.0 - rect.w) / 2 - rect.x, (screen.1 - rect.h) / 2 - rect.y);
    window
}

pub fn classify(path: &[String]) -> Option<Answer> {
    path.iter().find_map(|p| match p.as_str() {
        "save_button" => Some(Answer::Save),
        "header_button_close" | "cancel_text" | "ok_button" => Some(Answer::Close),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_map_to_answers() {
        let path = |n: &str| vec!["frame".to_string(), n.to_string()];
        assert_eq!(classify(&path("save_button")), Some(Answer::Save));
        assert_eq!(classify(&path("cancel_text")), Some(Answer::Close));
        assert_eq!(classify(&path("header_button_close")), Some(Answer::Close));
        assert_eq!(classify(&path("description")), None);
    }

    #[test]
    fn the_product_name_fills_the_title_and_the_text() {
        let mut controller = Node::default();
        controller.children.push(Node { name: "description".into(), caption: "Wear %productName%?".into(), ..Node::default() });
        let mut frame = Node::default();
        frame.children.push(Node { tags: vec![CONTENT.into()], ..Node::default() });
        let window = window(&frame, &controller, Texts { title: "Bind %name%", product: "Cap" }, (100, 100));
        assert_eq!(window.root.find("description").map(|n| n.caption.as_str()), Some("Wear Cap?"));
    }
}
