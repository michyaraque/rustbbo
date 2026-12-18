use ui::layout::Node;
use ui::param::{self, DRAG_TARGET, INPUT_PROCESSOR};
use ui::skin::{Descriptions, State};

use crate::components::{self, Templates};
use crate::css::{self, Sheet};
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

fn localize(text: &str, lookup: &impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        let Some(end) = rest[start..].find('}').map(|e| start + e) else { break };
        out.push_str(&rest[..start]);
        let key = &rest[start + 2..end];
        match lookup(key) {
            Some(value) => out.push_str(&value),
            None => out.push_str(&rest[start..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn computed(element: &Element, ancestors: &[&Element], sheet: &Sheet, variables: &[(&str, &str)]) -> Result<Computed, Error> {
    let mut matched: Vec<&css::Rule> = sheet.rules.iter().filter(|r| r.matches(element, ancestors)).collect();
    matched.sort_by_key(|r| (r.specificity, r.order));
    let mut style = Computed::default();
    for rule in matched {
        if rule.state().is_some() {
            return Err(Error::Css("state selectors are drawn by the skin and take no declarations".into()));
        }
        for declaration in &rule.declarations {
            let value = css::substitute(&declaration.value, variables)?;
            style.apply(&css::Declaration { property: declaration.property.clone(), value: value.into() })?;
        }
    }
    Ok(style)
}

fn params(element: &Element, kind: &str) -> Result<u32, Error> {
    let mut flags = match kind {
        "frame" => INPUT_PROCESSOR | if element.has_attr("draggable") { DRAG_TARGET } else { 0 },
        _ if element.has_attr("name") => INPUT_PROCESSOR,
        _ => 0,
    };
    for name in element.attr("params").unwrap_or_default().split_whitespace() {
        match param::named(name) {
            0 => return Err(Error::Html(format!("unknown param `{name}`"))),
            flag => flags |= flag,
        }
    }
    Ok(flags)
}

fn node(element: &Element, kind: String, style: &Computed, lookup: &impl Fn(&str) -> Option<String>) -> Result<Node, Error> {
    let caption = match kind.as_str() {
        "frame" => element.attr("title").unwrap_or_default().to_string(),
        _ => element.text(),
    };
    let mut node = Node {
        params: params(element, &kind)?,
        kind: kind.into(),
        name: element.attr("name").unwrap_or_default().into(),
        style: style.skin_style.unwrap_or(0),
        visible: style.visible && !element.has_attr("hidden"),
        caption: localize(&caption, lookup),
        ..Node::default()
    };
    if element.has_attr("disabled") {
        node.state = State::Disabled;
    }
    let vars = [
        ("text_style", style.text_style.as_deref().map(str::to_string)),
        ("text_color", style.text_color.map(|c| format!("0x{c:06x}"))),
        ("font_face", style.font_face.as_deref().map(str::to_string)),
        ("font_size", style.font_size.map(|s| s.to_string())),
        ("word_wrap", style.wrap.map(|w| w.to_string())),
    ];
    for (key, value) in vars {
        if let Some(value) = value {
            node.vars.insert(key.into(), value.into());
        }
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
    sheet: &Sheet,
    variables: &[(&str, &str)],
    descriptions: &Descriptions,
    lookup: &impl Fn(&str) -> Option<String>,
) -> Result<Item, Error> {
    let style = computed(element, ancestors, sheet, variables)?;
    let kind = tags::kind(&element.tag, descriptions)?;
    let node = node(element, kind, &style, lookup)?;
    ancestors.push(element);
    let children = element.elements().map(|e| item(e, ancestors, sheet, variables, descriptions, lookup)).collect::<Result<Vec<_>, _>>();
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
        css: &str,
        shared: &Templates,
        descriptions: &Descriptions,
        lookup: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, Error> {
        let root = components::resolve(html::parse(html)?, shared)?;
        let sheet = css::parse(css)?;
        let variables: Vec<(&str, &str)> = sheet.variables().map(|d| (&*d.property, &*d.value)).collect();
        Ok(Self { root: item(&root, &mut Vec::new(), &sheet, &variables, descriptions, &lookup)? })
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
        let html = "<ui-window title=\"${t}\" draggable><p name=\"info\" class=\"x\">Hi ${n}</p><ui-button name=\"ok\" disabled>${ok}</ui-button></ui-window>";
        let css = "p { font: 9px Volter; color: #102030 } .x { --text-style: u_bold } ui-window { width: 160px }";
        let lookup = |k: &str| match k {
            "t" => Some("Title".to_string()),
            "ok" => Some("OK".to_string()),
            _ => None,
        };
        let doc = Document::parse(html, css, &Templates::default(), &descriptions(), lookup).unwrap();
        let root = &doc.root;
        assert_eq!((&*root.node.kind, root.node.caption.as_str()), ("frame", "Title"));
        assert_eq!(root.node.params, INPUT_PROCESSOR | DRAG_TARGET);
        let p = &root.children[0].node;
        assert_eq!(p.caption, "Hi ${n}");
        assert_eq!((p.var("font_face"), p.var("font_size"), p.var("text_color"), p.var("text_style")), (Some("Volter"), Some("9"), Some("0x102030"), Some("u_bold")));
        let ok = &root.children[1].node;
        assert_eq!((ok.caption.as_str(), ok.state), ("OK", State::Disabled));
    }

    #[test]
    fn set_caption_reaches_named_items() {
        let mut doc = Document::parse("<div><p name=\"a\">x</p></div>", "", &Templates::default(), &descriptions(), |_| None).unwrap();
        assert!(doc.set_caption("a", "y".into()));
        assert_eq!(doc.root.children[0].node.caption, "y");
        assert!(!doc.set_caption("missing", "z".into()));
    }

    #[test]
    fn rejects_state_declarations_and_unknown_params() {
        let d = descriptions();
        assert!(Document::parse("<div/>", "div:hover { width: 1px }", &Templates::default(), &d, |_| None).is_err());
        assert!(Document::parse("<div params=\"warp_speed\"/>", "", &Templates::default(), &d, |_| None).is_err());
    }
}
