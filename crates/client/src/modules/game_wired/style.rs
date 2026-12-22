use ui::layout::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StyleKind {
    Volter,
    #[default]
    Illumina,
    VolterYellow,
    VolterBlue,
    VolterGreen,
    Ubuntu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metrics {
    pub radio_button_spacing: i32,
    pub checkbox_spacing: i32,
    pub checkbox_y_offset: i32,
    pub radio_button_y_offset: i32,
    pub named_input_offset: i32,
    pub named_dropdown_offset: i32,
    pub named_text_y_offset: i32,
    pub generic_horizontal_spacing: i32,
    pub generic_vertical_spacing: i32,
    pub section_spacing: i32,
    pub section_left_right_margin: i32,
    pub header_margin: i32,
    pub header_bottom_margin_with_link: i32,
    pub header_name_font_size: i32,
    pub minimum_option_height: i32,
    pub minimum_option_spacing: i32,
    pub option_extra_under_spacing: i32,
    pub option_extra_under_left_margin: i32,
    pub lr_container_margin: i32,
    pub lr_container_spacing: i32,
    pub lr_container_top_bottom_padding: i32,
    pub input_source_min_height: i32,
    pub button_row_spacing: i32,
    pub menu_right_offset: i32,
    pub frame_color: u32,
    pub background_color: u32,
    pub advanced_background_color: u32,
    pub invalid_input_background_color: u32,
    pub warning_text_color: u32,
    pub yellow_text_color: u32,
    pub soft_text_color: u32,
    pub red_text_color: u32,
    pub vertical_splitter_color: u32,
    pub container_button_padding_left: i32,
    pub container_button_padding_top: i32,
    pub padded_section_top: i32,
    pub padded_section_left: i32,
    pub surrounding_border_style: Option<i32>,
    pub use_inner_border: bool,
    pub volter: bool,
}

const ILLUMINA: Metrics = Metrics {
    radio_button_spacing: 3,
    checkbox_spacing: 3,
    checkbox_y_offset: 2,
    radio_button_y_offset: 0,
    named_input_offset: 2,
    named_dropdown_offset: 2,
    named_text_y_offset: 0,
    generic_horizontal_spacing: 5,
    generic_vertical_spacing: 5,
    section_spacing: 5,
    section_left_right_margin: 5,
    header_margin: 5,
    header_bottom_margin_with_link: 1,
    header_name_font_size: 12,
    minimum_option_height: 20,
    minimum_option_spacing: 4,
    option_extra_under_spacing: 3,
    option_extra_under_left_margin: 25,
    lr_container_margin: 9,
    lr_container_spacing: 6,
    lr_container_top_bottom_padding: 4,
    input_source_min_height: 26,
    button_row_spacing: 12,
    menu_right_offset: 12,
    frame_color: 14_869_218,
    background_color: 14_869_218,
    advanced_background_color: 13_421_772,
    invalid_input_background_color: 16_762_569,
    warning_text_color: 11_820_806,
    yellow_text_color: 7_501_076,
    soft_text_color: 4_473_924,
    red_text_color: 15_544_371,
    vertical_splitter_color: 0xAAAAAA,
    container_button_padding_left: 0,
    container_button_padding_top: 0,
    padded_section_top: 0,
    padded_section_left: 0,
    surrounding_border_style: Some(102),
    use_inner_border: false,
    volter: false,
};

const VOLTER: Metrics = Metrics {
    radio_button_spacing: 6,
    checkbox_spacing: 2,
    checkbox_y_offset: 0,
    named_input_offset: 0,
    named_dropdown_offset: 0,
    section_spacing: 4,
    header_name_font_size: 9,
    frame_color: 4_013_373,
    background_color: 4_013_373,
    advanced_background_color: 3_158_064,
    warning_text_color: 16_757_606,
    yellow_text_color: 16_777_130,
    soft_text_color: 13_619_151,
    red_text_color: 15_573_410,
    surrounding_border_style: None,
    vertical_splitter_color: 0x232323,
    volter: true,
    ..ILLUMINA
};

const fn coloured_volter(frame_color: u32, background_color: u32, advanced_background_color: u32) -> Metrics {
    Metrics {
        frame_color,
        background_color,
        advanced_background_color,
        warning_text_color: 11_820_806,
        soft_text_color: 0,
        red_text_color: 0,
        use_inner_border: true,
        ..VOLTER
    }
}

const VOLTER_YELLOW: Metrics = coloured_volter(16_433_664, 16_444_028, 16_044_639);
const VOLTER_BLUE: Metrics = coloured_volter(8_235_445, 13_095_124, 11_647_421);
const VOLTER_GREEN: Metrics = coloured_volter(7_909_520, 12_572_361, 11_323_319);

const UBUNTU: Metrics = Metrics {
    checkbox_y_offset: -1,
    radio_button_y_offset: -1,
    named_input_offset: 0,
    named_dropdown_offset: 0,
    named_text_y_offset: 2,
    section_spacing: 7,
    section_left_right_margin: 7,
    frame_color: 4_296_112,
    background_color: 15_329_761,
    advanced_background_color: 14_277_073,
    yellow_text_color: 8_685_354,
    soft_text_color: 6_710_886,
    red_text_color: 16_069_173,
    vertical_splitter_color: 0,
    container_button_padding_left: 10,
    container_button_padding_top: 5,
    padded_section_top: 10,
    padded_section_left: 5,
    surrounding_border_style: None,
    ..ILLUMINA
};

impl StyleKind {
    pub const ALL: [StyleKind; 6] = [Self::Volter, Self::Illumina, Self::VolterYellow, Self::VolterBlue, Self::VolterGreen, Self::Ubuntu];

    pub fn name(self) -> &'static str {
        match self {
            Self::Volter => "volter",
            Self::Illumina => "illumina",
            Self::VolterYellow => "volter_yellow",
            Self::VolterBlue => "volter_blue",
            Self::VolterGreen => "volter_green",
            Self::Ubuntu => "ubuntu",
        }
    }

    pub fn by_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }

    pub fn has_header(self) -> bool {
        self != Self::Ubuntu
    }

    pub fn for_class(class: &str, preferred: Self) -> Self {
        match class {
            "wf_ltdproto_act_toggle_state" => Self::VolterYellow,
            "wf_proto_trg_at_given_time" => Self::VolterBlue,
            "wf_proto_cnd_trggrer_on_frn" => Self::VolterGreen,
            _ => preferred,
        }
    }

    pub fn template(self, styles: &crate::content::WiredStyleLayouts) -> &Node {
        let layout = match self {
            Self::Volter => &styles.volter,
            Self::Illumina => &styles.illumina,
            Self::VolterYellow => &styles.volter_yellow,
            Self::VolterBlue => &styles.volter_blue,
            Self::VolterGreen => &styles.volter_green,
            Self::Ubuntu => &styles.ubuntu,
        };
        &layout.root
    }

    pub fn metrics(self) -> &'static Metrics {
        match self {
            Self::Volter => &VOLTER,
            Self::Illumina => &ILLUMINA,
            Self::VolterYellow => &VOLTER_YELLOW,
            Self::VolterBlue => &VOLTER_BLUE,
            Self::VolterGreen => &VOLTER_GREEN,
            Self::Ubuntu => &UBUNTU,
        }
    }
}

