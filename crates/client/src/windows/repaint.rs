use ui::layout::Node;

const FRAME: &str = "frame";
const RGB: u32 = 0xFF_FFFF;
const HEADERS: [u32; 5] = [0x0E3F52, 0x0F4052, 0x1F5D78, 0x235061, 0x2D2724];
const PALE_HEADER: u32 = 0x8899A2;
const EDGES: [u32; 5] = [0x2B7AA0, 0x376275, 0x3D6373, 0x486F81, 0x4E4844];
const EDGE_LIGHT: [u8; 3] = [0x29, 0x23, 0x23];
const NARROWEST_HEADER: i32 = 300;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Colors {
    pub frame: Option<u32>,
    pub header: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Header,
    Edge,
}

impl Part {
    fn of(node: &Node) -> Option<Self> {
        let color = node.color? & RGB;
        if node.rect.w < NARROWEST_HEADER {
            None
        } else if HEADERS.contains(&color) || (color == PALE_HEADER && node.background) {
            Some(Self::Header)
        } else {
            EDGES.contains(&color).then_some(Self::Edge)
        }
    }

    fn painted(self, color: u32) -> u32 {
        match self {
            Self::Header => color,
            Self::Edge => {
                let [_, r, g, b] = color.to_be_bytes();
                let [red, green, blue] = EDGE_LIGHT;
                u32::from_be_bytes([0, r.saturating_add(red), g.saturating_add(green), b.saturating_add(blue)])
            }
        }
    }
}

fn is_frame(node: &Node) -> bool {
    &*node.kind == FRAME
}

pub fn is_framed(root: &Node) -> bool {
    is_frame(root) || root.children.first().is_some_and(is_frame)
}

fn has_header(node: &Node) -> bool {
    Part::of(node).is_some() || node.children.iter().any(has_header)
}

fn paint_headers(node: &mut Node, color: u32) {
    if let Some(part) = Part::of(node) {
        node.colorize(part.painted(color));
    }
    node.children.iter_mut().for_each(|child| paint_headers(child, color));
}

impl Colors {
    pub fn paint(self, root: &Node) -> Option<Node> {
        let frame = self.frame.filter(|_| is_framed(root));
        let header = self.header.filter(|_| has_header(root));
        if frame.is_none() && header.is_none() {
            return None;
        }
        let mut root = root.clone();
        if let Some(color) = header {
            paint_headers(&mut root, color);
        }
        if let Some(color) = frame {
            let frame = if is_frame(&root) { Some(&mut root) } else { root.children.first_mut() };
            frame?.colorize(color);
        }
        Some(root)
    }
}

#[cfg(test)]
mod tests {
    use ui::skin::Rect;

    use super::*;

    fn area(color: u32, width: i32) -> Node {
        Node { rect: Rect::new(0, 0, width, 90), color: Some(color), background: true, ..Node::default() }
    }

    fn window(children: Vec<Node>) -> Node {
        Node { kind: FRAME.into(), color: Some(0x418DB0), children, ..Node::default() }
    }

    #[test]
    fn the_header_takes_the_colour_and_its_edge_a_lighter_one() {
        let edge = Node { children: vec![area(0x235061, 494)], ..area(0x486F81, 498) };
        let colors = Colors { frame: None, header: Some(0xF01000) };
        let root = colors.paint(&window(vec![edge])).unwrap();
        assert_eq!(root.color, Some(0x418DB0));
        assert_eq!(root.children[0].color, Some(0xFF3323));
        assert_eq!(root.children[0].children[0].color, Some(0xF01000));
    }

    #[test]
    fn the_frame_and_the_header_have_each_their_colour() {
        let colors = Colors { frame: Some(1), header: Some(2) };
        let root = colors.paint(&window(vec![area(0x0E3F52, 486)])).unwrap();
        assert_eq!((root.color, root.children[0].color), (Some(1), Some(2)));
    }

    #[test]
    fn what_is_not_a_header_stays() {
        let colors = Colors { frame: None, header: Some(2) };
        assert!(colors.paint(&window(vec![area(0x0E3F52, 40), area(0xFFFFFF, 486)])).is_none());
        let border = Node { background: false, ..area(PALE_HEADER, 340) };
        assert!(colors.paint(&window(vec![border])).is_none());
        assert!(Colors::default().paint(&window(vec![area(0x0E3F52, 486)])).is_none());
    }
}
