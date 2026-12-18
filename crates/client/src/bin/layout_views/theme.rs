use std::fmt::Write;

use client::views::view_name;
use ui::dom::{self, Element};
use ui::layout::{Layout, Node};
use ui::skin::{Description, Descriptions, Skin};

use crate::emit;

const EXTRAS: [&str; 4] = ["treshold", "background", "height_min", "height_max"];

fn rule(out: &mut String, selector: &str, declarations: &[String]) {
    let _ = writeln!(out, "{selector} {{");
    for declaration in declarations {
        let _ = writeln!(out, "  {declaration};");
    }
    out.push_str("}\n\n");
}

fn windows<'a>(e: &'a Element, out: &mut Vec<&'a Element>) {
    if e.name == "window" && e.attr("type").is_some() {
        out.push(e);
    }
    e.children.iter().for_each(|c| windows(c, out));
}

pub fn elements(xml: &str) -> String {
    let root = dom::parse(xml).expect("element descriptions");
    let mut found = Vec::new();
    windows(&root, &mut found);
    let mut out = String::new();
    for w in found {
        let kind = w.attr("type").unwrap_or_default().replace('_', "-");
        let style = w.num("style").unwrap_or(0);
        let mut declarations = Vec::new();
        if let Some(intent) = w.attr("intent") {
            declarations.push(format!("--intent: \"{intent}\""));
        }
        if let Some(renderer) = w.attr("renderer").filter(|r| *r != "skin") {
            declarations.push(format!("--renderer: {renderer}"));
        }
        if let Some(asset) = w.attr("asset") {
            declarations.push(format!("--skin: {}", view_name(asset)));
        }
        if let Some(layout) = w.attr("window_layout") {
            declarations.push(format!("--control: {}", view_name(layout)));
        }
        if let Some(layout) = w.attr("layout") {
            declarations.push(format!("--layout: {layout}"));
        }
        if let Some(c) = w.num("color") {
            declarations.push(format!("--color: #{:06x}{:02x}", c & 0xFF_FFFF, (c >> 24) & 0xFF));
        }
        for extra in EXTRAS {
            if let Some(value) = w.attr(extra) {
                declarations.push(format!("--{}: {value}", extra.replace('_', "-")));
            }
        }
        for state in w.child("states").into_iter().flat_map(|s| s.children_named("state")) {
            if let (Some(name), Some(layout), Some(template)) = (state.attr("name"), state.attr("layout"), state.attr("template")) {
                declarations.push(format!("--state-{name}: {layout} {template}"));
            }
        }
        rule(&mut out, &format!("ui-{kind}.style-{style}"), &declarations);
    }
    out.truncate(out.trim_end().len() + 1);
    out
}

pub fn normalized(descriptions: &Descriptions) -> Descriptions {
    let mut out = Descriptions::default();
    for (kind, style, d) in descriptions.entries() {
        let asset = if d.asset.is_empty() { String::new() } else { view_name(&d.asset) };
        let description = Description { asset: asset.into(), window_layout: d.window_layout.as_deref().map(|w| view_name(w).into()), ..d.clone() };
        out.insert(kind, style, description);
    }
    out
}

fn px(value: i32) -> String {
    if value == 0 { "0".into() } else { format!("{value}px") }
}

fn unique<'a>(names: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen: Vec<&str> = Vec::new();
    for name in names {
        if !seen.contains(&name) {
            seen.push(name);
        }
    }
    seen
}

pub fn skin(xml: &str) -> String {
    let root = dom::parse(xml).expect("skin");
    let skin = Skin::parse(xml).expect("skin");
    let mut out = String::new();
    for (name, layout, template) in &skin.states {
        rule(&mut out, &format!("state.{name}"), &[format!("--layout: {layout}"), format!("--template: {template}")]);
    }
    let layouts = root.child("layouts").into_iter().flat_map(|l| l.children_named("layout")).filter_map(|l| l.attr("name"));
    for name in unique(layouts) {
        let Some(layout) = skin.layouts.get(name) else { continue };
        rule(&mut out, &format!("layout.{name}"), &[]);
        for e in &layout.entities {
            let r = e.region;
            let mut declarations = Vec::new();
            if r.x != 0 {
                declarations.push(format!("left: {}", px(r.x)));
            }
            if r.y != 0 {
                declarations.push(format!("top: {}", px(r.y)));
            }
            declarations.push(format!("width: {}", px(r.w)));
            declarations.push(format!("height: {}", px(r.h)));
            for (axis, scale) in [("horizontal", e.horizontal), ("vertical", e.vertical)] {
                if scale != ui::skin::Scale::Fixed {
                    declarations.push(format!("--{axis}: {}", scale.name()));
                }
            }
            if !e.colorize {
                declarations.push("--colorize: false".into());
            }
            rule(&mut out, &format!("layout.{name} .{}", e.name), &declarations);
        }
    }
    let templates: Vec<&Element> = root.child("templates").into_iter().flat_map(|t| t.children_named("template")).collect();
    for name in unique(templates.iter().filter_map(|t| t.attr("name"))) {
        let Some(template) = skin.templates.get(name) else { continue };
        let image: Vec<String> = (!template.asset.is_empty()).then(|| format!("--image: {}", template.asset)).into_iter().collect();
        rule(&mut out, &format!("template.{name}"), &image);
        let order = templates
            .iter()
            .rev()
            .find(|t| t.attr("name") == Some(name))
            .into_iter()
            .flat_map(|t| t.child("entities"))
            .flat_map(|e| e.children_named("entity"))
            .filter_map(|e| e.attr("name"));
        for entity in unique(order) {
            let Some(r) = template.sources.get(entity) else { continue };
            rule(&mut out, &format!("template.{name} .{entity}"), &[format!("--source: {} {} {} {}", px(r.x), px(r.y), px(r.w), px(r.h))]);
        }
    }
    out.truncate(out.trim_end().len() + 1);
    out
}

pub fn control(xml: &str) -> (emit::View, Node) {
    let (size, nodes) = Layout::nodes(xml).expect("control layout");
    let root = Node { rect: size, children: nodes, ..Node::default() };
    (emit::view(&root), root)
}