const INITIAL_UI_STYLE: &str = "volter";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preference {
    ui_style: String,
    pub preferred: StyleKind,
}

impl Default for Preference {
    fn default() -> Self {
        Self { ui_style: INITIAL_UI_STYLE.to_string(), preferred: StyleKind::Illumina }
    }
}

impl Preference {
    pub fn set(&mut self, ui_style: &str, picker_enabled: bool) {
        if ui_style == self.ui_style {
            return;
        }
        self.ui_style = ui_style.to_string();
        if picker_enabled && let Some(kind) = StyleKind::by_name(if ui_style.is_empty() { INITIAL_UI_STYLE } else { ui_style }) {
            self.preferred = kind;
        }
    }
}

pub const HEADER_TOP_FONT_SIZE: i32 = 11;
pub const HEADER_NAME_COLOR: u32 = 4802889;
pub const HEADER_NAME_SPACING: i32 = -2;
pub const HEADER_NAME_X: i32 = 3;
pub const HEADER_NAME_TOP_SPACING: i32 = 3;

pub struct WiredStyle<'a> {
    template: &'a Node,
    value_icons: Option<&'a Node>,
    scroll_list: Option<&'a Node>,
    hierarchy: Option<&'a Node>,
    pub kind: StyleKind,
    pub m: &'static Metrics,
}

