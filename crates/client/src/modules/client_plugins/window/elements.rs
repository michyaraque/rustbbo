//! The elements every view of a plugin is made of.

use markup::html::Element;

use super::names::Name;

pub fn element(tag: &str, class: &str) -> Element {
    Element::new(tag).with("class", class)
}

pub fn named(element: Element, name: Name) -> Element {
    element.with("id", name.to_string())
}

pub fn sized(element: Element, (width, height): (i32, i32)) -> Element {
    element.with("style", format!("width: {width}px; height: {height}px"))
}

pub fn wide(element: Element, width: i32) -> Element {
    element.with("style", format!("width: {width}px"))
}

/// The label of a control, which takes what the control leaves.
pub fn name_of(label: &str) -> Element {
    element("p", "name share skin-3 weight-bold wrap").saying(label)
}

pub fn shape(name: &str, class: &str, radius: &str, stroke: &str, thickness: &str) -> Element {
    let shape = element("ui-shape", class).with("name", name);
    let vars =
        [("shape", "round_rectangle"), ("radius", radius), ("stroke_color", stroke), ("stroke_thickness", thickness), ("params", "")];
    vars.into_iter().fold(shape, |shape, (name, value)| shape.with(name, value))
}

pub fn section(title: &str) -> Element {
    element("div", "section").holding([element("span", "heading skin-3 weight-bold").saying(title), element("div", "rule")])
}

pub fn style(css: &str) -> Element {
    Element::new("style").saying(css)
}
