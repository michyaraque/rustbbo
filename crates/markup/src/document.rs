use ui::layout::{Node, TOOL_TIP_CAPTION, localize_at};
use ui::param::{self, DRAG_TARGET, INPUT_PROCESSOR};
use ui::skin::{Descriptions, State};
use ui::wording::{Place, Worded};

use crate::components::{self, Templates};
use crate::css::{self, Cascade, Sheet};
use crate::html::{self, Element};
use crate::style::{Computed, TextAlign};
use crate::{Error, tags};

#[derive(Debug, Clone)]
pub struct Item {
    pub node: Node,
    pub style: Computed,
    pub children: Vec<Item>,
}

#[derive(Debug, Clone)]
pub struct Document {
    pub root: Item,
}

const OPTION: &str = "option";
const STYLE: &str = "style";
const RESERVED: [&str; 15] =
    ["name", "tags", "params", "class", "style", "hidden", "disabled", "draggable", "theme", "title", "caption", "id", "type", "src", "value"];
const ASSET: &str = "asset_uri";
const MARGINS: [&str; 4] = ["margin_left", "margin_top", "margin_right", "margin_bottom"];

fn localize(place: Place, text: &str, lookup: &impl Fn(&str) -> Option<String>, worded: &mut Vec<Worded>) -> String {
    let Some(key) = ui::layout::text_key(text) else { return text.to_string() };
    let found = lookup(key).unwrap_or_default();
    worded.push(Worded::new(place, key, &found));
    found
}

fn computed(element: &Element, ancestors: &[&Element], cascade: Cascade, variables: &[(&str, &str)]) -> Result<Computed, Error> {
    let mut style = Computed::default();
    for rule in cascade.matching(element, ancestors) {
        if rule.state().is_some() {
            return Err(Error::Css("state selectors are drawn by the skin and take no declarations".into()));
        }
        for declaration in &rule.declarations {
            let value = css::substitute(&declaration.value, variables)?;
            style.apply(&css::Declaration { property: declaration.property.clone(), value: value.into() })?;
        }
    }
    for declaration in css::declarations(element.attr("style").unwrap_or_default())? {
        let value = css::substitute(&declaration.value, variables)?;
        style.apply(&css::Declaration { property: declaration.property, value: value.into() })?;
    }
    Ok(style)
}

fn params(element: &Element, kind: &str) -> Result<u32, Error> {
    let Some(list) = element.attr("params") else {
        return Ok(match kind {
            "frame" => INPUT_PROCESSOR | if element.has_attr("draggable") { DRAG_TARGET } else { 0 },
            _ if element.has_attr("id") || element.has_attr("name") => INPUT_PROCESSOR,
            _ => 0,
        });
    };
    let mut flags = 0;
    for name in list.split_whitespace() {
        flags |= match (param::named(name), name.strip_prefix("0x")) {
            (0, Some(hex)) => u32::from_str_radix(hex, 16).map_err(|_| Error::Html(format!("bad param `{name}`")))?,
            (0, None) => return Err(Error::Html(format!("unknown param `{name}`"))),
            (flag, _) => flag,
        };
    }
    Ok(flags)
}

