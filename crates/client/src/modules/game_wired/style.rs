use ui::layout::Node;

pub const NAME: &str = "illumina";
pub const RADIO_BUTTON_SPACING: i32 = 3;
pub const CHECKBOX_SPACING: i32 = 3;
pub const CHECKBOX_Y_OFFSET: i32 = 2;
pub const NAMED_INPUT_OFFSET: i32 = 2;
pub const GENERIC_HORIZONTAL_SPACING: i32 = 5;
pub const GENERIC_VERTICAL_SPACING: i32 = 5;
pub const SECTION_SPACING: i32 = 5;
pub const SECTION_LEFT_RIGHT_MARGIN: i32 = 5;
pub const HEADER_MARGIN: i32 = 5;
pub const HEADER_BOTTOM_MARGIN_WITH_LINK: i32 = 1;
pub const HEADER_NAME_FONT_SIZE: i32 = 12;
pub const MINIMUM_OPTION_HEIGHT: i32 = 20;
pub const MINIMUM_OPTION_SPACING: i32 = 4;
pub const OPTION_EXTRA_UNDER_SPACING: i32 = 3;
pub const OPTION_EXTRA_UNDER_LEFT_MARGIN: i32 = 25;
pub const LR_CONTAINER_MARGIN: i32 = 9;
pub const LR_CONTAINER_SPACING: i32 = 6;
pub const LR_CONTAINER_TOP_BOTTOM_PADDING: i32 = 4;
pub const BUTTON_ROW_SPACING: i32 = 12;
pub const MENU_RIGHT_OFFSET: i32 = 12;
pub const FRAME_COLOR: u32 = 14869218;
pub const INVALID_INPUT_BACKGROUND_COLOR: u32 = 16762569;
pub const SOFT_TEXT_COLOR: u32 = 4473924;
pub const RED_TEXT_COLOR: u32 = 15544371;
pub const YELLOW_TEXT_COLOR: u32 = 7501076;

pub const HEADER_TOP_FONT_SIZE: i32 = 11;
pub const HEADER_NAME_COLOR: u32 = 4802889;
pub const HEADER_NAME_SPACING: i32 = -2;
pub const HEADER_NAME_X: i32 = 3;
pub const HEADER_NAME_TOP_SPACING: i32 = 3;

pub struct WiredStyle<'a> {
    template: &'a Node,
    value_icons: Option<&'a Node>,
}

impl<'a> WiredStyle<'a> {
    pub fn new(template: &'a Node) -> Self {
        Self { template, value_icons: None }
    }

    pub fn with_value_icons(mut self, icons: &'a Node) -> Self {
        self.value_icons = Some(icons);
        self
    }

    pub fn value_icons(&self) -> Node {
        self.value_icons.cloned().unwrap_or_default()
    }

    pub fn element(&self, name: &str) -> Node {
        let mut node = self.template.children.iter().find(|c| &*c.name == name).cloned().unwrap_or_default();
        node.visible = true;
        node
    }

    pub fn splitter(&self) -> Node {
        self.element("ruler_view")
    }

    pub fn text(&self, bold: bool) -> Node {
        self.element(if bold { "text_bold_view" } else { "text_view" })
    }

    pub fn text_input(&self) -> Node {
        self.element("input_template")
    }

    pub fn checkbox(&self) -> Node {
        self.element("checkbox_view")
    }

    pub fn radio_button(&self) -> Node {
        self.element("radiobutton_view")
    }

    pub fn dropdown(&self) -> Node {
        self.element("dropdown_view")
    }

    pub fn slider(&self) -> Node {
        self.element("slider")
    }

    pub fn button(&self) -> Node {
        self.element("button")
    }

    pub fn icon_button(&self, direction: &str) -> Node {
        self.element(&format!("iconbutton_{direction}"))
    }

    pub fn mini_button(&self) -> Node {
        self.element("mini_button_view")
    }

    pub fn frame(&self) -> Node {
        self.element("frame")
    }

    pub fn quick_menu(&self) -> Node {
        self.element("quick_menu")
    }
}

pub fn asset_full_name(name: &str, exists: impl Fn(&str) -> bool) -> String {
    let styled = format!("wired_styles_{NAME}_{name}");
    if exists(&styled) { styled } else { format!("wired_{name}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_assets_fall_back_to_the_generic_wired_asset() {
        assert_eq!(asset_full_name("slider_obj", |n| n == "wired_styles_illumina_slider_obj"), "wired_styles_illumina_slider_obj");
        assert_eq!(asset_full_name("delay_standard", |_| false), "wired_delay_standard");
    }

    #[test]
    fn elements_are_cloned_visible() {
        let template = Node { children: vec![Node { name: "button".into(), visible: false, ..Node::default() }], ..Node::default() };
        let style = WiredStyle::new(&template);
        let button = style.button();
        assert!(button.visible);
        assert_eq!(&*button.name, "button");
    }
}
