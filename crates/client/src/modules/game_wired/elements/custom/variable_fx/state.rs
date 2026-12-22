use proto::messages::{FxExtra, VariableFxConfig};

use super::super::super::super::sources::{FURNI, GLOBAL, USERS};
use super::super::super::super::variable_fx::ids::{Category, ColorType, RendererType, Width};
use super::super::super::super::variable_fx::styles::Style;
use super::super::Def;
use super::super::variables::long;

pub const SHOW_ALWAYS: i32 = 0;
pub const SHOW_ON_CHANGE: i32 = 1;
pub const SHOW_NEVER: i32 = 2;
pub const DURATION: (i32, i32) = (1500, 20_000);
pub const MAX_SEGMENTS: i32 = 100;
const CHANGE_MASK: i32 = 15;
const RANGE_END: i32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    OnlyUser,
    GameTeam,
    Everyone,
    HasVariable,
    HasVariableValue,
}

impl Visibility {
    fn from_id(id: i32) -> Self {
        match id {
            0 => Self::OnlyUser,
            1 => Self::GameTeam,
            3 => Self::HasVariable,
            4 => Self::HasVariableValue,
            _ => Self::Everyone,
        }
    }

    pub fn id(self) -> i32 {
        match self {
            Self::OnlyUser => 0,
            Self::GameTeam => 1,
            Self::Everyone => 2,
            Self::HasVariable => 3,
            Self::HasVariableValue => 4,
        }
    }

    pub fn by_variable(self) -> bool {
        matches!(self, Self::HasVariable | Self::HasVariableValue)
    }