fn text_vars(style: &Computed) -> [(&'static str, Option<String>); 8] {
    let yes = |on: bool| on.then(|| "true".to_string());
    [
        ("text_style", style.text_style.as_deref().map(str::to_string)),
        ("text_color", style.text_color.map(|c| format!("0x{c:06x}"))),
        ("font_face", style.font_face.as_deref().map(str::to_string)),
        ("font_size", style.font_size.map(|s| s.to_string())),
        ("word_wrap", style.wrap.map(|w| w.to_string())),
        ("bold", style.bold.map(|b| b.to_string())),
        ("italic", yes(style.italic)),
        ("underline", yes(style.underline)),
    ]
}

fn node(element: &Element, kind: String, style: &Computed, lookup: &impl Fn(&str) -> Option<String>) -> Result<Node, Error> {
    let frame = kind == "frame";
    let caption = match (element.attr("caption").or_else(|| element.attr("value")), frame) {
        (Some(caption), _) => caption.to_string(),
        (None, true) => element.attr("title").unwrap_or_default().to_string(),
        (None, false) => element.text(),
    };
    let mut worded = Vec::new();
    let caption = localize(Place::Caption, &caption, lookup, &mut worded);
    let mut node = Node {
        params: params(element, &kind)?,
        kind: kind.into(),
        name: element.attr("id").or_else(|| element.attr("name")).unwrap_or_default().into(),
        style: style.skin_style.unwrap_or(0),
        visible: style.visible && !element.has_attr("hidden"),
        caption,
        tags: element
            .attr("tags")
            .map(|t| t.split(',').map(str::trim).filter(|t| !t.is_empty()).map(Into::into).collect())
            .unwrap_or_default(),
        ..Node::default()
    };
    if element.has_attr("disabled") {
        node.state = State::Disabled;
    }
    for (key, value) in text_vars(style) {
        if let Some(value) = value {
            node.vars.insert(key.into(), value.into());
        }
    }
    if let Some(src) = element.attr("src") {
        node.vars.insert(ASSET.into(), src.into());
    }
    if let Some(tip) = element.attr("title").filter(|_| !frame) {
        node.vars.insert(TOOL_TIP_CAPTION.into(), localize_at(Place::ToolTip, tip, lookup, &mut worded).into());
    }
    for (key, value) in element.attrs.iter().filter(|(k, _)| !RESERVED.contains(&&**k)) {
        let value = if &**key == TOOL_TIP_CAPTION { localize_at(Place::ToolTip, value, lookup, &mut worded) } else { value.to_string() };
        node.vars.insert(key.clone(), value.into());
    }
    if let Some(margins) = style.margins {
        node.margins = margins;
    }
    for (index, key) in MARGINS.into_iter().enumerate() {
        if let Some(value) = node.var(key).and_then(|v| v.parse::<i32>().ok()) {
            node.margins[index] = value;
        }
    }
    let options = element.elements().filter(|e| &*e.tag == OPTION).enumerate();
    node.items = options.map(|(index, e)| localize(Place::Item(index), &e.text(), lookup, &mut worded)).collect();
    node.worded = worded;
    let paint = &style.paint;
    if let Some((color, alpha)) = paint.color {
        node.color = Some(color);
        node.alpha = alpha;
    }
    node.background = paint.background;
    node.blend = paint.blend.unwrap_or(1.0);
    node.clipping = paint.clipping.unwrap_or(true);
    node.dynamic = paint.dynamic;
    let at = &style.placement;
    if at.absolute {
        node.width_limits = (at.width_limits.0.unwrap_or(0), at.width_limits.1.unwrap_or(0));
        node.height_limits = (at.height_limits.0.unwrap_or(0), at.height_limits.1.unwrap_or(0));
    }
    match style.align {
        Some(TextAlign::Center) => node.params |= param::ALIGN_CENTER,
        Some(TextAlign::Right) => node.params |= param::ALIGN_RIGHT,
        _ => {}
    }
    Ok(node)
}

fn item<'a>(
    element: &'a Element,
    ancestors: &mut Vec<&'a Element>,
    cascade: Cascade,
    variables: &[(&str, &str)],
    descriptions: &Descriptions,
    lookup: &impl Fn(&str) -> Option<String>,
) -> Result<Item, Error> {
    let style = computed(element, ancestors, cascade, variables)?;
    let kind = tags::kind(element, descriptions)?;
    let node = node(element, kind, &style, lookup)?;
    ancestors.push(element);
    let children = element
        .elements()
        .filter(|e| &*e.tag != OPTION)
        .map(|e| item(e, ancestors, cascade, variables, descriptions, lookup))
        .collect::<Result<Vec<_>, _>>();
    ancestors.pop();
    Ok(Item { node, style, children: children? })
}

impl Item {
    fn find_mut(&mut self, name: &str) -> Option<&mut Item> {
        if &*self.node.name == name {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(name))
    }
}

