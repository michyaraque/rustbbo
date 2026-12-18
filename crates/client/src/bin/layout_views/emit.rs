use std::fmt::Write;

use ahash::AHashMap;

use ui::layout::Node;
use ui::param::{self, INPUT_PROCESSOR};

const FLAGS: [&str; 27] = [
    "input_event_processor",
    "route_input_events_to_parent",
    "observe_parent_input_events",
    "internal_event_handling",
    "use_parent_graphic_context",
    "bound_to_parent_rect",
    "relative_horizontal_scale_move",
    "relative_horizontal_scale_strech",
    "relative_horizontal_scale_center",
    "relative_vertical_scale_move",
    "relative_vertical_scale_strech",
    "relative_vertical_scale_center",
    "expand_to_accommodate_children",
    "resize_to_accommodate_children",
    "mouse_dragging_target",
    "mouse_dragging_trigger",
    "mouse_scaling_target",
    "horizontal_mouse_scaling_trigger",
    "vertical_mouse_scaling_trigger",
    "on_resize_align_right",
    "on_resize_align_center",
    "on_resize_align_bottom",
    "on_resize_align_middle",
    "reflect_horizontal_resize_to_parent",
    "reflect_vertical_resize_to_parent",
    "force_clipping",
    "inherit_caption",
];

pub const ABSOLUTE: &str = "absolute";

pub struct View {
    pub html: String,
    pub atoms: Vec<(String, String)>,
    pub locals: Vec<String>,
}

pub fn atom(declaration: &str) -> Option<String> {
    let (property, value) = declaration.split_once(": ")?;
    let plain = |v: &str| v.replace('_', "-");
    Some(match (property, value) {
        ("--skin-style", "-1") => "skin-inherit".into(),
        ("--skin-style", n) => format!("skin-{n}"),
        ("--text-style", style) => plain(style),
        ("white-space", "normal") => "wrap".into(),
        ("white-space", "nowrap") => "nowrap".into(),
        ("font-weight", "bold") => "weight-bold".into(),
        ("font-weight", "normal") => "weight-normal".into(),
        ("font-style", "italic") => "italic".into(),
        ("text-decoration", "underline") => "underline".into(),
        ("overflow", "visible") => "overflow-visible".into(),
        ("--background", "true") => "fill".into(),
        ("--dynamic-style", style) => format!("dynamic-{}", plain(style)),
        _ => return None,
    })
}

#[derive(Default)]
struct Classes {
    rules: Vec<(String, Vec<String>)>,
}

impl Classes {
    fn class(&mut self, base: &str, declarations: Vec<String>) -> String {
        if let Some((name, _)) = self.rules.iter().find(|(_, d)| *d == declarations) {
            return name.clone();
        }
        let taken = |name: &str| self.rules.iter().any(|(n, _)| n == name);
        let mut name = base.to_string();
        let mut n = 2;
        while taken(&name) {
            name = format!("{base}-{n}");
            n += 1;
        }
        self.rules.push((name.clone(), declarations));
        name
    }
}

pub fn params(flags: u32) -> Vec<String> {
    let mut named: Vec<(&str, u32)> = FLAGS.iter().map(|n| (*n, param::named(n))).collect();
    named.sort_by_key(|(n, bits)| (std::cmp::Reverse(bits.count_ones()), FLAGS.iter().position(|f| f == n)));
    let mut rest = flags;
    let mut out = Vec::new();
    for (name, bits) in named {
        if bits & flags == bits && bits & rest != 0 {
            out.push(name.to_string());
            rest &= !bits;
        }
    }
    if rest != 0 {
        out.push(format!("0x{rest:x}"));
    }
    out
}

fn implicit_params(node: &Node) -> u32 {
    if &*node.kind == "frame" || !node.name.is_empty() { INPUT_PROCESSOR } else { 0 }
}

const FIELDS: [&str; 4] = ["input", "password", "checkbox", "radiobutton"];
const IMAGES: [&str; 2] = ["static_bitmap", "bitmap"];

