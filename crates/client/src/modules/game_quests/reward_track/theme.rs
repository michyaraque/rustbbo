use ui::layout::Node;

const LIGHT: &str = "RECOLORABLE_LIGHT";
const MEDIUM: &str = "RECOLORABLE_MEDIUM";
const DARK: &str = "RECOLORABLE_DARK";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub dark: u32,
    pub medium: u32,
    pub light: u32,
    pub active: u32,
}

const ORANGE: Theme = Theme { dark: 0xC9_79_18, medium: 0xFF_DF_B2, light: 0xFF_EF_D6, active: 0xFF_CF_91 };
const FOREST_GREEN: Theme = Theme { dark: 0x3F_8A_45, medium: 0xCD_EA_CB, light: 0xE1_F3_DF, active: 0xB8_DF_B6 };
const RED: Theme = Theme { dark: 0xB8_4B_4B, medium: 0xF1_CC_CC, light: 0xF8_DD_DD, active: 0xE7_B8_B8 };
const CYAN: Theme = Theme { dark: 0x1F_9E_B3, medium: 0xC7_EF_F5, light: 0xDC_F7_FB, active: 0xB5_E9_F1 };
const BLUE: Theme = Theme { dark: 0x35_76_B9, medium: 0xCF_E2_F9, light: 0xDD_EB_F9, active: 0xBD_D6_EF };

impl Theme {
    pub fn named(name: &str) -> Self {
        match name {
            "orange" => ORANGE,
            "forest_green" => FOREST_GREEN,
            "red" => RED,
            "cyan" => CYAN,
            _ => BLUE,
        }
    }

    pub fn apply(self, node: &mut Node) {
        for (tag, color) in [(LIGHT, self.light), (MEDIUM, self.medium), (DARK, self.dark)] {
            if node.has_tag(tag) {
                node.colorize(color);
                break;
            }
        }
        for child in &mut node.children {
            self.apply(child);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn themes_recolour_tagged_nodes_only() {
        let tagged = |tag: &str| Node { tags: vec![tag.into()], color: Some(1), ..Node::default() };
        let mut root = Node { children: vec![tagged(DARK), tagged(LIGHT), tagged("other")], ..tagged(MEDIUM) };
        Theme::named("orange").apply(&mut root);
        let colors: Vec<Option<u32>> = root.children.iter().map(|child| child.color).collect();
        assert_eq!((root.color, colors), (Some(0xFFDFB2), vec![Some(0xC97918), Some(0xFFEFD6), Some(1)]));
        assert_eq!(Theme::named("unknown"), Theme::named("blue"));
    }
}