impl Document {
    pub fn parse(
        html: &str,
        base: &str,
        css: &str,
        shared: &Templates,
        descriptions: &Descriptions,
        lookup: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, Error> {
        Self::build(html::parse(html)?, &css::parse(base)?, &css::parse(css)?, shared, descriptions, lookup)
    }

    pub fn build(
        roots: Vec<Element>,
        base: &Sheet,
        shared_rules: &Sheet,
        shared: &Templates,
        descriptions: &Descriptions,
        lookup: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, Error> {
        let (styles, roots): (Vec<_>, Vec<_>) = roots.into_iter().partition(|r| &*r.tag == STYLE);
        let root = components::resolve(roots, shared)?;
        let own = styles.iter().map(|s| s.text()).collect::<Vec<_>>().join("\n");
        let cascade = Cascade { base, author: [shared_rules, &css::parse(&own)?] };
        let variables: Vec<(&str, &str)> = cascade.variables().map(|d| (&*d.property, &*d.value)).collect();
        Ok(Self { root: item(&root, &mut Vec::new(), cascade, &variables, descriptions, &lookup)? })
    }

    pub fn set_caption(&mut self, name: &str, caption: String) -> bool {
        self.root.find_mut(name).map(|i| i.node.caption = caption).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptions() -> Descriptions {
        Descriptions::parse("<s><window type=\"frame\" style=\"0\"/><window type=\"button\" style=\"0\"/></s>").unwrap()
    }

    #[test]
    fn builds_nodes_with_cascade_localization_and_flags() {
        let html = "<ui-window title=\"${t}\" draggable><p name=\"info\" class=\"x\">Hi ${t}</p><button name=\"ok\" disabled>${ok}</button></ui-window>";
        let css = "p { font: 9px Volter; color: #102030 } .x { --text-style: u_bold } ui-window { width: 160px }";
        let lookup = |k: &str| match k {
            "t" => Some("Title".to_string()),
            "ok" => Some("OK".to_string()),
            _ => None,
        };
        let doc = Document::parse(html, "", css, &Templates::default(), &descriptions(), lookup).unwrap();
        let root = &doc.root;
        assert_eq!((&*root.node.kind, root.node.caption.as_str()), ("frame", "Title"));
        assert_eq!(root.node.params, INPUT_PROCESSOR | DRAG_TARGET);
        let p = &root.children[0].node;
        assert_eq!(p.caption, "Hi ${t}");
        assert_eq!(
            (p.var("font_face"), p.var("font_size"), p.var("text_color"), p.var("text_style")),
            (Some("Volter"), Some("9"), Some("0x102030"), Some("u_bold"))
        );
        let ok = &root.children[1].node;
        assert_eq!((ok.caption.as_str(), ok.state), ("OK", State::Disabled));
    }

    #[test]
    fn base_rules_never_override_author_rules() {
        let d = Descriptions::parse("<s><window type=\"checkbox\" style=\"0\"/></s>").unwrap();
        let doc = Document::parse("<input type=\"checkbox\" class=\"s3\"/>", "input[type=checkbox] { --skin-style: 101 }", ".s3 { --skin-style: 3 }", &Templates::default(), &d, |_| None).unwrap();
        assert_eq!(doc.root.node.style, 3);
    }

    #[test]
    fn set_caption_reaches_named_items() {
        let mut doc = Document::parse("<div><p name=\"a\">x</p></div>", "", "", &Templates::default(), &descriptions(), |_| None).unwrap();
        assert!(doc.set_caption("a", "y".into()));
        assert_eq!(doc.root.children[0].node.caption, "y");
        assert!(!doc.set_caption("missing", "z".into()));
    }

    #[test]
    fn rejects_state_declarations_and_unknown_params() {
        let d = descriptions();
        assert!(Document::parse("<div/>", "", "div:hover { width: 1px }", &Templates::default(), &d, |_| None).is_err());
        assert!(Document::parse("<div params=\"warp_speed\"/>", "", "", &Templates::default(), &d, |_| None).is_err());
    }
}
