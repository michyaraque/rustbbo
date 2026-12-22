use super::ids::{Category, ColorType, RendererType, Width};

const NORMAL: [ColorType; 24] = [
    ColorType::Green,
    ColorType::LimeGreen,
    ColorType::Yellow,
    ColorType::Orange,
    ColorType::Red,
    ColorType::Cyan,
    ColorType::Blue,
    ColorType::Purple,
    ColorType::Pink,
    ColorType::Brown,
    ColorType::Beige,
    ColorType::Teal,
    ColorType::Indigo,
    ColorType::Magenta,
    ColorType::LightBlue,
    ColorType::FireOrange,
    ColorType::DarkGreen,
    ColorType::DarkBlue,
    ColorType::White,
    ColorType::Bronze,
    ColorType::Silver,
    ColorType::Gold,
    ColorType::Diamond,
    ColorType::Emerald,
];

const fn normal_and<const M: usize, const N: usize>(last: [ColorType; M]) -> [ColorType; N] {
    let mut colors = [ColorType::NotApplicable; N];
    let mut i = 0;
    while i < N {
        colors[i] = if i < NORMAL.len() { NORMAL[i] } else { last[i - NORMAL.len()] };
        i += 1;
    }
    colors
}

const TEAM: [ColorType; 25] = normal_and([ColorType::DynamicTeamColor]);
const RED_TO_GREEN_AND_TEAM: [ColorType; 26] = normal_and([ColorType::DynamicRedToGreen, ColorType::DynamicTeamColor]);
const LEVELLING: [ColorType; 26] = normal_and([ColorType::DynamicLevelling, ColorType::DynamicTeamColor]);
const RED_TO_GREEN: [ColorType; 1] = [ColorType::DynamicRedToGreen];
const NUMBER_TEAM: [ColorType; 6] =
    [ColorType::Red, ColorType::Green, ColorType::Blue, ColorType::Yellow, ColorType::White, ColorType::DynamicTeamColor];
const NO_COLOR: [ColorType; 1] = [ColorType::NotApplicable];

const NO_WIDTH: [Width; 1] = [Width::NotApplicable];
const MEDIUM_LARGE: [Width; 2] = [Width::Medium, Width::Large];
const SMALL_TO_LARGE: [Width; 3] = [Width::Small, Width::Medium, Width::Large];
const SMALL_TO_EXTRA_LARGE: [Width; 4] = [Width::Small, Width::Medium, Width::Large, Width::ExtraLarge];
const EXTRA_SMALL_TO_EXTRA_LARGE: [Width; 5] = [Width::ExtraSmall, Width::Small, Width::Medium, Width::Large, Width::ExtraLarge];
const LARGE_AND_UP: [Width; 3] = [Width::Large, Width::ExtraLarge, Width::BigMahoosiveChonky];

const SEGMENTED: [RendererType; 3] = [RendererType::BlockProgress, RendererType::StripedProgress, RendererType::ArrowProgress];
const LEVEL_STATUS: Pairs = &[("current_level", "1"), ("is_maxed", "false"), ("max_level", "25")];

pub type Pairs = &'static [(&'static str, &'static str)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub id: i32,
    pub colors: &'static [ColorType],
    pub widths: &'static [Width],
    pub renderers: &'static [RendererType],
    pub color: ColorType,
    pub width: Width,
    pub renderer: RendererType,
    pub extra: Pairs,
    pub status_extra: Pairs,
}

impl Style {
    const fn new(
        id: i32,
        (colors, color): (&'static [ColorType], ColorType),
        (widths, width): (&'static [Width], Width),
        renderers: &'static [RendererType],
        extra: Pairs,
    ) -> Self {
        Self { id, colors, widths, renderers, color, width, renderer: renderers[0], extra, status_extra: &[] }
    }

    const fn status(id: i32, extra: Pairs) -> Self {
        Self::new(id, (&NO_COLOR, ColorType::NotApplicable), (&EXTRA_SMALL_TO_EXTRA_LARGE, Width::Medium), &SEGMENTED, extra)
    }

    const fn bar(id: i32, renderers: &'static [RendererType]) -> Self {
        Self::new(id, (&TEAM, ColorType::Green), (&EXTRA_SMALL_TO_EXTRA_LARGE, Width::Medium), renderers, &[])
    }

    const fn levelling(self) -> Self {
        Self { status_extra: LEVEL_STATUS, ..self }
    }

    pub fn icon(&self) -> &'static str {
        self.extra.iter().find(|(key, _)| *key == "icon").map_or("", |&(_, icon)| icon)
    }

    pub fn has_colors(&self) -> bool {
        self.color != ColorType::NotApplicable
    }

    pub fn has_widths(&self) -> bool {
        self.width != Width::NotApplicable
    }

    pub fn sub_renderers(&self) -> &'static [RendererType] {
        match self.renderer {
            RendererType::LevelWithProgress => &SEGMENTED,
            RendererType::LevelWithBarAndNumericalProgress => &[RendererType::ClassicMiniProgress],
            _ => &[],
        }
    }
}

