use ui::layout::Node;

const HEADER: &str = "quest_header_txt";
const TOP: i32 = 2;
const ROOM: i32 = 172;
const SIZES: [i32; 3] = [13, 12, 11];
const FONT_SIZE: &str = "font_size";
const ELLIPSIS: &str = "...";

#[derive(Debug, Default)]
pub struct TrackerTitle {
    full: String,
    name: String,
    fitted: Option<u64>,
}

fn write(header: &mut Node, text: &str, size: i32) {
    header.set_caption(text);
    header.vars.insert(FONT_SIZE.into(), size.to_string().into());
    header.rect.y = TOP + (SIZES[0] - size + 1) / 2;
}

fn shorten(header: &mut Node, fitting: &mut impl FnMut(&Node) -> i32) {
    let mut name = header.caption.clone();
    while fitting(header) > ROOM && name.pop().is_some() {
        header.set_caption(&format!("{}{ELLIPSIS}", name.trim_end()));
    }
}

impl TrackerTitle {
    pub fn tell(&mut self, full: String, name: String) {
        *self = Self { full, name, fitted: None };
    }

    pub fn fit(&mut self, root: &mut Node, fonts: u64, mut fitting: impl FnMut(&Node) -> i32) {
        if self.fitted.replace(fonts) == Some(fonts) {
            return;
        }
        let Some(header) = root.find_mut(HEADER) else { return };
        let written = std::iter::once((&self.full, SIZES[0])).chain(SIZES.map(|size| (&self.name, size)));
        for (text, size) in written {
            write(header, text, size);
            if fitting(header) <= ROOM {
                return;
            }
        }
        shorten(header, &mut fitting);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fitted(name: &str) -> (String, i32) {
        let mut root = Node { children: vec![Node { name: HEADER.into(), ..Node::default() }], ..Node::default() };
        let mut title = TrackerTitle::default();
        title.tell(format!("Quest: {name}"), name.into());
        let size = |node: &Node| node.var(FONT_SIZE).and_then(|size| size.parse::<i32>().ok()).unwrap_or_default();
        title.fit(&mut root, 1, |node| node.caption.chars().count() as i32 * size(node) / 2);
        let header = &root.children[0];
        (header.caption.clone(), size(header))
    }

    #[test]
    fn a_long_title_loses_its_label_then_shrinks_and_only_then_is_cut() {
        assert_eq!(fitted("Place an item"), ("Quest: Place an item".into(), 13));
        assert_eq!(fitted("A name of twenty letters"), ("A name of twenty letters".into(), 13));
        assert_eq!(fitted("A name of twenty eight chars"), ("A name of twenty eight chars".into(), 12));
        assert_eq!(fitted("A name so long that no size makes it fit"), ("A name so long that no size...".into(), 11));
    }
}
