use ui::skin::Descriptions;

use crate::Error;

pub const PREFIX: &str = "ui-";
const STRUCTURE: [&str; 7] = ["div", "section", "header", "footer", "main", "nav", "article"];
const TEXT: [&str; 10] = ["p", "span", "label", "h1", "h2", "h3", "h4", "h5", "h6", "strong"];
const BASIC: [&str; 6] = ["container", "text", "region", "background", "label", "border"];
const ALIASES: [(&str, &str); 1] = [("window", "frame")];

pub fn kind(tag: &str, descriptions: &Descriptions) -> Result<String, Error> {
    if STRUCTURE.contains(&tag) {
        return Ok("container".into());
    }
    if TEXT.contains(&tag) {
        return Ok("text".into());
    }
    let Some(widget) = tag.strip_prefix(PREFIX) else { return Err(Error::UnknownTag(tag.into())) };
    let widget = widget.replace('-', "_");
    let widget = ALIASES.iter().find(|(a, _)| *a == widget).map_or(widget.clone(), |(_, k)| (*k).to_string());
    if BASIC.contains(&widget.as_str()) || descriptions.get(&widget, 0).is_some() {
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

    #[test]
    fn maps_html_structure_text_and_theme_widgets() {
        let descriptions =
            Descriptions::parse("<windows><window type=\"button_thick\" style=\"0\" renderer=\"skin\" asset=\"a\"/><window type=\"frame\" style=\"0\"/></windows>").unwrap();
        assert_eq!(kind("footer", &descriptions).unwrap(), "container");
        assert_eq!(kind("p", &descriptions).unwrap(), "text");
        assert_eq!(kind("ui-button-thick", &descriptions).unwrap(), "button_thick");
        assert_eq!(kind("ui-window", &descriptions).unwrap(), "frame");
        assert_eq!(kind("ui-border", &descriptions).unwrap(), "border");
        assert!(kind("ui-rocket", &descriptions).is_err());
        assert!(kind("table", &descriptions).is_err());
    }
}