fn tag(kind: &str) -> (String, Option<&'static str>) {
    if let Some((html, kind_type)) = markup::tags::html(kind) {
        return (html.into(), kind_type);
    }
    let name = match kind {
        "frame" => "ui-window".into(),
        "container" => "div".into(),
        "text" => "span".into(),
        k => format!("ui-{}", k.replace('_', "-")),
    };
    (name, None)
}

fn escape(text: &str, attribute: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '\t' => out.push_str("&#9;"),
            c => out.push(c),
        }
    }
    out
}

fn collapsed(text: &str) -> bool {
    text.split_whitespace().collect::<Vec<_>>().join(" ") == text
}

fn css_token(value: &str) -> bool {
    !value.is_empty() && !value.contains([';', '{', '}', '"', '\'', '(', ')']) && value.trim() == value
}

fn text_declaration(key: &str, value: &str) -> Option<String> {
    fn hex6(v: &str) -> Option<&str> {
        v.strip_prefix("0x").filter(|h| h.len() == 6 && h.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)))
    }
    let integer = |v: &str| v.parse::<u32>().ok().filter(|n| n.to_string() == v);
    Some(match (key, value) {
        ("text_style", v) if css_token(v) && !v.contains(' ') => format!("--text-style: {v}"),
        ("text_color", v) => format!("color: #{}", hex6(v)?),
        ("font_face", v) if css_token(v) => format!("font-family: {v}"),
        ("font_size", v) => format!("font-size: {}px", integer(v)?),
        ("word_wrap", "true") => "white-space: normal".into(),
        ("word_wrap", "false") => "white-space: nowrap".into(),
        ("bold", "true") => "font-weight: bold".into(),
        ("bold", "false") => "font-weight: normal".into(),
        ("italic", "true") => "font-style: italic".into(),
        ("underline", "true") => "text-decoration: underline".into(),
        _ => return None,
    })
}

fn look(node: &Node) -> (Vec<String>, Vec<(String, String)>) {
    let mut declarations = Vec::new();
    if node.style != 0 {
        declarations.push(format!("--skin-style: {}", node.style));
    }
    let rgba = |c: u32| format!("#{:06x}{:02x}", c, node.alpha);
    match (node.color, node.background) {
        (Some(c), true) => declarations.push(format!("background-color: {}", rgba(c))),
        (Some(c), false) => declarations.push(format!("--color: {}", rgba(c))),
        (None, true) => declarations.push("--background: true".into()),
        (None, false) => {}
    }
    if node.blend != 1.0 {
        declarations.push(format!("opacity: {}", node.blend));
    }
    if !node.clipping {
        declarations.push("overflow: visible".into());
    }
    if let Some(dynamic) = node.dynamic {
        declarations.push(format!("--dynamic-style: {}", dynamic.name()));
    }
    let mut from_vars = [0; 4];
    for (index, key) in ["margin_left", "margin_top", "margin_right", "margin_bottom"].into_iter().enumerate() {
        if let Some(value) = node.var(key).and_then(|v| v.parse::<i32>().ok()) {
            from_vars[index] = value;
        }
    }
    if node.margins != from_vars {
        let [l, t, r, b] = node.margins;
        let px = |v: i32| if v == 0 { "0".to_string() } else { format!("{v}px") };
        declarations.push(format!("margin: {} {} {} {}", px(t), px(r), px(b), px(l)));
    }
    let mut vars: Vec<(String, String)> = node.vars.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    vars.sort();
    let mut attributes = Vec::new();
    for (key, value) in vars {
        match text_declaration(&key, &value) {
            Some(declaration) => declarations.push(declaration),
            None => attributes.push((key, value)),
        }
    }
    (declarations, attributes)
}

fn class_base(node: &Node) -> String {
    node.kind.replace('_', "-")
}

