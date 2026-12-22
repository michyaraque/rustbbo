use super::super::super::super::form::{
    Block, Caption, Control, ControlId, DropdownOption, Form, HeaderOption, List, Padded, PaddedFrame, Section, Text, TextWidth, section,
};
use super::super::super::super::fx_preview::FxPreview;
use super::super::super::super::hierarchy::{Hierarchy, Leaf, grouped};
use super::super::super::super::variable_fx::ids::{Category, ColorType};
use super::super::super::super::variable_fx::styles::Style;
use super::super::{dropdown, dropdown_value, p};
use super::state::{EditorState, IconAlignment, MAX_SEGMENTS, dynamic_color, has_choices, segmented};

const NOT_APPLICABLE: i32 = -1;
const SETTINGS_PADDING: (i32, i32) = (6, 5);
const PREVIEW_PADDING: (i32, i32) = (5, 5);
const ICONS: [&str; 64] = [
    "",
    "battery",
    "burning",
    "cash",
    "cooldown",
    "droplet",
    "energy",
    "eye",
    "fish",
    "food",
    "freezing",
    "gems",
    "gold",
    "health",
    "honor",
    "magic",
    "mana",
    "poison",
    "repairing",
    "reputation",
    "shield",
    "stamina",
    "star_power",
    "stealth",
    "timeleft",
    "upgrading",
    "wooden_logs",
    "ranch.aubergine",
    "ranch.carrot",
    "ranch.corn",
    "ranch.egg",
    "ranch.grape",
    "ranch.potato",
    "ranch.pumpkin",
    "ranch.sapling",
    "ranch.tomato",
    "ranch.wheat",
    "xmas26.bauble_red",
    "xmas26.bauble_blue",
    "xmas26.bauble_green",
    "xmas26.bauble_gold",
    "xmas26.bell",
    "xmas26.candycane",
    "xmas26.coal",
    "xmas26.cookie",
    "xmas26.gingerbreadman",
    "xmas26.ice_cube",
    "xmas26.key",
    "xmas26.list",
    "xmas26.present_green",
    "xmas26.present_red",
    "xmas26.present_blue",
    "xmas26.present_purple",
    "xmas26.present_pink",
    "xmas26.present_orange",
    "xmas26.present_gold",
    "xmas26.santahat",
    "xmas26.snowball",
    "xmas26.stocking",
    "xmas26.ticket_red",
    "xmas26.ticket_blue",
    "xmas26.ticket_orange",
    "xmas26.ticket_green",
    "xmas26.tree",
];

fn fx(name: &str) -> Caption {
    p(&format!("variablefx.{name}"))
}

fn not_applicable() -> Vec<DropdownOption> {
    vec![DropdownOption::new(NOT_APPLICABLE, fx("not_applicable"))]
}

fn options(kind: &str, ids: impl IntoIterator<Item = i32>) -> Vec<DropdownOption> {
    ids.into_iter().map(|id| DropdownOption::new(id, fx(&format!("{kind}.{id}")))).collect()
}

fn color_options(category: Category, style: &Style) -> Vec<DropdownOption> {
    let caption = |color: &ColorType| {
        let name = fx(&format!("color.{}", color.id()));
        let prefix = if dynamic_color(*color) {
            "color.prefix.dynamic"
        } else if color.is_metallic() && category != Category::NumberDisplay {
            "color.prefix.metallic"
        } else {
            return name;
        };
        Caption::Joined(vec![fx(prefix), name])
    };
    style.colors.iter().map(|c| DropdownOption::new(c.id(), caption(c))).collect()
}

fn segment_options() -> Vec<DropdownOption> {
    let unspecified = DropdownOption::new(0, fx("visualization.segments.not_specified"));
    std::iter::once(unspecified).chain((1..=MAX_SEGMENTS).map(|n| DropdownOption::new(n, Caption::Raw(n.to_string())))).collect()
}

