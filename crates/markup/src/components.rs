use ahash::AHashMap;

use crate::Error;
use crate::html::{Content, Element};

const TEMPLATE: &str = "template";
const SLOT: &str = "slot";
const MAX_DEPTH: usize = 16;
const MOST_ELEMENTS: usize = 40_000;
const MOST_LETTERS: usize = 4 << 20;

pub type Templates = AHashMap<Box<str>, Element>;

/// What a view can still grow: components that use others several times multiply.
struct Room {
    elements: usize,
    letters: usize,
}

impl Default for Room {
    fn default() -> Self {
        Self { elements: MOST_ELEMENTS, letters: MOST_LETTERS }
    }
}

fn too_large() -> Error {
    Error::Html("the view is too large".into())
}

impl Room {
    fn take_letters(&mut self, letters: usize) -> Result<(), Error> {
        self.letters = self.letters.checked_sub(letters).ok_or_else(too_large)?;
        Ok(())
    }

    fn take(&mut self, element: &Element) -> Result<(), Error> {
        self.elements = self.elements.checked_sub(1).ok_or_else(too_large)?;
        let texts = element.children.iter().map(|c| if let Content::Text(text) = c { text.len() } else { 0 });
        self.take_letters(element.attrs.iter().map(|(_, value)| value.len()).chain(texts).sum())
    }

    fn take_all(&mut self, element: &Element) -> Result<(), Error> {
        self.take(element)?;
        element.elements().try_for_each(|child| self.take_all(child))
    }
}

fn substitute(text: &str, params: &[(Box<str>, Box<str>)], room: &mut Room) -> Result<String, Error> {
    let mut out = text.to_string();
    for (key, value) in params {
        let name = format!("${{{key}}}");
        room.take_letters(out.matches(&name).count() * value.len())?;
        out = out.replace(&name, value);
    }
    Ok(out)
}

fn fill(content: &Content, usage: &Element, room: &mut Room, out: &mut Vec<Content>) -> Result<(), Error> {
    match content {
        Content::Text(t) => out.push(Content::Text(substitute(t, &usage.attrs, room)?)),
        Content::Element(e) if &*e.tag == SLOT => {
            usage.elements().try_for_each(|child| room.take_all(child))?;
            out.extend(usage.children.iter().cloned());
        }
        Content::Element(e) => {
            let attrs = e.attrs.iter().map(|(k, v)| Ok((k.clone(), substitute(v, &usage.attrs, room)?.into())));
            let mut copy = Element { tag: e.tag.clone(), attrs: attrs.collect::<Result<_, Error>>()?, children: Vec::new() };
            for child in &e.children {
                fill(child, usage, room, &mut copy.children)?;
            }
            out.push(Content::Element(copy));
        }
    }
    Ok(())
}

fn instantiate(template: &Element, usage: &Element) -> Result<Vec<Content>, Error> {
    let mut room = Room::default();
    let mut out = Vec::new();
    for content in &template.children {
        fill(content, usage, &mut room, &mut out)?;
    }
    if out.iter().filter(|c| matches!(c, Content::Element(_))).count() != 1 {
        return Err(Error::Html(format!("template `{}` must have exactly one root element", usage.tag)));
    }
    Ok(out)
}

fn expand(element: Element, templates: &Templates, depth: usize, room: &mut Room) -> Result<Element, Error> {
    room.take(&element)?;
    if depth > MAX_DEPTH {
        return Err(Error::Html(format!("template `{}` nests too deeply", element.tag)));
    }
    if let Some(template) = templates.get(&element.tag) {
        let root = instantiate(template, &element)?
            .into_iter()
            .find_map(|c| match c {
                Content::Element(e) => Some(e),
                Content::Text(_) => None,
            })
            .ok_or_else(|| Error::Html(format!("template `{}` is empty", element.tag)))?;
        return expand(root, templates, depth + 1, room);
    }
    let mut children = Vec::with_capacity(element.children.len());
    for child in element.children {
        children.push(match child {
            Content::Element(e) => Content::Element(expand(e, templates, depth, room)?),
            text => text,
        });
    }
    Ok(Element { children, ..element })
}

pub fn resolve(roots: Vec<Element>, shared: &Templates) -> Result<Element, Error> {
    let mut templates = shared.clone();
    let mut documents = Vec::new();
    for root in roots {
        match (&*root.tag, root.attr("id")) {
            (TEMPLATE, Some(id)) => {
                templates.insert(id.into(), root.clone());
            }
            (TEMPLATE, None) => return Err(Error::Html("template without id".into())),
            _ => documents.push(root),
        }
    }
    let [root] = <[Element; 1]>::try_from(documents).map_err(|d| Error::Html(format!("expected one root element, found {}", d.len())))?;
    expand(root, &templates, 0, &mut Room::default())
}

pub fn collect(roots: Vec<Element>) -> Result<Templates, Error> {
    let mut templates = Templates::default();
    for root in roots {
        let id = root
            .attr("id")
            .filter(|_| &*root.tag == TEMPLATE)
            .ok_or_else(|| Error::Html("component files hold only <template id>".into()))?;
        templates.insert(id.into(), root.clone());
    }
    Ok(templates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html::parse;

    #[test]
    fn expands_templates_with_params_and_slots() {
        let html = "<template id=\"ui-confirm\"><ui-window title=\"${title}\"><ui-border><slot/></ui-border></ui-window></template>\
                    <ui-confirm title=\"Hi\"><p name=\"info\">Body</p></ui-confirm>";
        let root = resolve(parse(html).unwrap(), &Templates::default()).unwrap();
        assert_eq!((&*root.tag, root.attr("title")), ("ui-window", Some("Hi")));
        let border = root.elements().next().unwrap();
        let p = border.elements().next().unwrap();
        assert_eq!((p.attr("name"), p.text().as_str()), (Some("info"), "Body"));
    }

    #[test]
    fn shared_components_apply_and_cycles_stop() {
        let shared = collect(parse("<template id=\"ui-a\"><ui-a/></template>").unwrap()).unwrap();
        assert!(resolve(parse("<div><ui-a/></div>").unwrap(), &shared).is_err());
        assert!(resolve(parse("<div/><div/>").unwrap(), &Templates::default()).is_err());
    }
}
