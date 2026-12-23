use std::sync::{Arc, LazyLock};

use ahash::AHashMap;
use assets::gamedata::Variables;
use framework::View;
use markup::css::Sheet;
use markup::html::{Content, Element};
use markup::{Document, Templates, Theme};
use ui::layout::{Layout, Node};
use ui::skin::Descriptions;
use ui::window::Window;

use crate::content::{Bundle, LayoutSource, Skinning, UiContent};
use crate::engine::text::TextCache;
use crate::windows;

pub mod skin;

const COMPONENTS: &str = include_str!("components.html");
pub const CLASSES: &str = include_str!("classes.css");
const THEMES: [(&str, &str); 2] = [("illumina", include_str!("themes/illumina.css")), ("classic", include_str!("themes/classic.css"))];
const DEFAULT_THEME: &str = "illumina";

#[derive(Default)]
pub struct Views {
    library: Arc<Library>,
    shared: Option<Templates>,
    documents: AHashMap<&'static str, Document>,
}

pub fn measure(ui: &UiContent, cache: &mut TextCache, node: &Node, width: Option<f32>) -> (f32, f32) {
    let spec = ui::paint::text_spec(node, &ui.theme.text);
    let style = windows::style(&spec, 0);
    let line = cache.line_height(style);
    let pad = 2.0 * windows::GUTTER;
    let (widest, lines) = match (spec.wrap, width) {
        (true, Some(w)) => {
            let lines = windows::wrap_lines(cache, style, &node.caption, w - pad, spec.spaces);
            (lines.iter().map(|l| cache.width(style, l)).fold(0.0, f32::max), lines.len())
        }
        _ => ui::wrap::paragraphs(&node.caption).fold((0.0f32, 0), |(w, n), p| (w.max(cache.width(style, p)), n + 1)),
    };
    ((widest + pad).ceil(), (lines.max(1) as f32 * line + pad).ceil())
}

struct Sheets {
    classes: Sheet,
    themes: Vec<(&'static str, Sheet)>,
}

static SHEETS: LazyLock<Sheets> = LazyLock::new(|| {
    let parsed = |css: &str| {
        markup::css::parse(css).unwrap_or_else(|e| {
            log::error!("shared styles: {e}");
            Sheet::default()
        })
    };
    Sheets { classes: parsed(CLASSES), themes: THEMES.iter().map(|&(name, css)| (name, parsed(css))).collect() }
});

fn theme_of(roots: &[Element]) -> Option<&'static Sheet> {
    let name = roots.iter().find(|r| !matches!(&*r.tag, "template" | "style")).and_then(|r| r.attr("theme")).unwrap_or(DEFAULT_THEME);
    SHEETS.themes.iter().find(|(theme, _)| *theme == name).map(|(_, sheet)| sheet)
}

pub fn components() -> Templates {
    match markup::html::parse(COMPONENTS).and_then(markup::components::collect) {
        Ok(shared) => shared,
        Err(e) => {
            log::error!("ui components: {e}");
            Templates::default()
        }
    }
}

pub fn document(view: &View, shared: &Templates, descriptions: &Descriptions, texts: impl Fn(&str) -> Option<String>) -> Result<Document, String> {
    parse(&SHEETS.classes, view.html, shared, descriptions, texts).map_err(|e| format!("view {}: {e}", view.name))
}

pub fn document_with(
    classes: &str,
    view: &View,
    shared: &Templates,
    descriptions: &Descriptions,
    texts: impl Fn(&str) -> Option<String>,
) -> Result<Document, String> {
    let classes = markup::css::parse(classes).map_err(|e| format!("classes: {e}"))?;
    parse(&classes, view.html, shared, descriptions, texts).map_err(|e| format!("view {}: {e}", view.name))
}

fn parse(
    classes: &Sheet,
    html: &str,
    shared: &Templates,
    descriptions: &Descriptions,
    texts: impl Fn(&str) -> Option<String>,
) -> Result<Document, String> {
    built(classes, markup::html::parse(html).map_err(|e| e.to_string())?, shared, descriptions, texts)
}

