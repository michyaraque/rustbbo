use ui::skin::Descriptions;

use crate::Error;
use crate::html::Element;

pub const PREFIX: &str = "ui-";
const STRUCTURE: [&str; 7] = ["div", "section", "header", "footer", "main", "nav", "article"];
const TEXT: [&str; 9] = ["p", "span", "h1", "h2", "h3", "h4", "h5", "h6", "strong"];
const HTML: [(&str, Option<&str>, &str); 10] = [
    ("img", None, "static_bitmap"),
    ("canvas", None, "bitmap"),
    ("button", None, "button"),
    ("a", None, "link"),
    ("label", None, "label"),
    ("select", None, "dropmenu"),
    ("input", Some("password"), "password"),
    ("input", Some("checkbox"), "checkbox"),
    ("input", Some("radio"), "radiobutton"),
    ("input", None, "input"),
];
const NATIVE: [&str; 47] = [
    "background",
    "bitmap",
    "border",
    "boxsizer",
    "bubble",
    "button",
    "button_group_center",
    "button_group_left",
    "button_group_right",
    "button_thick",
    "checkbox",
    "closebutton",
    "container",
    "container_button",
    "display_object_wrapper",
    "droplist",
    "dropmenu",
    "formatted_text",
    "frame",
    "gradient",
    "html",
    "icon",
    "iconbutton",
    "input",
    "itemgrid_vertical",
    "itemlist",
    "itemlist_horizontal",
    "itemlist_vertical",
    "label",
    "link",
    "password",
    "radiobutton",
    "region",
    "scrollable_itemgrid_vertical",
    "scrollable_itemlist_vertical",
    "scrollbar_horizontal",
    "scrollbar_vertical",
    "selector",
    "selector_list",
    "shape",
    "static_bitmap",
    "tab_button",
    "tab_container_button",
    "tab_context",
    "tab_selector",
    "text",
    "widget",
];
const ALIASES: [(&str, &str); 1] = [("window", "frame")];

pub fn html(kind: &str) -> Option<(&'static str, Option<&'static str>)> {
    HTML.iter().find(|(_, _, k)| *k == kind).map(|(tag, kind_type, _)| (*tag, *kind_type))
}

pub fn kind(element: &Element, descriptions: &Descriptions) -> Result<String, Error> {
    let tag = &*element.tag;
    if STRUCTURE.contains(&tag) {
        return Ok("container".into());
    }
    if TEXT.contains(&tag) {
        return Ok("text".into());
    }
    if let Some(input) = HTML.iter().find(|(t, _, _)| *t == tag) {
        let wanted = element.attr("type").filter(|t| *t != "text");
        return HTML
            .iter()
            .find(|(t, kind_type, _)| *t == tag && *kind_type == wanted)
            .map(|(_, _, kind)| (*kind).to_string())
            .ok_or_else(|| Error::Html(format!("<{} type=\"{}\"> is not supported", input.0, wanted.unwrap_or_default())));
    }
    let Some(widget) = tag.strip_prefix(PREFIX) else { return Err(Error::UnknownTag(tag.into())) };
    let widget = widget.replace('-', "_");
    let widget = ALIASES.iter().find(|(a, _)| *a == widget).map_or(widget.clone(), |(_, k)| (*k).to_string());
    if let Some((html, kind_type)) = html(&widget) {
        let attribute = kind_type.map(|t| format!(" type=\"{t}\"")).unwrap_or_default();
        return Err(Error::Html(format!("write <{html}{attribute}> instead of <{tag}>")));
    }
    if NATIVE.contains(&widget.as_str()) || descriptions.has_kind(&widget) {
        Ok(widget)
    } else {
        Err(Error::UnknownTag(tag.into()))
    }
}

pub fn is_text(kind: &str) -> bool {
    matches!(kind, "text" | "label")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(html: &str) -> Element {
        crate::html::parse(html).unwrap().remove(0)
    }

    #[test]
    fn maps_html_elements_structure_text_and_theme_widgets() {
        let descriptions =
            Descriptions::parse("<windows><window type=\"button_thick\" style=\"0\" renderer=\"skin\" asset=\"a\"/><window type=\"frame\" style=\"0\"/></windows>").unwrap();
        let kind = |html: &str| kind(&element(html), &descriptions);
        assert_eq!(kind("<footer/>").unwrap(), "container");
        assert_eq!(kind("<p/>").unwrap(), "text");
        assert_eq!(kind("<img/>").unwrap(), "static_bitmap");
        assert_eq!(kind("<canvas/>").unwrap(), "bitmap");
        assert_eq!(kind("<select/>").unwrap(), "dropmenu");
        assert_eq!(kind("<input/>").unwrap(), "input");
        assert_eq!(kind("<input type=\"text\"/>").unwrap(), "input");
        assert_eq!(kind("<input type=\"checkbox\"/>").unwrap(), "checkbox");
        assert_eq!(kind("<input type=\"radio\"/>").unwrap(), "radiobutton");
        assert_eq!(kind("<ui-button-thick/>").unwrap(), "button_thick");
        assert_eq!(kind("<ui-window/>").unwrap(), "frame");
        assert_eq!(kind("<ui-border/>").unwrap(), "border");
        assert!(kind("<ui-static-bitmap/>").is_err());
        assert!(kind("<ui-checkbox/>").is_err());
        assert!(kind("<input type=\"range\"/>").is_err());
        assert!(kind("<ui-rocket/>").is_err());
        assert!(kind("<table/>").is_err());
    }
}