fn group_label(group: &str) -> Caption {
    fx(&format!("icon.{group}"))
}

fn style_leaves(category: Category) -> impl Iterator<Item = Leaf> {
    category.styles().iter().map(move |style| Leaf {
        path: style.icon(),
        label: fx(&format!("style.{}.{}", category.name(), style.id)),
        value: style.id.to_string(),
    })
}

fn icon_leaves() -> impl Iterator<Item = Leaf> {
    ICONS.iter().map(|&icon| Leaf { path: icon, label: group_label(if icon.is_empty() { "none" } else { icon }), value: icon.into() })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Setting {
    Color,
    Width,
    Renderer,
    SubRenderer,
    Segments,
    Icon,
    IconAlignment,
}

impl Setting {
    const ALL: [Self; 7] = [Self::Color, Self::Width, Self::Renderer, Self::SubRenderer, Self::Segments, Self::Icon, Self::IconAlignment];

    fn caption(self) -> Caption {
        fx(match self {
            Self::Color => "visualization.color",
            Self::Width => "visualization.width",
            Self::Renderer => "visualization.renderer",
            Self::SubRenderer => "visualization.sub_renderer",
            Self::Segments => "visualization.segments",
            Self::Icon => "visualization.icon",
            Self::IconAlignment => "visualization.icon_alignment",
        })
    }

    fn used_by(self, category: Category) -> bool {
        category.styles().iter().any(|style| match self {
            Self::Color => style.has_colors(),
            Self::Width => style.has_widths(),
            Self::Renderer => style.renderers.len() > 1,
            Self::SubRenderer => !style.sub_renderers().is_empty(),
            Self::Segments => !style.sub_renderers().is_empty() || style.renderers.iter().any(|r| segmented(r.id())),
            Self::Icon | Self::IconAlignment => category == Category::NumberDisplay,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visualization {
    style: ControlId,
    preview: ControlId,
    settings: Vec<(Setting, ControlId)>,
}

impl Visualization {
    pub fn build(form: &mut Form, category: Category) -> Self {
        let mut styles = Hierarchy::default();
        styles.set_options(grouped(style_leaves(category), group_label));
        let style = form.add(Control::Hierarchy(styles));
        let preview = form.add(Control::FxPreview(Box::<FxPreview>::default()));
        let shown: Vec<Setting> = Setting::ALL.into_iter().filter(|s| s.used_by(category)).collect();
        let captions: Vec<Caption> = shown.iter().map(|s| s.caption()).collect();
        let mut settings = Vec::with_capacity(shown.len());
        let mut rows = Vec::with_capacity(shown.len());
        for setting in shown {
            let control = if setting == Setting::Icon {
                let mut icons = Hierarchy::default();
                icons.set_options(grouped(icon_leaves(), group_label));
                form.add(Control::Hierarchy(icons))
            } else {
                dropdown(form, Vec::new())
            };
            let label = Text { width: TextWidth::Widest(captions.clone()), ..Text::stretch(setting.caption()) };
            rows.push(Block::List(List::row(vec![Block::Text(label), Block::Control(control)]).keyed(control)));
            settings.push((setting, control));
        }
        let title = Text { bold: true, ..Text::multiline(fx("visualization")) }.colored(form.metrics().soft_text_color);
        let spacing = form.metrics().generic_vertical_spacing;
        let list = List::vertical(vec![Block::Text(title), Block::List(List::vertical(rows).spaced(spacing))]).spaced(spacing);
        let framed = Padded::block(PaddedFrame::Border, SETTINGS_PADDING, Block::List(list));
        let content = List::vertical(vec![Block::Control(preview), framed]).spaced(spacing);
        let content = Padded::block(PaddedFrame::Surrounding, PREVIEW_PADDING, Block::List(content));
        if let Block::Section(s) = section(fx("visualization.style"), content) {
            let title_y_offset = form.metrics().named_dropdown_offset;
            form.blocks.push(Block::Section(Section { left: Some(HeaderOption::Fill(style)), title_y_offset, ..s }));
        }
        Self { style, preview, settings }
    }

    pub fn owns(&self, control: ControlId) -> bool {
        control == self.style || self.settings.iter().any(|&(_, c)| c == control)
    }

    pub fn is_preview(&self, control: ControlId) -> bool {
        control == self.preview
    }

    pub fn init(&self, form: &mut Form, state: &EditorState) {
        if let Some(&(_, icon)) = self.settings.iter().find(|(s, _)| *s == Setting::Icon)
            && let Some(h) = form.hierarchy_mut(icon)
        {
            h.select(if ICONS.contains(&state.icon.as_str()) { &state.icon } else { "" });
        }
        self.show(form, state);
        self.refresh_preview(form, state);
    }

    pub fn refresh_preview(&self, form: &mut Form, state: &EditorState) {
        if let Some(preview) = form.fx_preview_mut(self.preview) {
            preview.refresh(state.runtime_config());
        }
    }

    pub fn randomize_preview(&self, form: &mut Form, state: &EditorState) {
        if let Some(preview) = form.fx_preview_mut(self.preview) {
            preview.randomize(&state.runtime_config());
        }
    }

    pub fn apply(&self, form: &Form, state: &mut EditorState) {
        let chosen = |id: ControlId| form.hierarchy(id).map(|h| h.value.as_str()).unwrap_or_default();
        state.style = chosen(self.style).parse().unwrap_or(0);
        for &(setting, control) in &self.settings {
            if form.is_disabled(&Block::Control(control)) {
                if setting == Setting::Segments {
                    state.segments = 0;
                }
                continue;
            }
            match setting {
                Setting::Color => state.color = dropdown_value(form, control),
                Setting::Width => state.width = dropdown_value(form, control),
                Setting::Renderer => state.renderer = dropdown_value(form, control),
                Setting::SubRenderer => state.sub_renderer = dropdown_value(form, control),
                Setting::Segments => state.segments = dropdown_value(form, control),
                Setting::Icon => state.icon = chosen(control).to_string(),
                Setting::IconAlignment => state.icon_alignment = IconAlignment::from_id(dropdown_value(form, control)),
            }
        }
    }

    pub fn show(&self, form: &mut Form, state: &EditorState) {
        let style = state.style();
        if let Some(h) = form.hierarchy_mut(self.style) {
            h.select(&state.style.to_string());
        }
        let subs = style.sub_renderers();
        let segments = segmented(state.segment_renderer());
        for &(setting, control) in &self.settings {
            let (choices, selected, editable) = match setting {
                Setting::Color => (color_options(state.category, style), state.color, has_choices(style.colors, style.color.id())),
                Setting::Width => (
                    options("width", style.widths.iter().map(|w| w.id())),
                    state.width,
                    has_choices(style.widths, style.width.id()) && !(segments && state.segments > 0),
                ),
                Setting::Renderer => (
                    options("renderer", style.renderers.iter().map(|r| r.id())),
                    state.renderer,
                    has_choices(style.renderers, style.renderer.id()),
                ),
                Setting::SubRenderer => {
                    (options("renderer", subs.iter().map(|r| r.id())), state.sub_renderer, has_choices(subs, state.sub_renderer))
                }
                Setting::Segments if segments => (segment_options(), state.segments, true),
                Setting::Segments => (not_applicable(), NOT_APPLICABLE, false),
                Setting::Icon => continue,
                Setting::IconAlignment => {
                    let alignments =
                        IconAlignment::ALL.iter().map(|a| DropdownOption::new(a.id(), fx(&format!("icon_alignment.{}", a.name()))));
                    (alignments.collect(), state.icon_alignment.id(), true)
                }
            };
            if let Some(d) = form.dropdown_mut(control) {
                d.reinit(choices, selected);
            }
            form.set_section_disabled(control, !editable);
        }
    }
}
