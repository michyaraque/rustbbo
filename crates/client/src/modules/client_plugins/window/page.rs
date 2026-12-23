//! Views of a plugin written in HTML, which only reach its own images.

use std::fmt;

use markup::html::{Content, Element};
use plugins::phrases::Phrases;
use plugins::ui::{Part, PartValue};
use ui::layout::Node;
use ui::skin::{Rect, State as Look};

use super::elements::style;
use super::names::Name;
use crate::host::State;
use crate::modules::client_plugins::cover::Cover;
use crate::modules::client_plugins::images::Images;
use crate::windows::disable_section;

const ASSET: &str = "asset_uri";
const FONT_SIZE: &str = "font_size";
const LARGEST_FONT: u16 = 72;
const LARGEST_SIDE: i32 = 4_096;
const LONGEST: usize = 128 << 10;
const DEEPEST: usize = 40;
const IMAGE: &str = "own-image-";
const STRANGE: [char; 3] = [':', '/', '$'];

/// A view that is ready to be drawn, and the images it needs.
pub struct Page {
    pub node: Node,
    pub images: Vec<String>,
}

#[derive(Debug)]
pub struct Mistake(String);

impl fmt::Display for Mistake {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn is_field(element: &Element) -> bool {
    &*element.tag == "input" && !matches!(element.attr("type"), Some("checkbox" | "radio"))
}

fn rename(element: &mut Element, parts: &[Part]) {
    let part = element.attr("id").and_then(|id| parts.iter().find(|part| part.name == id));
    let name = part.map(|part| if is_field(element) { Name::Field(part.id) } else { Name::Widget(part.id) });
    let written = element.attr("id").map(str::to_owned);
    if let (Some(name), Some(written)) = (name, written) {
        for (key, value) in &mut element.attrs {
            if &**key == "id" {
                *value = name.to_string().into();
            }
        }
        element.attrs.push(("written".into(), written.into()));
    }
    if let Some(Part { value: PartValue::Text(text), .. }) = part {
        element.children = vec![Content::Text(text.clone())];
    }
    for child in &mut element.children {
        if let Content::Element(child) = child {
            rename(child, parts);
        }
    }
}

/// Says what is written in the view itself in the language of the hotel.
fn say(element: &mut Element, phrases: &Phrases) {
    for child in &mut element.children {
        match child {
            Content::Text(text) if !text.trim().is_empty() => *text = phrases.say(text.trim()),
            Content::Text(_) => {}
            Content::Element(child) => say(child, phrases),
        }
    }
}

fn own_images(element: &mut Element, images: &Images, used: &mut Vec<String>) {
    if let Some(file) = element.attr("src").filter(|file| images.size(file).is_some()).map(str::to_owned) {
        let at = used.iter().position(|other| *other == file).unwrap_or_else(|| {
            used.push(file);
            used.len() - 1
        });
        let class = format!("{} {IMAGE}{at}", element.attr("class").unwrap_or_default());
        element.attrs.retain(|(name, _)| &**name != "class");
        element.attrs.push(("class".into(), class.into()));
    }
    for child in &mut element.children {
        if let Content::Element(child) = child {
            own_images(child, images, used);
        }
    }
}

fn image_sizes(used: &[String], images: &Images) -> Element {
    let rules = used.iter().enumerate().filter_map(|(at, file)| {
        let (width, height) = images.size(file)?;
        Some(format!(".{IMAGE}{at} {{ width: {width}px; height: {height}px; }} "))
    });
    style(&rules.collect::<String>())
}

fn styles(css: &str, parts: &[Part], kinds: &[(String, String)]) -> String {
    parts.iter().fold(css.to_owned(), |css, part| {
        let Some((_, name)) = kinds.iter().find(|(written, _)| *written == part.name) else { return css };
        let mut out = String::with_capacity(css.len());
        let mut rest = css.as_str();
        let wanted = format!("#{}", part.name);
        while let Some(at) = rest.find(&wanted) {
            let after = &rest[at + wanted.len()..];
            let is_whole = !after.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '-'));
            out.push_str(&rest[..at]);
            if is_whole {
                out.push('#');
                out.push_str(name);
            } else {
                out.push_str(&wanted);
            }
            rest = after;
        }
        out.push_str(rest);
        out
    })
}

fn names(element: &Element, out: &mut Vec<(String, String)>) {
    if let (Some(written), Some(id)) = (element.attr("written"), element.attr("id")) {
        out.push((written.to_owned(), id.to_owned()));
    }
    element.elements().for_each(|child| names(child, out));
}

/// Leaves out sizes that nobody could see and would take all the memory to be drawn.
fn keep_sane_sizes(node: &mut Node) {
    let Rect { x, y, w, h } = node.rect;
    let place = |at: i32| at.clamp(-LARGEST_SIDE, LARGEST_SIDE);
    node.rect = Rect::new(place(x), place(y), w.clamp(0, LARGEST_SIDE), h.clamp(0, LARGEST_SIDE));
    if node.var(FONT_SIZE).is_some_and(|size| size.parse::<u16>().is_ok_and(|size| size > LARGEST_FONT)) {
        node.vars.insert(FONT_SIZE.into(), LARGEST_FONT.to_string().into());
    }
    node.children.iter_mut().for_each(keep_sane_sizes);
}

fn keep_own_images(node: &mut Node, images: &Images) {
    if let Some(asset) = node.var(ASSET).map(str::to_owned) {
        if let Some(key) = images.key(&asset) {
            node.vars.insert(ASSET.into(), key.into());
        } else if asset.contains(STRANGE) {
            node.vars.remove(ASSET);
        }
    }
    node.children.iter_mut().for_each(|child| keep_own_images(child, images));
}

