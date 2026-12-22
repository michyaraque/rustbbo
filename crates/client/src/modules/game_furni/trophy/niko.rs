use assets::gamedata::Variables;
use ui::window::Window;

use crate::content::UiContent;
use crate::content::localization::fill;
use crate::engine::text::TextCache;
use crate::windows::html_texts::HtmlTexts;

const STORE_IMAGE: &str = "niko.trophy.appstore.image";
pub const STORE_LINK: &str = "niko.appstore.link.url";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Niko {
    Silver,
    Gold,
}

impl Niko {
    pub fn of_extra(extra: i32) -> Option<Self> {
        match extra {
            10 => Some(Self::Silver),
            20 => Some(Self::Gold),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Silver => "silver",
            Self::Gold => "gold",
        }
    }
}

fn image(window: &mut Window, node: &str, name: &str) {
    if let Some(node) = window.node_mut(node) {
        node.vars.insert("asset_uri".into(), format!("${{image.library.url}}niko/{name}.png").into());
    }
}

pub fn build(
    ui: &UiContent,
    texts: &Variables,
    variables: &Variables,
    cache: &mut TextCache,
    niko: Niko,
    date: &str,
) -> (Window, HtmlTexts) {
    let mut window = Window::new(ui.furni_dialogs.trophy.niko.root.clone());
    image(&mut window, "preview_image", &format!("niko_trophy_{}", niko.name()));
    if let Some(store) = variables.get(STORE_IMAGE) {
        image(&mut window, "store_image", &store);
    }
    let mut html = HtmlTexts::default();
    let description = texts.get(&format!("niko.trophy.description.{}", niko.name())).unwrap_or_default();
    let unlocked = fill(&texts.get("trophy.niko.date").unwrap_or_default(), "date", date);
    html.set(&mut window, ui, cache, "html_textbox", &description);
    html.set(&mut window, ui, cache, "date", &unlocked);
    (window, html)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_niko_trophies_have_their_own_window() {
        assert_eq!([0, 10, 20, 30].map(Niko::of_extra), [None, Some(Niko::Silver), Some(Niko::Gold), None]);
    }
}