fn built(
    classes: &Sheet,
    roots: Vec<Element>,
    shared: &Templates,
    descriptions: &Descriptions,
    texts: impl Fn(&str) -> Option<String>,
) -> Result<Document, String> {
    let theme = theme_of(&roots).ok_or("unknown theme")?;
    Document::build(roots, theme, classes, shared, descriptions, texts).map_err(|e| e.to_string())
}

pub fn skinning(classes: &str, elements: &str, controls: &[View], skins: &[(&str, &str)]) -> Result<Skinning, String> {
    let descriptions = markup::theme::descriptions(elements).map_err(|e| format!("elements: {e}"))?;
    let mut templates = ui::expand::Templates::default();
    let empty = ui::expand::Templates::default();
    for view in controls {
        let document = document_with(classes, view, &Templates::default(), &descriptions, |_| None)?;
        let root = document.layout(Theme { descriptions: &descriptions, templates: &empty }, |_, _| (0.0, 0.0)).map_err(|e| format!("control {}: {e}", view.name))?;
        templates.insert_nodes(view.name, root.rect, root.children);
    }
    let skins = skins
        .iter()
        .map(|(name, css)| markup::theme::skin(css).map(|skin| (Box::from(*name), skin)).map_err(|e| format!("skin {name}: {e}")))
        .collect::<Result<_, _>>()?;
    Ok(Skinning { descriptions, templates, skins })
}

#[cfg(test)]
mod tests {
    use super::view_name;

    #[test]
    fn view_names_are_plain_snake_case() {
        assert_eq!(view_name("habbo_window_alert_xml"), "window_alert");
        assert_eq!(view_name("AvatarEditorFrame"), "avatar_editor_frame");
        assert_eq!(view_name("colourGridWidget"), "colour_grid_widget");
        assert_eq!(view_name("habbopedia_xml"), "pages");
        assert_eq!(view_name("layout_default_3x3"), "layout_default_3x3");
        assert_eq!((view_name("doorbell"), view_name("doorbell_xml")), ("doorbell".into(), "guest_room_doorbell".into()));
    }
}

#[cfg(test)]
pub fn fixture(html: &str) -> Node {
    let (descriptions, templates) = (Descriptions::default(), ui::expand::Templates::default());
    let document = parse(&SHEETS.classes, html, &Templates::default(), &descriptions, |_| None).expect("fixture view");
    document.instantiate(Theme { descriptions: &descriptions, templates: &templates }, |_, _| (0.0, 0.0)).expect("fixture layout")
}

const BRAND: [(&str, &str); 2] = [("habbopedia", "pages"), ("habbo_", "")];

const RENAMED: [(&str, &str); 2] = [("doorbell_xml", "guest_room_doorbell"), ("habboween_engraving_xml", "halloween_engraving")];

pub fn view_name(reference: &str) -> String {
    if let Some((_, renamed)) = RENAMED.iter().find(|(from, _)| *from == reference) {
        return (*renamed).to_string();
    }
    let base = reference.strip_suffix("_xml").unwrap_or(reference);
    let mut snake = String::with_capacity(base.len() + 4);
    let mut previous: Option<char> = None;
    for c in base.chars() {
        if c.is_ascii_uppercase() && previous.is_some_and(|p| p.is_ascii_lowercase() || p.is_ascii_digit()) {
            snake.push('_');
        }
        snake.push(c.to_ascii_lowercase());
        previous = Some(c);
    }
    BRAND.iter().fold(snake, |name, (brand, plain)| name.replace(brand, plain))
}

#[derive(Default, Clone)]
pub struct Library {
    views: AHashMap<&'static str, &'static View>,
}

impl Library {
    pub fn new(views: impl Iterator<Item = &'static View>) -> Self {
        let mut library = Self::default();
        for view in views {
            if library.views.insert(view.name, view).is_some() {
                log::error!("view {} is declared twice", view.name);
            }
        }
        library
    }

    pub fn get(&self, name: &str) -> Option<&'static View> {
        self.views.get(name).copied()
    }

    pub fn len(&self) -> usize {
        self.views.len()
    }

    pub fn is_empty(&self) -> bool {
        self.views.is_empty()
    }
}