const HEALTH_POINTS: [Style; 4] = [
    Style::new(
        0,
        (&RED_TO_GREEN, ColorType::DynamicRedToGreen),
        (&SMALL_TO_LARGE, Width::Medium),
        &[RendererType::HealthProgress],
        &[("icon", "misc_heart")],
    ),
    Style::new(3, (&TEAM, ColorType::Red), (&NO_WIDTH, Width::NotApplicable), &[RendererType::MaskedHeartFill], &[]),
    Style::new(1, (&TEAM, ColorType::Red), (&MEDIUM_LARGE, Width::Medium), &[RendererType::StackedHealthPoints], &[]),
    Style::new(
        2,
        (&NO_COLOR, ColorType::NotApplicable),
        (&EXTRA_SMALL_TO_EXTRA_LARGE, Width::Medium),
        &[RendererType::ThermometerHealthPoints],
        &[],
    ),
];

const PROGRESS_BAR: [Style; 5] = [
    Style::bar(0, &[RendererType::ClassicProgress]),
    Style::bar(1, &[RendererType::BlockProgress]),
    Style::bar(2, &[RendererType::StripedProgress]),
    Style::bar(3, &[RendererType::ArrowProgress]),
    Style::bar(4, &[RendererType::ClassicMiniProgress]),
];

const LEVELLING_PROGRESS: [Style; 2] = [
    Style::new(
        0,
        (&LEVELLING, ColorType::DynamicLevelling),
        (&SMALL_TO_LARGE, Width::Medium),
        &[RendererType::LevelWithProgress],
        &[("sub_renderer", "2")],
    )
    .levelling(),
    Style::new(
        1,
        (&LEVELLING, ColorType::DynamicLevelling),
        (&SMALL_TO_EXTRA_LARGE, Width::Medium),
        &[RendererType::LevelWithBarAndNumericalProgress],
        &[("sub_renderer", "1")],
    )
    .levelling(),
];

const STATUS_BAR: [Style; 24] = [
    Style::status(0, &[("icon", "energy"), ("color", "#ffd83d"), ("metallic", "false")]),
    Style::status(1, &[("icon", "shield"), ("color", "#4aa9f6"), ("metallic", "false")]),
    Style::status(2, &[("icon", "magic"), ("color", "#8751d1"), ("metallic", "false")]),
    Style::status(3, &[("icon", "food"), ("color", "#ff9f24"), ("metallic", "false")]),
    Style::status(4, &[("icon", "stamina"), ("color", "#86d213"), ("metallic", "false")]),
    Style::status(5, &[("icon", "poison"), ("color", "#8ddc35"), ("metallic", "false")]),
    Style::status(6, &[("icon", "mana"), ("color", "#268fff"), ("metallic", "false")]),
    Style::status(7, &[("icon", "health"), ("color", "#7dce35"), ("metallic", "false")]),
    Style::status(8, &[("icon", "gold"), ("color", "#ffc83d"), ("metallic", "true")]),
    Style::status(9, &[("icon", "gems"), ("color", "#416bdd"), ("metallic", "true")]),
    Style::status(10, &[("icon", "honor"), ("color", "#fac384"), ("metallic", "false")]),
    Style::status(11, &[("icon", "reputation"), ("color", "#ffd83d"), ("metallic", "false")]),
    Style::status(12, &[("icon", "cooldown"), ("color", "#b8c3cc"), ("metallic", "false")]),
    Style::status(13, &[("icon", "timeleft"), ("color", "#74b9e8"), ("metallic", "false")]),
    Style::status(14, &[("icon", "burning"), ("color", "#ff5a1f"), ("metallic", "false")]),
    Style::status(15, &[("icon", "freezing"), ("color", "#82cfff"), ("metallic", "false")]),
    Style::new(
        16,
        (&RED_TO_GREEN, ColorType::DynamicRedToGreen),
        (&EXTRA_SMALL_TO_EXTRA_LARGE, Width::Medium),
        &SEGMENTED,
        &[("icon", "battery")],
    ),
    Style::status(17, &[("icon", "repairing"), ("color", "#c9c5b8"), ("metallic", "true")]),
    Style::status(18, &[("icon", "stealth"), ("color", "#6254a8"), ("metallic", "false")]),
    Style::status(19, &[("icon", "upgrading"), ("color", "#6bdc34"), ("metallic", "false")]),
    Style::status(20, &[("icon", "star_power"), ("color", "#ffd900"), ("metallic", "true")]),
    Style::status(21, &[("icon", "droplet"), ("color", "#4aabf5"), ("metallic", "false")]),
    Style::status(22, &[("icon", "xmas26.tree"), ("color", "#368349"), ("metallic", "false")]),
    Style::status(23, &[("icon", "xmas26.snowball"), ("color", "#acdafa"), ("metallic", "false")]),
];