impl<'a> WiredStyle<'a> {
    pub fn new(kind: StyleKind, template: &'a Node) -> Self {
        Self { template, value_icons: None, scroll_list: None, hierarchy: None, kind, m: kind.metrics() }
    }

    pub fn with_value_icons(mut self, icons: &'a Node) -> Self {
        self.value_icons = Some(icons);
        self
    }

    pub fn with_scroll_list(mut self, list: &'a Node) -> Self {
        self.scroll_list = Some(list);
        self
    }

    pub fn with_hierarchy(mut self, dropdown: &'a Node) -> Self {
        self.hierarchy = Some(dropdown);
        self
    }

    pub fn hierarchy(&self) -> Node {
        self.hierarchy.cloned().unwrap_or_default()
    }

    pub fn scroll_list(&self) -> Node {
        self.scroll_list.cloned().unwrap_or_default()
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

    pub fn surrounding_border(&self) -> Node {
        let mut border = self.element("border");
        if let Some(style) = self.m.surrounding_border_style {
            border.style = style;
        }
        border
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

pub fn asset_full_name(kind: StyleKind, name: &str, exists: impl Fn(&str) -> bool) -> String {
    let styled = |style: StyleKind| format!("wired_styles_{}_{name}", style.name());
    let (own, generic) = (styled(kind), format!("wired_{name}"));
    if exists(&own) {
        return own;
    }
    let base = styled(if kind.metrics().volter { StyleKind::Volter } else { StyleKind::Illumina });
    if !exists(&generic) && exists(&base) { base } else { generic }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_assets_fall_back_to_the_generic_wired_asset() {
        assert_eq!(
            asset_full_name(StyleKind::Illumina, "slider_obj", |n| n == "wired_styles_illumina_slider_obj"),
            "wired_styles_illumina_slider_obj"
        );
        assert_eq!(asset_full_name(StyleKind::Volter, "slider_obj", |n| n == "wired_styles_illumina_slider_obj"), "wired_slider_obj");
        assert_eq!(asset_full_name(StyleKind::Illumina, "delay_standard", |_| false), "wired_delay_standard");
        assert_eq!(
            asset_full_name(StyleKind::VolterBlue, "furni_picks_1", |n| n == "wired_styles_volter_furni_picks_1"),
            "wired_styles_volter_furni_picks_1"
        );
    }

    #[test]
    fn styles_resolve_by_their_reference_names() {
        for kind in StyleKind::ALL {
            assert_eq!(StyleKind::by_name(kind.name()), Some(kind));
        }
        assert_eq!(StyleKind::by_name("default"), None);
        assert!(StyleKind::VolterBlue.metrics().use_inner_border && StyleKind::VolterBlue.metrics().volter);
        assert_eq!(StyleKind::Ubuntu.metrics().section_left_right_margin, 7);
    }

    #[test]
    fn the_preferred_style_follows_the_reference_ui_style_setter() {
        let mut p = Preference::default();
        p.set("volter", true);
        assert_eq!(p.preferred, StyleKind::Illumina);
        p.set("ubuntu", false);
        assert_eq!(p.preferred, StyleKind::Illumina);
        p.set("volter_blue", true);
        assert_eq!(p.preferred, StyleKind::VolterBlue);
        p.set("", true);
        assert_eq!(p.preferred, StyleKind::Volter);
        assert_eq!(StyleKind::for_class("wf_proto_trg_at_given_time", StyleKind::Illumina), StyleKind::VolterBlue);
        assert_eq!(StyleKind::for_class("wf_act_toggle_state", StyleKind::Volter), StyleKind::Volter);
    }

    #[test]
    fn elements_are_cloned_visible() {
        let template = Node { children: vec![Node { name: "button".into(), visible: false, ..Node::default() }], ..Node::default() };
        let style = WiredStyle::new(StyleKind::Illumina, &template);
        let button = style.button();
        assert!(button.visible);
        assert_eq!(&*button.name, "button");
    }
}
