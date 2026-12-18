use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::Error;

#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Element(Element),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Element {
    pub tag: Box<str>,
    pub attrs: Vec<(Box<str>, Box<str>)>,
    pub children: Vec<Content>,
}

impl Element {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| &**k == key).map(|(_, v)| &**v)
    }

    pub fn has_attr(&self, key: &str) -> bool {
        self.attrs.iter().any(|(k, _)| &**k == key)
    }

    pub fn classes(&self) -> impl Iterator<Item = &str> {
        self.attr("class").unwrap_or_default().split_whitespace()
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        for child in &self.children {
            if let Content::Text(t) = child {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(t);
            }
        }
        out
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|c| match c {
            Content::Element(e) => Some(e),
            Content::Text(_) => None,
        })
    }
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn element(start: &BytesStart) -> Result<Element, Error> {
    let tag = start.name().as_ref().to_string();
    let mut attrs = Vec::new();
    for attr in start.html_attributes() {
        let attr = attr.map_err(|e| Error::Html(e.to_string()))?;
        let key = attr.key.as_ref().to_string();
        let value = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0).map_err(|e| Error::Html(e.to_string()))?.into_owned();
        attrs.push((key.into(), value.into()));
    }
    Ok(Element { tag: tag.into(), attrs, children: Vec::new() })
}

pub fn parse(source: &str) -> Result<Vec<Element>, Error> {
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<Element> = Vec::new();
    let mut roots = Vec::new();
    loop {
        match reader.read_event().map_err(|e| Error::Html(e.to_string()))? {
            Event::Start(start) => stack.push(element(&start)?),
            Event::Empty(start) => {
                let done = element(&start)?;
                match stack.last_mut() {
                    Some(parent) => parent.children.push(Content::Element(done)),
                    None => roots.push(done),
                }
            }
            Event::End(end) => {
                let Some(done) = stack.pop() else { return Err(Error::Html("unexpected closing tag".into())) };
                if &*done.tag != end.name().as_ref() {
                    return Err(Error::Html(format!("<{}> closed by </{}>", done.tag, end.name().as_ref())));
                }
                match stack.last_mut() {
                    Some(parent) => parent.children.push(Content::Element(done)),
                    None => roots.push(done),
                }
            }
            Event::Text(text) => {
                let text = text.xml_content(quick_xml::XmlVersion::Implicit1_0);
                let text = collapse(&text);
                if let (Some(parent), false) = (stack.last_mut(), text.is_empty()) {
                    parent.children.push(Content::Text(text));
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if let Some(open) = stack.last() {
        return Err(Error::Html(format!("<{}> is never closed", open.tag)));
    }
    Ok(roots)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_elements_html_attributes_and_collapsed_text() {
        let roots = parse("<ui-window title=\"T\" draggable><p name=\"info\">  two\n  words </p><ui-button/></ui-window>").unwrap();
        let window = &roots[0];
        assert_eq!(&*window.tag, "ui-window");
        assert_eq!(window.attr("title"), Some("T"));
        assert!(window.has_attr("draggable"));
        let p = window.elements().next().unwrap();
        assert_eq!((p.attr("name"), p.text().as_str()), (Some("info"), "two words"));
        assert_eq!(window.elements().count(), 2);
    }

    #[test]
    fn rejects_mismatched_and_unclosed_tags() {
        assert!(parse("<div><p></div>").is_err());
        assert!(parse("<div>").is_err());
    }
}
