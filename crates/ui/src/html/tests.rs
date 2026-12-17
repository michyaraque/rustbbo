use super::*;

const CSS: &str = "h1 {\n    font-weight: bold;\n    font-size: 23px;\n    color: #fc6204;\n}\n\np {\n    font-size: 12px;\n}\n\na {\n    font-weight: bold;\n    color: #fc6204;\n    text-decoration: underline;\n}\n\n.bullet-item {\n    margin-left: 7px;\n    text-indent: -7px;\n}";

fn base() -> RunStyle {
    RunStyle {
        bold: false,
        italic: false,
        underline: false,
        color: 0,
        href: None,
        css_class: None,
        font_family: "Ubuntu".into(),
        font_size: 11.0,
        leading: 0.0,
    }
}

#[test]
fn style_sheets_keep_camel_cased_properties_per_selector() {
    let sheet = StyleSheet::parse(CSS);
    assert_eq!(sheet.property("h1", "fontSize"), Some("23px"));
    assert_eq!(sheet.property("a", "textDecoration"), Some("underline"));
    assert_eq!(sheet.property(".bullet-item", "textIndent"), Some("-7px"));
    assert_eq!(sheet.property("p", "color"), None);
}

#[test]
fn styled_block_tags_and_paragraphs_close_with_a_line_break() {
    let sheet = StyleSheet::parse(CSS);
    let parsed = parse("<h1>Title</h1><p>Body &amp; more</p><b>x</b>", Some(&sheet));
    assert_eq!(parsed.text, "Title\nBody & more\nx");
    assert!(parsed.has_formatting);
    let unstyled = parse("<h1>Title</h1>x", None);
    assert_eq!(unstyled.text, "Titlex");
}

#[test]
fn runs_resolve_their_style_from_tags_classes_and_the_sheet() {
    let sheet = StyleSheet::parse(CSS);
    let parsed = parse("<h1>T</h1><p class=\"bullet-item\">b <a href=\"event:habbopages/x\">go</a></p>", Some(&sheet));
    let runs = resolve(&parsed, &base(), Some(&sheet));
    let title = &runs[0].style;
    assert!(title.bold);
    assert_eq!((title.font_size, title.color), (23.0, 0xFC6204));
    let body = runs.iter().find(|r| r.text == "b ").unwrap();
    assert_eq!(body.style.font_size, 12.0);
    assert_eq!(body.style.css_class.as_deref(), Some("bullet-item"));
    let link = runs.iter().find(|r| r.text == "go").unwrap();
    assert_eq!(link.style.href.as_deref(), Some("habbopages/x"));
    assert!(link.style.underline && link.style.bold);
    assert_eq!(parsed.links, vec![Link { start: 4, end: 6, href: "habbopages/x".into() }]);
}

#[test]
fn a_stray_angle_bracket_opens_a_tag_up_to_the_next_closing_bracket() {
    let parsed = parse("a < b<br/>c<x>d</x>", None);
    assert_eq!(parsed.text, "a cd");
    assert_eq!(resolve(&parsed, &base(), None)[1].style.bold, true);
    assert_eq!(parse("x<>y < z", None).text, "x>y  z");
}

#[test]
fn font_colors_and_images_are_read_from_their_attributes() {
    let parsed = parse("<font color='#00ff00'>g</font><img src=\"i.png\" width=\"10\" align=\"right\"/>", None);
    let runs = resolve(&parsed, &base(), None);
    assert_eq!(runs[0].style.color, 0x00FF00);
    let image = &parsed.images[0];
    assert_eq!((image.src.as_str(), image.width, image.height, image.align_right, image.hspace), ("i.png", Some(10.0), None, true, 8.0));
}

#[test]
fn pixel_values_accept_an_optional_unit() {
    assert_eq!(pixel_value(" 12px "), Some(12.0));
    assert_eq!(pixel_value("1.5"), Some(1.5));
    assert_eq!(pixel_value("-7PX"), Some(-7.0));
    assert_eq!(pixel_value("12em"), None);
}
