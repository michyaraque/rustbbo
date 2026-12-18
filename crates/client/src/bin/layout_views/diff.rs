use ui::layout::Node;

fn fields(n: &Node) -> Vec<(&'static str, String)> {
    let mut vars: Vec<_> = n.vars.iter().collect();
    vars.sort();
    vec![
        ("kind", format!("{:?}", n.kind)),
        ("name", format!("{:?}", n.name)),
        ("rect", format!("{:?}", n.rect)),
        ("params", format!("{:#x}", n.params)),
        ("style", n.style.to_string()),
        ("visible", n.visible.to_string()),
        ("caption", format!("{:?}", n.caption)),
        ("color", format!("{:?}/{}", n.color, n.alpha)),
        ("vars", format!("{vars:?}")),
        ("tags", format!("{:?}", n.tags)),
        ("dynamic", format!("{:?}", n.dynamic)),
        ("blend", n.blend.to_bits().to_string()),
        ("background", n.background.to_string()),
        ("clipping", n.clipping.to_string()),
        ("state", format!("{:?}", n.state)),
        ("scroll", format!("{} {} {}", n.scroll, n.extent, n.scrolled)),
        ("items", format!("{:?}", n.items)),
        ("selection", format!("{:?}", n.selection)),
        ("limits", format!("{:?} {:?}", n.width_limits, n.height_limits)),
        ("margins", format!("{:?}", n.margins)),
    ]
}

pub fn first(a: &Node, b: &Node, path: &str) -> Option<String> {
    let here = format!("{path}/{}:{}", a.kind, a.name);
    for ((field, x), (_, y)) in fields(a).into_iter().zip(fields(b)) {
        if x != y {
            return Some(format!("{here} {field}: {x} != {y}"));
        }
    }
    if a.children.len() != b.children.len() {
        return Some(format!("{here} children: {} != {}", a.children.len(), b.children.len()));
    }
    a.children.iter().zip(&b.children).enumerate().find_map(|(i, (x, y))| first(x, y, &format!("{here}[{i}]")))
}