    pub fn choose(&mut self, id: i32) {
        *self = Self::from_id(id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconAlignment {
    Left,
    Right,
    Double,
}

impl IconAlignment {
    pub const ALL: [Self; 3] = [Self::Left, Self::Right, Self::Double];

    pub fn from_id(id: i32) -> Self {
        match id {
            1 => Self::Right,
            2 => Self::Double,
            _ => Self::Left,
        }
    }

    pub fn id(self) -> i32 {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Double => 2,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Double => "double",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    pub enabled: bool,
    pub target: i32,
    pub variable: String,
}

impl Bound {
    fn sanitize(&mut self, source: i32) {
        if self.target != GLOBAL {
            self.target = source;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audience {
    pub visibility: Visibility,
    pub variable: String,
    pub value: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorState {
    pub category: Category,
    pub source: i32,
    pub audience: Audience,
    pub show_mode: i32,
    pub change_mask: i32,
    pub on_hover: bool,
    pub duration: i32,
    pub style: i32,
    pub color: i32,
    pub width: i32,
    pub renderer: i32,
    pub sub_renderer: i32,
    pub segments: i32,
    pub icon: String,
    pub icon_alignment: IconAlignment,
    pub min: i32,
    pub max: i32,
    pub override_min: Bound,
    pub override_max: Bound,
    pub stack_order: i32,
}

pub fn uses_range(category: Category) -> bool {
    !matches!(category, Category::LevellingProgress | Category::NumberDisplay)
}

pub fn segmented(renderer: i32) -> bool {
    [RendererType::BlockProgress, RendererType::ArrowProgress, RendererType::ThermometerHealthPoints].iter().any(|r| r.id() == renderer)
}

fn offered(options: impl IntoIterator<Item = i32>, id: i32, default: i32) -> i32 {
    if options.into_iter().any(|o| o == id) { id } else { default }
}

impl EditorState {
    pub fn new(category: Category) -> Self {
        let bound = Bound { enabled: false, target: 0, variable: String::new() };
        Self {
            category,
            source: 0,
            audience: Audience { visibility: Visibility::OnlyUser, variable: String::new(), value: 0 },
            show_mode: 0,
            change_mask: 0,
            on_hover: false,
            duration: 0,
            style: 0,
            color: 0,
            width: 0,
            renderer: 0,
            sub_renderer: 0,
            segments: 0,
            icon: String::new(),
            icon_alignment: IconAlignment::Left,
            min: 0,
            max: 0,
            override_min: bound.clone(),
            override_max: bound,
            stack_order: 0,
        }
    }

    pub fn read(category: Category, def: &Def) -> Self {
        let id = |i: usize| def.def.variable_ids.get(i).cloned().unwrap_or_default();
        let levelling = category == Category::LevellingProgress;
        let numbers = category == Category::NumberDisplay;
        let mut state = Self {
            category,
            source: def.int(0),
            audience: Audience { visibility: Visibility::from_id(def.int(1)), variable: id(2), value: def.int(19) },
            show_mode: def.int(2),
            change_mask: def.int(3),
            on_hover: def.int(4) != 0,
            duration: def.int(5),
            style: def.int(6),
            color: def.int(7),
            width: def.int(8),
            renderer: def.int(9),
            sub_renderer: if levelling { def.int(21) } else { 0 },
            segments: def.int(20),
            icon: if numbers { def.string().to_string() } else { String::new() },
            icon_alignment: IconAlignment::from_id(if numbers { def.int(21) } else { 0 }),
            min: def.int(11),
            max: def.int(13),
            override_min: Bound { enabled: def.int(14) != 0, target: def.int(16), variable: id(0) },
            override_max: Bound { enabled: def.int(15) != 0, target: def.int(17), variable: id(1) },
            stack_order: def.int(22),
        };
        state.sanitize();
        state
    }

    pub fn style(&self) -> &'static Style {
        self.category.style_or_first(self.style)
    }

    pub fn segment_renderer(&self) -> i32 {
        if self.category == Category::LevellingProgress && self.renderer == RendererType::LevelWithProgress.id() {
            self.sub_renderer
        } else {
            self.renderer
        }
    }

    pub fn sanitize(&mut self) {
        if self.source != FURNI {
            self.source = USERS;
        }
        if !(SHOW_ALWAYS..=SHOW_NEVER).contains(&self.show_mode) {
            self.show_mode = SHOW_ALWAYS;
        }
        if !self.audience.visibility.by_variable() {
            if self.source == FURNI {
                self.audience.visibility = Visibility::Everyone;
            }
            self.audience.variable.clear();
            self.audience.value = 0;
        }
        self.change_mask = self.change_mask.clamp(0, CHANGE_MASK);
        self.duration = self.duration.clamp(DURATION.0, DURATION.1);
        let style = self.style();
        self.style = style.id;
        self.color = offered(style.colors.iter().map(|c| c.id()), self.color, style.color.id());
        self.width = offered(style.widths.iter().map(|w| w.id()), self.width, style.width.id());
        self.renderer = offered(style.renderers.iter().map(|r| r.id()), self.renderer, style.renderer.id());
        if let Some(first) = style.sub_renderers().first() {
            self.min = 0;
            self.max = RANGE_END;
            self.sub_renderer = offered(style.sub_renderers().iter().map(|r| r.id()), self.sub_renderer, first.id());
        } else if uses_range(self.category) && self.max <= self.min {
            self.max = if self.min < RANGE_END { RANGE_END } else { self.min.wrapping_add(1) };
        }
        self.override_min.sanitize(self.source);
        self.override_max.sanitize(self.source);
        self.segments = if segmented(self.segment_renderer()) { self.segments.clamp(0, MAX_SEGMENTS) } else { 0 };
    }

    pub fn range_is_empty(&self) -> bool {
        uses_range(self.category) && self.max <= self.min
    }

    pub fn int_params(&self) -> Vec<i32> {
        let mut params = vec![
            self.source,
            self.audience.visibility.id(),
            self.show_mode,
            self.change_mask,
            i32::from(self.on_hover),
            self.duration,
            self.style,
            self.color,
            self.width,
            self.renderer,
        ];
        long(&mut params, self.min);
        long(&mut params, self.max);
        params.extend([
            i32::from(self.override_min.enabled),
            i32::from(self.override_max.enabled),
            self.override_min.target,
            self.override_max.target,
        ]);
        long(&mut params, self.audience.value);
        let special = match self.category {
            Category::LevellingProgress => self.sub_renderer,
            Category::NumberDisplay => self.icon_alignment.id(),
            _ => 0,
        };
        params.extend([self.segments, special, self.stack_order]);
        params
    }

    pub fn string_param(&self) -> String {
        if self.category == Category::NumberDisplay { self.icon.clone() } else { String::new() }
    }

    pub fn runtime_config(&self) -> VariableFxConfig {
        let mut extra: FxExtra = self.style().extra.iter().map(|&(k, v)| (k.to_string(), v.to_string())).collect();
        let mut set = |key: &str, value: String| match extra.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = value,
            None => extra.push((key.to_string(), value)),
        };
        if self.segments > 0 {
            set("segments", self.segments.to_string());
        }
        match self.category {
            Category::LevellingProgress => set("sub_renderer", self.sub_renderer.to_string()),
            Category::NumberDisplay => {
                if !self.icon.is_empty() {
                    set("icon", self.icon.clone());
                }
                set("icon_alignment", self.icon_alignment.name().to_string());
            }
            _ => {}
        }
        VariableFxConfig {
            category_id: self.category.id(),
            style_id: self.style,
            color_id: self.color,
            width_id: self.width,
            renderer_id: self.renderer,
            default_min_value: i64::from(self.min),
            default_max_value: i64::from(self.max),
            extra,
            ..VariableFxConfig::default()
        }
    }
}

pub fn dynamic_color(color: ColorType) -> bool {
    matches!(color, ColorType::DynamicRedToGreen | ColorType::DynamicLevelling | ColorType::DynamicTeamColor)
}

pub fn has_choices<T>(options: &[T], default: i32) -> bool {
    options.len() > 1 && default != Width::NotApplicable.id()
}