pub struct ViewLayouts<'a> {
    pub library: &'a Library,
    pub shared: Templates,
    pub texts: &'a Variables,
}

impl LayoutSource for ViewLayouts<'_> {
    fn skinning(&self, _: &Bundle) -> Result<Skinning, String> {
        skinning(CLASSES, skin::ELEMENTS, skin::CONTROLS, skin::SKINS)
    }

    fn layout(&self, _: &Bundle, name: &str, descriptions: &Descriptions, templates: &ui::expand::Templates) -> Result<Layout, String> {
        let view = self.library.get(&view_name(name)).ok_or_else(|| format!("no view for {name}"))?;
        let document = document(view, &self.shared, descriptions, |k| self.texts.get(k))?;
        let root = document.instantiate(Theme { descriptions, templates }, |_, _| (0.0, 0.0)).map_err(|e| format!("view {name}: {e}"))?;
        Ok(Layout { name: name.into(), root })
    }
}

impl crate::host::State {
    pub fn instantiate(&mut self, view: &str) -> Option<Node> {
        let boot = self.boot.as_ref()?;
        self.views.root(view, &boot.content.ui, &boot.gamedata.texts, &mut self.text, &[])
    }
}

impl Views {
    pub fn new(library: Library) -> Self {
        Self { library: Arc::new(library), ..Self::default() }
    }

    pub fn library(&self) -> Arc<Library> {
        self.library.clone()
    }

    fn document(&mut self, name: &str, ui: &UiContent, texts: &Variables) -> Option<Document> {
        let view = self.library.get(name)?;
        if !self.documents.contains_key(view.name) {
            let shared = self.shared.get_or_insert_with(components);
            match document(view, shared, &ui.theme.descriptions, |k| texts.get(k)) {
                Ok(document) => {
                    self.documents.insert(view.name, document);
                }
                Err(e) => {
                    log::error!("{e}");
                    return None;
                }
            }
        }
        self.documents.get(view.name).cloned()
    }

    pub fn compose(&mut self, roots: Vec<Element>, ui: &UiContent, cache: &mut TextCache) -> Result<Node, String> {
        let shared = self.shared.get_or_insert_with(components);
        let document = built(&SHEETS.classes, roots, shared, &ui.theme.descriptions, |_| None)?;
        let theme = Theme { descriptions: &ui.theme.descriptions, templates: &ui.templates };
        document.instantiate(theme, |node, width| measure(ui, cache, node, width)).map_err(|e| e.to_string())
    }

    /// Instantiates a view with these elements inside its root: they can use its components and its style.
    pub fn filled(&mut self, name: &str, elements: Vec<Element>, ui: &UiContent, cache: &mut TextCache) -> Result<Node, String> {
        let view = self.library.get(name).ok_or_else(|| format!("no view named {name}"))?;
        let mut roots = markup::html::parse(view.html).map_err(|e| format!("view {name}: {e}"))?;
        let root = roots.iter_mut().find(|root| !matches!(&*root.tag, "template" | "style")).ok_or_else(|| format!("view {name} is empty"))?;
        root.children.extend(elements.into_iter().map(Content::Element));
        self.compose(roots, ui, cache)
    }

    pub fn window(
        &mut self,
        name: &str,
        ui: &UiContent,
        texts: &Variables,
        cache: &mut TextCache,
        captions: &[(&str, String)],
    ) -> Option<Window> {
        let root = self.root(name, ui, texts, cache, captions)?;
        let mut window = Window::new(root);
        window.arrange();
        Some(window)
    }

    pub fn root(&mut self, name: &str, ui: &UiContent, texts: &Variables, cache: &mut TextCache, captions: &[(&str, String)]) -> Option<Node> {
        let mut document = self.document(name, ui, texts)?;
        for (node, caption) in captions {
            if !document.set_caption(node, caption.clone()) {
                log::warn!("view {name}: no node named {node}");
            }
        }
        let theme = Theme { descriptions: &ui.theme.descriptions, templates: &ui.templates };
        match document.instantiate(theme, |node, width| measure(ui, cache, node, width)) {
            Ok(root) => Some(root),
            Err(e) => {
                log::error!("view {name}: {e}");
                None
            }
        }
    }
}
