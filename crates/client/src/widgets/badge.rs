use ui::layout::Node;

const TYPE: &str = "badge_image";
const NAMESPACE: &str = "badge_image:";
const WIDGET_TYPE: &str = "widget_type";
const KIND: &str = "type";
const CODE: &str = "badge_id";
const PERK: &str = "perk";
const ASSET: &str = "asset_uri";

pub fn show(node: &mut Node, code: &str) {
    let album = if node.var(KIND) == Some(PERK) { "perk" } else { "album1584" };
    let uri = if code.is_empty() { String::new() } else { format!("${{image.library.url}}{album}/{code}.png") };
    node.vars.insert(ASSET.into(), uri.into());
}

pub fn build(node: &mut Node) {
    node.children.iter_mut().for_each(build);
    if node.var(WIDGET_TYPE) != Some(TYPE) {
        return;
    }
    node.kind = "static_bitmap".into();
    let own: Vec<(Box<str>, Box<str>)> =
        node.vars.iter().filter_map(|(key, value)| Some((key.strip_prefix(NAMESPACE)?.into(), value.clone()))).collect();
    node.vars.extend(own);
    let code = node.var(CODE).unwrap_or_default().to_owned();
    show(node, &code);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widget(vars: &[(&str, &str)]) -> Node {
        let all = [(WIDGET_TYPE, TYPE)].iter().chain(vars);
        Node { kind: "widget".into(), vars: all.map(|&(key, value)| (key.into(), value.into())).collect(), ..Node::default() }
    }

    #[test]
    fn badges_become_pictures_of_their_album() {
        let mut root = Node {
            children: vec![
                widget(&[("badge_image:badge_id", "TST1"), ("badge_image:greyscale", "true")]),
                widget(&[("badge_image:type", "perk")]),
            ],
            ..Node::default()
        };
        build(&mut root);
        assert_eq!(root.children[0].var(ASSET), Some("${image.library.url}album1584/TST1.png"));
        assert_eq!((&*root.children[0].kind, root.children[0].var("greyscale")), ("static_bitmap", Some("true")));
        assert_eq!(root.children[1].var(ASSET), Some(""));
        show(&mut root.children[1], "TRADE");
        assert_eq!(root.children[1].var(ASSET), Some("${image.library.url}perk/TRADE.png"));
    }
}