fn fill(root: &mut Node, part: &Part, images: &Images) {
    let Some(node) = root.find_mut(&Name::Widget(part.id).to_string()) else { return };
    match &part.value {
        PartValue::IsOn(true) => node.state = Look::Selected,
        PartValue::Picked { options, chosen } => {
            ui::dropmenu::populate(node, options.clone());
            if let Some(chosen) = chosen {
                ui::dropmenu::select(node, *chosen as usize);
            }
        }
        PartValue::Image(image) => {
            if let Some(key) = images.key(image.file()) {
                node.vars.insert(ASSET.into(), key.into());
            }
        }
        _ => {}
    }
}

/// How many elements are one inside another at most, without building them.
fn depth(html: &str) -> usize {
    let (mut depth, mut deepest) = (0usize, 0);
    for tag in html.split('<').skip(1) {
        let inside = tag.split('>').next().unwrap_or_default();
        if inside.starts_with('/') {
            depth = depth.saturating_sub(1);
        } else if !inside.starts_with(['!', '?']) && !inside.ends_with('/') {
            depth += 1;
            deepest = deepest.max(depth);
        }
    }
    deepest
}

/// Builds a view with what the plugin says about its elements.
///
/// # Errors
/// When the HTML or the CSS of the view are not understood.
pub fn compose(state: &mut State, html: &str, parts: &[Part], plugin: &Cover) -> Result<Page, Mistake> {
    let images = plugin.images();
    if html.len() > LONGEST || depth(html) > DEEPEST {
        return Err(Mistake("it is too large".into()));
    }
    let boot = state.boot.clone().ok_or_else(|| Mistake("the client is not ready".into()))?;
    let mut roots = markup::html::parse(html).map_err(|e| Mistake(e.to_string()))?;
    let (mut ids, mut used) = (Vec::new(), Vec::new());
    for root in roots.iter_mut().filter(|root| &*root.tag != "style") {
        say(root, plugin.phrases());
        rename(root, parts);
        own_images(root, images, &mut used);
        names(root, &mut ids);
    }
    for root in roots.iter_mut().filter(|root| &*root.tag == "style") {
        let css = styles(&root.text(), parts, &ids);
        root.children = vec![Content::Text(css)];
    }
    roots.insert(0, image_sizes(&used, images));
    used.extend(
        parts.iter().filter_map(|part| if let PartValue::Image(image) = &part.value { Some(image.file().to_owned()) } else { None }),
    );
    let mut node = state.views.compose(roots, &boot.content.ui, &mut state.text).map_err(Mistake)?;
    for part in parts {
        fill(&mut node, part, images);
        let names = [Name::Widget(part.id), Name::Field(part.id)].map(|name| name.to_string());
        for name in names {
            if let Some(node) = node.find_mut(&name) {
                node.visible = part.is_shown;
                if !part.is_enabled {
                    disable_section(node, true);
                }
            }
        }
    }
    keep_own_images(&mut node, images);
    keep_sane_sizes(&mut node);
    Ok(Page { node, images: used })
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::*;

    #[test]
    fn the_ids_of_a_view_become_the_numbers_of_its_parts() {
        let part = |id, name: &'static str, value| Part { id, name: Cow::Borrowed(name), is_shown: true, is_enabled: true, value };
        let parts = [part(7, "name", PartValue::Text("Pip".into())), part(8, "word", PartValue::AsWritten)];
        let mut roots = markup::html::parse("<div><p id=\"name\">x</p><input id=\"word\"/></div>").expect("a view");
        rename(&mut roots[0], &parts);
        let mut ids = Vec::new();
        names(&roots[0], &mut ids);
        assert_eq!(ids, [("name".to_owned(), "widget-7".to_owned()), ("word".to_owned(), "field-8".to_owned())]);
        assert_eq!(roots[0].elements().next().map(Element::text).as_deref(), Some("Pip"));
        assert_eq!(styles("#name, #names { }", &parts, &ids), "#widget-7, #names { }");
    }

    #[test]
    fn a_node_of_a_view_is_never_larger_than_what_can_be_drawn() {
        let mut inside = Node { rect: Rect::new(i32::MIN, 5, i32::MAX, -7), ..Node::default() };
        inside.vars.insert(FONT_SIZE.into(), "60000".into());
        let mut node = Node { children: vec![inside], ..Node::default() };
        keep_sane_sizes(&mut node);
        assert_eq!(node.children[0].rect, Rect::new(-LARGEST_SIDE, 5, LARGEST_SIDE, 0));
        assert_eq!(node.children[0].var(FONT_SIZE), Some("72"));
    }

    #[test]
    fn what_a_view_says_is_translated() {
        let phrases = Phrases::new([("Go on".to_owned(), "Seguir".to_owned())].into());
        let mut roots = markup::html::parse("<div><p> Go on </p><b>Pip</b></div>").expect("a view");
        say(&mut roots[0], &phrases);
        assert_eq!(roots[0].elements().map(Element::text).collect::<Vec<_>>(), ["Seguir", "Pip"]);
    }

    #[test]
    fn the_depth_of_a_view_is_known_before_building_it() {
        assert_eq!(depth("<div><p>x</p><img/><!-- <a> --><div><b>y</b></div></div><style></style>"), 4);
        assert_eq!(depth(&"<div>".repeat(500)), 500);
    }
}