fn placement(node: &Node) -> Vec<String> {
    let r = node.rect;
    let mut parts = Vec::new();
    if r.x != 0 {
        parts.push(format!("left: {}px", r.x));
    }
    if r.y != 0 {
        parts.push(format!("top: {}px", r.y));
    }
    parts.push(format!("width: {}", px(r.w)));
    parts.push(format!("height: {}", px(r.h)));
    let limits = [
        ("min-width", node.width_limits.0),
        ("max-width", node.width_limits.1),
        ("min-height", node.height_limits.0),
        ("max-height", node.height_limits.1),
    ];
    for (property, value) in limits {
        if value != 0 {
            parts.push(format!("{property}: {value}px"));
        }
    }
    parts
}

fn px(value: i32) -> String {
    if value == 0 { "0".into() } else { format!("{value}px") }
}

type Pairs = Vec<(String, String)>;

fn split(node: &Node) -> (Pairs, Vec<String>, Pairs) {
    let (declarations, vars) = look(node);
    let mut atoms = Vec::new();
    let mut rest = Vec::new();
    for declaration in declarations {
        match atom(&declaration) {
            Some(name) => atoms.push((name, declaration)),
            None => rest.push(declaration),
        }
    }
    (atoms, rest, vars)
}

fn token(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[derive(Default)]
struct Context {
    names: AHashMap<String, usize>,
    looks: AHashMap<Vec<String>, usize>,
    shared: Classes,
    refs: AHashMap<String, usize>,
    atoms: Vec<(String, String)>,
    rules: Vec<(String, Vec<String>)>,
}

impl Context {
    fn count(&mut self, node: &Node) {
        *self.names.entry(node.name.to_string()).or_default() += 1;
        let (_, rest, _) = split(node);
        if !rest.is_empty() {
            *self.looks.entry(rest).or_default() += 1;
        }
        node.children.iter().for_each(|c| self.count(c));
    }

    fn unique(&self, node: &Node) -> bool {
        token(&node.name) && self.names.get(&*node.name) == Some(&1)
    }

    fn selector(&mut self, node: &Node, names: &mut Vec<String>) -> String {
        if self.unique(node) {
            return format!("#{}", node.name);
        }
        let base = node.kind.replace('_', "-");
        let n = self.refs.entry(base.clone()).or_default();
        *n += 1;
        let class = format!("{base}{n}");
        names.push(class.clone());
        format!(".{class}")
    }
}

fn element(node: &Node, depth: usize, root: bool, cx: &mut Context, out: &mut String) {
    let indent = "  ".repeat(depth);
    let (name, kind_type) = tag(&node.kind);
    let mut attrs: Vec<(String, String)> = Vec::new();
    if let Some(kind_type) = kind_type {
        attrs.push(("type".into(), kind_type.into()));
    }
    if root {
        attrs.push(("theme".into(), "classic".into()));
    }
    let mut names = if root { vec![ABSOLUTE.to_string()] } else { Vec::new() };
    let unique = cx.unique(node);
    if !node.name.is_empty() {
        attrs.push((if unique { "id" } else { "name" }.into(), node.name.to_string()));
    }
    let (atoms, rest, mut vars) = split(node);
    let frame = &*node.kind == "frame";
    let lift = |vars: &mut Pairs, key: &str| vars.iter().position(|(k, _)| k == key).map(|at| vars.remove(at).1);
    if IMAGES.contains(&&*node.kind)
        && let Some(src) = lift(&mut vars, "asset_uri")
    {
        attrs.push(("src".into(), src));
    }
    if !frame && let Some(tip) = lift(&mut vars, ui::layout::TOOL_TIP_CAPTION) {
        attrs.push(("title".into(), tip));
    }
    for (atom, declaration) in atoms {
        if !cx.atoms.iter().any(|(n, _)| *n == atom) {
            cx.atoms.push((atom.clone(), declaration));
        }
        names.push(atom);
    }
    let mut own = placement(node);
    if !rest.is_empty() {
        if cx.looks.get(&rest).copied().unwrap_or(0) > 1 {
            names.push(cx.shared.class(&class_base(node), rest));
        } else {
            own.extend(rest);
        }
    }
    let selector = cx.selector(node, &mut names);
    cx.rules.push((selector, own));
    if !names.is_empty() {
        attrs.push(("class".into(), names.join(" ")));
    }
    if !node.tags.is_empty() {
        attrs.push(("tags".into(), node.tags.join(",")));
    }
    if node.params != implicit_params(node) {
        attrs.push(("params".into(), params(node.params).join(" ")));
    }
    if !node.visible {
        attrs.push(("hidden".into(), String::new()));
    }
    let field = FIELDS.contains(&&*node.kind);
    let inline_caption = !frame && !field && collapsed(&node.caption);
    if !node.caption.is_empty() && !inline_caption {
        let key = match (frame, field, collapsed(&node.caption)) {
            (true, _, true) => "title",
            (_, true, _) => "value",
            _ => "caption",
        };
        attrs.push((key.into(), node.caption.clone()));
    }
    attrs.extend(vars);
    let _ = write!(out, "{indent}<{name}");
    for (key, value) in &attrs {
        match key.as_str() {
            "hidden" => {
                let _ = write!(out, " hidden");
            }
            _ => {
                let _ = write!(out, " {key}=\"{}\"", escape(value, true));
            }
        }
    }
    let caption = (inline_caption && !node.caption.is_empty()).then(|| escape(&node.caption, false));
    if node.children.is_empty() && node.items.is_empty() {
        match caption {
            Some(text) => {
                let _ = writeln!(out, ">{text}</{name}>");
            }
            None => {
                let _ = writeln!(out, "/>");
            }
        }
        return;
    }
    let _ = writeln!(out, ">");
    if let Some(text) = caption {
        let _ = writeln!(out, "{indent}  {text}");
    }
    for item in &node.items {
        let _ = writeln!(out, "{indent}  <option>{}</option>", escape(item, false));
    }
    for child in &node.children {
        element(child, depth + 1, false, cx, out);
    }
    let _ = writeln!(out, "{indent}</{name}>");
}

fn block(css: &mut String, selector: &str, declarations: &[String]) {
    if !css.is_empty() {
        css.push('\n');
    }
    let _ = writeln!(css, "{selector} {{");
    for declaration in declarations {
        let _ = writeln!(css, "  {declaration};");
    }
    css.push_str("}\n");
}

pub fn view(root: &Node) -> View {
    let mut cx = Context::default();
    cx.count(root);
    let mut html = String::new();
    element(root, 0, true, &mut cx, &mut html);
    let mut css = String::new();
    for (name, declarations) in &cx.shared.rules {
        block(&mut css, &format!(".{name}"), declarations);
    }
    for (selector, declarations) in &cx.rules {
        block(&mut css, selector, declarations);
    }
    let html = format!("{html}\n<style>\n{css}</style>\n");
    let mut locals: Vec<String> = cx.shared.rules.iter().map(|(n, _)| n.clone()).collect();
    locals.extend(cx.rules.iter().filter_map(|(s, _)| s.strip_prefix('.').map(str::to_string)));
    View { html, atoms: cx.atoms, locals }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decomposes_params_into_reference_names_with_a_raw_remainder() {
        assert_eq!(params(17), ["input_event_processor", "use_parent_graphic_context"]);
        assert_eq!(params(192 | 16), ["relative_horizontal_scale_center", "use_parent_graphic_context"]);
        assert_eq!(params(16384 | 16), ["use_parent_graphic_context", "0x4000"]);
    }

    #[test]
    fn maps_exact_text_vars_to_css_and_keeps_the_rest_as_attributes() {
        assert_eq!(text_declaration("text_color", "0xffffff").as_deref(), Some("color: #ffffff"));
        assert_eq!(text_declaration("text_color", "0xff565951"), None);
        assert_eq!(text_declaration("font_size", "011"), None);
        assert_eq!(text_declaration("word_wrap", "true").as_deref(), Some("white-space: normal"));
    }
}
