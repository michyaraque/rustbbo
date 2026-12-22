#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    HealthPoints,
    ProgressBar,
    LevellingProgress,
    StatusBar,
    BossBar,
    NumberDisplay,
}

impl Category {
    pub fn from_id(id: i32) -> Option<Self> {
        Some(match id {
            0 => Self::HealthPoints,
            1 => Self::ProgressBar,
            2 => Self::LevellingProgress,
            3 => Self::StatusBar,
            4 => Self::BossBar,
            5 => Self::NumberDisplay,
            _ => return None,
        })
    }

    pub fn id(self) -> i32 {
        match self {
            Self::HealthPoints => 0,
            Self::ProgressBar => 1,
            Self::LevellingProgress => 2,
            Self::StatusBar => 3,
            Self::BossBar => 4,
            Self::NumberDisplay => 5,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::HealthPoints => "health_points",
            Self::ProgressBar => "progress_bar",
            Self::LevellingProgress => "levelling_progress",
            Self::StatusBar => "status_bar",
            Self::BossBar => "boss_bar",
            Self::NumberDisplay => "number_display",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Width {
    NotApplicable,
    ExtraSmall,
    Small,
    Medium,
    Large,
    ExtraLarge,
    BigMahoosiveChonky,
}

impl Width {
    pub fn from_id(id: i32) -> Self {
        match id {
            -1 => Self::NotApplicable,
            0 => Self::ExtraSmall,
            1 => Self::Small,
            3 => Self::Large,
            4 => Self::ExtraLarge,
            100 => Self::BigMahoosiveChonky,
            _ => Self::Medium,
        }
    }

    pub fn id(self) -> i32 {
        match self {
            Self::NotApplicable => -1,
            Self::ExtraSmall => 0,
            Self::Small => 1,
            Self::Medium => 2,
            Self::Large => 3,
            Self::ExtraLarge => 4,
            Self::BigMahoosiveChonky => 100,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorType {
    NotApplicable,
    DynamicDelegated,
    Green,
    LimeGreen,
    Yellow,
    Orange,
    Red,
    Cyan,
    Blue,
    Purple,
    Pink,
    Brown,
    Beige,
    Teal,
    Indigo,
    Magenta,
    LightBlue,
    FireOrange,
    DarkGreen,
    DarkBlue,
    White,
    Bronze,
    Silver,
    Gold,
    Diamond,
    Emerald,
    DynamicRedToGreen,
    DynamicLevelling,
    DynamicTeamColor,
}

impl ColorType {
    pub fn from_id(id: i32) -> Self {
        match id {
            1 => Self::Green,
            2 => Self::LimeGreen,
            3 => Self::Yellow,
            4 => Self::Orange,
            5 => Self::Red,
            6 => Self::Cyan,
            7 => Self::Blue,
            8 => Self::Purple,
            9 => Self::Pink,
            10 => Self::Brown,
            11 => Self::Beige,
            12 => Self::Teal,
            13 => Self::Indigo,
            14 => Self::Magenta,
            15 => Self::LightBlue,
            16 => Self::FireOrange,
            17 => Self::DarkGreen,
            18 => Self::DarkBlue,
            19 => Self::White,
            100 => Self::Bronze,
            101 => Self::Silver,
            102 => Self::Gold,
            103 => Self::Diamond,
            104 => Self::Emerald,
            1000 => Self::DynamicRedToGreen,
            1001 => Self::DynamicLevelling,
            1002 => Self::DynamicTeamColor,
            _ => Self::NotApplicable,
        }
    }

    pub fn id(self) -> i32 {
        match self {
            Self::NotApplicable | Self::DynamicDelegated => -1,
            Self::Green => 1,
            Self::LimeGreen => 2,
            Self::Yellow => 3,
            Self::Orange => 4,
            Self::Red => 5,
            Self::Cyan => 6,
            Self::Blue => 7,
            Self::Purple => 8,
            Self::Pink => 9,
            Self::Brown => 10,
            Self::Beige => 11,
            Self::Teal => 12,
            Self::Indigo => 13,
            Self::Magenta => 14,
            Self::LightBlue => 15,
            Self::FireOrange => 16,
            Self::DarkGreen => 17,
            Self::DarkBlue => 18,
            Self::White => 19,
            Self::Bronze => 100,
            Self::Silver => 101,
            Self::Gold => 102,
            Self::Diamond => 103,
            Self::Emerald => 104,
            Self::DynamicRedToGreen => 1000,
            Self::DynamicLevelling => 1001,
            Self::DynamicTeamColor => 1002,
        }
    }

    pub fn rgb(self) -> u32 {
        match self {
            Self::Green => 3584586,
            Self::LimeGreen => 9296949,
            Self::Yellow => 16767037,
            Self::Orange => 16752420,
            Self::Red => 14625054,
            Self::Cyan => 4379880,
            Self::Blue => 3898851,
            Self::Purple => 8868305,
            Self::Pink => 16740275,
            Self::Brown => 9065274,
            Self::Beige => 14074508,
            Self::Teal => 3127208,
            Self::Indigo => 5069783,
            Self::Magenta => 14044097,
            Self::LightBlue => 8572927,
            Self::FireOrange => 16734751,
            Self::DarkGreen => 2060090,
            Self::DarkBlue => 2047375,
            Self::White => 14211288,
            Self::Bronze => 13467442,
            Self::Silver => 12632256,
            Self::Gold => 16762941,
            Self::Diamond => 9366271,
            Self::Emerald => 2606187,
            Self::DynamicRedToGreen => 14625054,
            Self::DynamicLevelling => 3001374,
            Self::DynamicTeamColor => 14211288,
            Self::DynamicDelegated | Self::NotApplicable => 16777215,
        }
    }

    pub fn is_metallic(self) -> bool {
        matches!(self, Self::Bronze | Self::Silver | Self::Gold | Self::Diamond | Self::Emerald)
    }

    pub fn is_dynamic(self) -> bool {
        matches!(self, Self::DynamicDelegated | Self::DynamicRedToGreen | Self::DynamicLevelling | Self::DynamicTeamColor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RendererType {
    ClassicProgress,
    ClassicMiniProgress,
    BlockProgress,
    StripedProgress,
    ArrowProgress,
    HealthProgress,
    MaskedHeartFill,
    StackedHealthPoints,
    ThermometerHealthPoints,
    LevelWithProgress,
    LevelWithBarAndNumericalProgress,
    BossHealthBar,
    NumericalProgress,
    NumberRecolorable,
    NumberBakedColors,
}

impl RendererType {
    pub const ALL: [Self; 15] = [
        Self::ClassicProgress,
        Self::ClassicMiniProgress,
        Self::BlockProgress,
        Self::StripedProgress,
        Self::ArrowProgress,
        Self::HealthProgress,
        Self::MaskedHeartFill,
        Self::StackedHealthPoints,
        Self::ThermometerHealthPoints,
        Self::LevelWithProgress,
        Self::LevelWithBarAndNumericalProgress,
        Self::BossHealthBar,
        Self::NumericalProgress,
        Self::NumberRecolorable,
        Self::NumberBakedColors,
    ];

    pub fn id(self) -> i32 {
        match self {
            Self::ClassicProgress => 0,
            Self::ClassicMiniProgress => 1,
            Self::BlockProgress => 2,
            Self::StripedProgress => 3,
            Self::ArrowProgress => 4,
            Self::HealthProgress => 10,
            Self::MaskedHeartFill => 11,
            Self::StackedHealthPoints => 12,
            Self::ThermometerHealthPoints => 13,
            Self::LevelWithProgress => 20,
            Self::LevelWithBarAndNumericalProgress => 21,
            Self::BossHealthBar => 100,
            Self::NumericalProgress => 101,
            Self::NumberRecolorable => 200,
            Self::NumberBakedColors => 201,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::ClassicProgress => "classic_progress",
            Self::ClassicMiniProgress => "classic_mini_progress",
            Self::BlockProgress => "block_progress",
            Self::StripedProgress => "striped_progress",
            Self::ArrowProgress => "arrow_progress",
            Self::HealthProgress => "health_progress",
            Self::MaskedHeartFill => "masked_heart_fill",
            Self::StackedHealthPoints => "stacked_health_points",
            Self::ThermometerHealthPoints => "thermometer_health_points",
            Self::LevelWithProgress => "level_with_progress",
            Self::LevelWithBarAndNumericalProgress => "level_with_bar_and_numerical_progress",
            Self::BossHealthBar => "boss_health_bar",
            Self::NumericalProgress => "numerical_progress",
            Self::NumberRecolorable => "number_recolorable",
            Self::NumberBakedColors => "number_baked_colors",
        }
    }

    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.id() == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RendererClass {
    ArrowProgressBar,
    BakedColorNumberDisplay,
    BlockProgressBar,
    BossHealthBar,
    ClassicMiniProgressBar,
    ClassicProgressBar,
    HealthProgressBar,
    LevelDetails,
    LevelWithProgress,
    MaskedHeartFill,
    RecolorableNumberDisplay,
    StackedHealthPoints,
    StripedProgressBar,
    ThermometerHealthPoints,
}

impl RendererClass {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "ArrowProgressBarRenderer" => Self::ArrowProgressBar,
            "BakedColorNumberDisplayRenderer" => Self::BakedColorNumberDisplay,
            "BlockProgressBarRenderer" => Self::BlockProgressBar,
            "BossHealthBarRenderer" => Self::BossHealthBar,
            "ClassicMiniProgressBarRenderer" => Self::ClassicMiniProgressBar,
            "ClassicProgressBarRenderer" => Self::ClassicProgressBar,
            "HealthProgressBarRenderer" => Self::HealthProgressBar,
            "LevelDetailsRenderer" => Self::LevelDetails,
            "LevelWithProgressRenderer" => Self::LevelWithProgress,
            "MaskedHeartFillRenderer" => Self::MaskedHeartFill,
            "RecolorableNumberDisplayRenderer" => Self::RecolorableNumberDisplay,
            "StackedHealthPointsRenderer" => Self::StackedHealthPoints,
            "StripedProgressBarRenderer" => Self::StripedProgressBar,
            "ThermometerHealthPointsRenderer" => Self::ThermometerHealthPoints,
            _ => return None,
        })
    }

    pub fn registered(category: Category, renderer: RendererType) -> Option<Self> {
        use Category::*;
        use RendererType::*;
        Some(match (category, renderer) {
            (ProgressBar, ClassicProgress) => Self::ClassicProgressBar,
            (ProgressBar, ClassicMiniProgress) => Self::ClassicMiniProgressBar,
            (ProgressBar | StatusBar, BlockProgress) => Self::BlockProgressBar,
            (ProgressBar | StatusBar, StripedProgress) => Self::StripedProgressBar,
            (ProgressBar | StatusBar, ArrowProgress) => Self::ArrowProgressBar,
            (HealthPoints, HealthProgress) => Self::HealthProgressBar,
            (HealthPoints, MaskedHeartFill) => Self::MaskedHeartFill,
            (HealthPoints, StackedHealthPoints) => Self::StackedHealthPoints,
            (HealthPoints, ThermometerHealthPoints) => Self::ThermometerHealthPoints,
            (LevellingProgress, LevelWithProgress) => Self::LevelWithProgress,
            (LevellingProgress, LevelWithBarAndNumericalProgress) => Self::LevelDetails,
            (BossBar, BossHealthBar) => Self::BossHealthBar,
            (NumberDisplay, NumberRecolorable) => Self::RecolorableNumberDisplay,
            (NumberDisplay, NumberBakedColors) => Self::BakedColorNumberDisplay,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct RendererMappings {
    entries: Vec<(i32, RendererClass)>,
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    tag[start..].split('"').next()
}

impl RendererMappings {
    pub fn parse(xml: &str) -> Self {
        let mut entries = Vec::new();
        for tag in xml.split("<renderer").skip(1) {
            let id = attribute(tag, "id").and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(0);
            let name = attribute(tag, "name").unwrap_or("");
            let class = attribute(tag, "rendererClass").unwrap_or("");
            if let (Some(kind), Some(class)) = (RendererType::from_id(id), RendererClass::from_name(class))
                && kind.name() == name
            {
                entries.push((id, class));
            }
        }
        Self { entries }
    }

    pub fn class(&self, renderer_id: i32) -> Option<RendererClass> {
        self.entries.iter().find(|(id, _)| *id == renderer_id).map(|&(_, c)| c)
    }
}

pub fn resolve_class(
    mappings: &RendererMappings,
    renderer_id: i32,
    category: Option<Category>,
    renderer: Option<RendererType>,
) -> Option<RendererClass> {
    if renderer_id >= 0
        && let Some(c) = mappings.class(renderer_id)
    {
        return Some(c);
    }
    RendererClass::registered(category?, renderer?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapping_requires_matching_names_and_known_classes() {
        let xml = r#"<variableFxRenderers>
            <renderer id="3" name="striped_progress" rendererClass="StripedProgressBarRenderer" />
            <renderer id="4" name="wrong" rendererClass="ArrowProgressBarRenderer" />
            <renderer id="10" name="health_progress" rendererClass="Unknown" />
        </variableFxRenderers>"#;
        let m = RendererMappings::parse(xml);
        assert_eq!(m.class(3), Some(RendererClass::StripedProgressBar));
        assert_eq!(m.class(4), None);
        assert_eq!(
            resolve_class(&m, -1, Some(Category::StatusBar), Some(RendererType::ArrowProgress)),
            Some(RendererClass::ArrowProgressBar)
        );
    }

    #[test]
    fn unknown_ids_fall_back_like_the_resolver() {
        assert_eq!(Width::from_id(77), Width::Medium);
        assert_eq!(ColorType::from_id(55), ColorType::NotApplicable);
        assert_eq!(Category::from_id(9), None);
    }

    #[test]
    fn ids_round_trip() {
        for id in (-1..=4).chain([100]) {
            assert_eq!(Width::from_id(id).id(), id);
        }
        for id in [-1].into_iter().chain(1..=19).chain(100..=104).chain(1000..=1002) {
            assert_eq!(ColorType::from_id(id).id(), id);
        }
        for id in 0..6 {
            assert_eq!(Category::from_id(id).map(Category::id), Some(id));
        }
    }
}