const BOSS_BAR: [Style; 3] = [
    Style::new(
        0,
        (&[ColorType::Red], ColorType::Red),
        (&LARGE_AND_UP, Width::ExtraLarge),
        &[RendererType::BossHealthBar],
        &[("icon", "misc_skull"), ("icon_alignment", "double")],
    ),
    Style::new(1, (&RED_TO_GREEN_AND_TEAM, ColorType::Red), (&LARGE_AND_UP, Width::ExtraLarge), &[RendererType::BossHealthBar], &[]),
    Style::new(
        2,
        (&NO_COLOR, ColorType::NotApplicable),
        (&LARGE_AND_UP, Width::ExtraLarge),
        &[RendererType::BossHealthBar],
        &[("icon", "xmas26.snowman"), ("icon_alignment", "double"), ("color", "#3C5B92"), ("metallic", "true")],
    ),
];

const NUMBER_DISPLAY: [Style; 3] = [
    Style::new(
        0,
        (&NUMBER_TEAM, ColorType::Green),
        (&NO_WIDTH, Width::NotApplicable),
        &[RendererType::NumberBakedColors],
        &[("design", "freeze_style")],
    ),
    Style::new(
        1,
        (&TEAM, ColorType::Green),
        (&NO_WIDTH, Width::NotApplicable),
        &[RendererType::NumberRecolorable],
        &[("design", "shalimar")],
    ),
    Style::new(
        2,
        (&TEAM, ColorType::Green),
        (&NO_WIDTH, Width::NotApplicable),
        &[RendererType::NumberRecolorable],
        &[("design", "blocky")],
    ),
];

impl Category {
    pub fn styles(self) -> &'static [Style] {
        match self {
            Self::HealthPoints => &HEALTH_POINTS,
            Self::ProgressBar => &PROGRESS_BAR,
            Self::LevellingProgress => &LEVELLING_PROGRESS,
            Self::StatusBar => &STATUS_BAR,
            Self::BossBar => &BOSS_BAR,
            Self::NumberDisplay => &NUMBER_DISPLAY,
        }
    }

    pub fn style(self, id: i32) -> Option<&'static Style> {
        self.styles().iter().find(|s| s.id == id)
    }

    pub fn style_or_first(self, id: i32) -> &'static Style {
        self.style(id).unwrap_or(&self.styles()[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATEGORIES: [Category; 6] = [
        Category::HealthPoints,
        Category::ProgressBar,
        Category::LevellingProgress,
        Category::StatusBar,
        Category::BossBar,
        Category::NumberDisplay,
    ];

    #[test]
    fn every_style_offers_its_defaults() {
        for style in CATEGORIES.iter().flat_map(|c| c.styles()) {
            assert!(style.colors.contains(&style.color), "{style:?}");
            assert!(style.widths.contains(&style.width), "{style:?}");
            assert!(style.renderers.contains(&style.renderer), "{style:?}");
        }
    }

    #[test]
    fn styles_are_found_by_id_or_fall_back_to_the_first() {
        assert!(Category::StatusBar.style(23).is_some() && Category::StatusBar.style(24).is_none());
        assert_eq!(Category::HealthPoints.style(3).map(|s| s.renderer), Some(RendererType::MaskedHeartFill));
        assert_eq!(Category::HealthPoints.style_or_first(9).id, 0);
        assert_eq!(Category::StatusBar.style_or_first(22).icon(), "xmas26.tree");
        assert_eq!(TEAM[24], ColorType::DynamicTeamColor);
        assert_eq!(LEVELLING[24..], [ColorType::DynamicLevelling, ColorType::DynamicTeamColor]);
    }
}
