use ahash::AHashMap;
use assets::gamedata::Variables;
use framework::View;
use markup::{Document, Templates, Theme};
use ui::layout::Node;
use ui::window::Window;

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows;

const COMPONENTS: &str = include_str!("components.html");
const THEMES: [(&str, &str); 2] = [("illumina", include_str!("themes/illumina.css")), ("classic", include_str!("themes/classic.css"))];
const DEFAULT_THEME: &str = "illumina";

#[derive(Default)]
pub struct Views {
    documents: AHashMap<&'static str, Document>,
    loaded: bool,
}

pub fn measure(ui: &UiContent, cache: &mut TextCache, node: &Node, width: Option<f32>) -> (f32, f32) {
    let spec = ui::paint::text_spec(node, &ui.theme.text);
    let style = windows::style(&spec, 0);
    let line = cache.line_height(style);
    let pad = 2.0 * windows::GUTTER;
    let (widest, lines) = match (spec.wrap, width) {
        (true, Some(w)) => {
            let lines = windows::wrap_lines(cache, style, &node.caption, w - pad);
            (lines.iter().map(|l| cache.width(style, l)).fold(0.0, f32::max), lines.len())
        }
        _ => ui::wrap::paragraphs(&node.caption).fold((0.0f32, 0), |(w, n), p| (w.max(cache.width(style, p)), n + 1)),
    };
    ((widest + pad).ceil(), (lines.max(1) as f32 * line).round())
}

fn theme_of(html: &str) -> Option<&'static str> {
    let roots = markup::html::parse(html).ok()?;
    let name = roots.iter().find(|r| &*r.tag != "template").and_then(|r| r.attr("theme")).unwrap_or(DEFAULT_THEME);
    THEMES.iter().find(|(n, _)| *n == name).map(|(_, css)| *css)
}

impl Views {
    pub fn loaded(&self) -> bool {
        self.loaded
    }

    pub fn load<'a>(&mut self, views: impl Iterator<Item = &'a View>, ui: &UiContent, texts: &Variables) {
        self.loaded = true;
        let shared = match markup::html::parse(COMPONENTS).and_then(markup::components::collect) {
            Ok(shared) => shared,
            Err(e) => {
                log::error!("ui components: {e}");
                Templates::default()
            }
        };
        for view in views {
            let Some(theme) = theme_of(view.html) else {
                log::error!("view {}: unknown theme", view.name);
                continue;
            };
            let css = format!("{theme}\n{}", view.css);
            match Document::parse(view.html, &css, &shared, &ui.theme.descriptions, |k| texts.get(k)) {
                Ok(document) => {
                    self.documents.insert(view.name, document);
                }
                Err(e) => log::error!("view {}: {e}", view.name),
            }
        }
    }

    pub fn window(&self, name: &str, ui: &UiContent, cache: &mut TextCache, captions: &[(&str, String)]) -> Option<Window> {
        let mut document = self.documents.get(name)?.clone();
        for (node, caption) in captions {
            if !document.set_caption(node, caption.clone()) {
                log::warn!("view {name}: no node named {node}");
            }
        }
        let theme = Theme { descriptions: &ui.theme.descriptions, templates: &ui.templates };
        match document.instantiate(theme, |node, width| measure(ui, cache, node, width)) {
            Ok(root) => {
                let mut window = Window::new(root);
                window.arrange();
                Some(window)
            }
            Err(e) => {
                log::error!("view {name}: {e}");
                None
            }
        }
    }
}
