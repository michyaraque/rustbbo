use std::rc::Rc;

use assets::image::Rgba;
use proto::messages::{PictureFilter, PictureZoom};
use render::Quad;
use ui::layout::Node;
use ui::window::Window;

use super::effect_images::EffectImages;
use super::effects::{Effect, EffectKind, FilterType};
use super::finder::Env;
use super::pixels::{draw_over, scaled, zoomed};
use super::slider::{Pressed, StrengthSlider};
use super::slots::Photo;
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::text::TextCache;
use crate::host::Frame;
use crate::imaging::canvas::Canvas;
use crate::windows::{WindowPainter, text_width};

const ITEM_GRID: &str = "item_grid";
const GRID_CONTENT: &str = "_ITEMGRID";
const FRAME_CONTENT: &str = "_CONTENT";
const GRID_SPACING: &str = "7";
const TYPE_GAP: i32 = 6;
const TYPE_TOP: i32 = 50;
const TYPE_PREFIX: &str = "typebutton,";
const TEXT_WIDTH_MARGIN: i32 = 6;
const IMAGE: &str = "image";
const EFFECT_INFO: &str = "slider_effect_info";
const REMOVE: &str = "remove_effect_button";
const ACTIVE: &str = "active_indicator";
const SELECTED: &str = "selected_indicator";
const CONTENT: &str = "content";
const TOOL_TIP: &str = "tool_tip_caption";
const DEFAULT_STRENGTH: f64 = 0.5;
const ALPHA_MAX: f64 = 255.0;
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Cancel,
    Close,
    Help,
    Save,
    Zoom,
    Buy,
    Slider,
    Effect(String),
    RemoveEffect(String),
    Type(FilterType),
    Elsewhere,
}

pub fn classify(path: &[String]) -> Click {
    let known = path.iter().rev().find_map(|name| match name.as_str() {
        "cancel_button" => Some(Click::Cancel),
        "header_button_close" => Some(Click::Close),
        "help_button" | "header_button_help" => Some(Click::Help),
        "save_button" => Some(Click::Save),
        "zoom_button" => Some(Click::Zoom),
        "buy_button" | "purchase_button" => Some(Click::Buy),
        "slider_container" => Some(Click::Slider),
        name => FilterType::ALL.into_iter().find(|t| name.strip_prefix(TYPE_PREFIX) == Some(t.name())).map(Click::Type),
    });
    if let Some(click) = known {
        return click;
    }
    let effect = path.iter().position(|name| name == GRID_CONTENT).and_then(|grid| path.get(grid + 1));
    match effect {
        Some(name) if path.last().is_some_and(|last| last == REMOVE) => Click::RemoveEffect(name.clone()),
        Some(name) => Click::Effect(name.clone()),
        None => Click::Elsewhere,
    }
}

struct LabEffect {
    effect: &'static Effect,
    description: String,
    value: i32,
    on: bool,
    button: Node,
    slot: String,
    content: Canvas,
}

pub struct Locks<'a> {
    pub level: i32,
    pub caption: &'a str,
}

pub struct PhotoLab {
    pub window: Window,
    photo: Photo,
    canvas: Canvas,
    slider: StrengthSlider,
    effects: Vec<LabEffect>,
    selected: Option<usize>,
    listed: FilterType,
    zoom: PictureZoom,
    result: Rc<Rgba>,
    built: bool,
}

fn set_visible(button: &mut Node, name: &str, visible: bool) {
    if let Some(node) = button.find_mut(name) {
        node.visible = visible;
    }
}

impl LabEffect {
    fn strength(&self, range: i32) -> f64 {
        f64::from(self.value) / f64::from(range)
    }

    fn choose(&mut self, on: bool) {
        self.on = on;
        for name in [SELECTED, REMOVE, ACTIVE] {
            set_visible(&mut self.button, name, on);
        }
    }

    fn apply(&self, image: &mut Rgba, images: &EffectImages, strength: f64) {
        match self.effect.kind {
            EffectKind::Matrix(matrix) => matrix.at_strength(strength).apply(image),
            EffectKind::Composite(blend) => {
                if let Some(layer) = images.get(self.effect.name) {
                    draw_over(image, layer, blend, strength);
                }
            }
            EffectKind::Frame => {}
        }
    }
}

impl PhotoLab {
    pub fn new(ui: &UiContent, photo: Photo, env: &mut Env, screen: (i32, i32)) -> Self {
        let mut window = Window::new(ui.camera.lab.root.clone());
        if let Some(grid) = window.root.find_mut(ITEM_GRID).and_then(|g| g.find_tag_mut(GRID_CONTENT)) {
            grid.vars.insert("spacing".into(), GRID_SPACING.into());
        }
        for name in ["zoom_text", "save_text"] {
            fit_text(&mut window, name, ui, env.text);
        }
        let slider = StrengthSlider::new(&mut window);
        add_type_buttons(&mut window, &ui.camera.type_button.root);
        window.arrange();
        window.center(screen);
        let mut canvas = Canvas::new("lab");
        canvas.show(env.assets, (*photo.image).clone());
        let result = photo.image.clone();
        Self {
            window,
            photo,
            canvas,
            slider,
            effects: Vec::new(),
            selected: None,
            listed: FilterType::Color,
            zoom: PictureZoom::Normal,
            result,
            built: false,
        }
    }

    pub fn photo(&self) -> &Photo {
        &self.photo
    }

    pub fn image(&self) -> &Rgba {
        &self.result
    }

    pub fn zoom(&self) -> PictureZoom {
        self.zoom
    }

    pub fn is_built(&self) -> bool {
        self.built
    }

    pub fn dispose(&mut self, assets: &mut AssetStore) {
        self.canvas.clear(assets);
        for effect in &mut self.effects {
            effect.content.clear(assets);
        }
    }

    pub fn build(
        &mut self,
        template: &Node,
        effects: impl Iterator<Item = &'static Effect>,
        images: &EffectImages,
        locks: Locks,
        text: impl Fn(&str) -> Option<String>,
        assets: &mut AssetStore,
    ) {
        self.built = true;
        let range = self.slider.range();
        for effect in effects.filter(|e| e.kind != EffectKind::Frame) {
            let description = effect.description(&text);
            let mut button = template.clone();
            button.name = effect.name.into();
            let slot = format!("{CONTENT}_{}", effect.name);
            let size = button.find(CONTENT).map_or(0, |n| n.rect.w).unsigned_abs();
            if let Some(content) = button.find_mut(CONTENT) {
                content.name = slot.as_str().into();
            }
            let locked = locks.level < effect.level;
            let tip = if locked { format!("{} {}", locks.caption, effect.level) } else { description.clone() };
            button.vars.insert(TOOL_TIP.into(), tip.into());
            let value = (DEFAULT_STRENGTH * f64::from(range)) as i32;
            let content = Canvas::new(slot.as_str());
            let mut entry = LabEffect { effect, description, value, on: false, button, slot, content };
            if locked {
                set_visible(&mut entry.button, "lock_indicator", true);
            } else {
                if matches!(effect.kind, EffectKind::Composite(_)) && images.get(effect.name).is_none() {
                    continue;
                }
                let mut sample = (*self.photo.image).clone();
                entry.apply(&mut sample, images, 1.0);
                entry.content.show(assets, scaled(&sample, size, size));
            }
            self.effects.push(entry);
        }
        self.list(FilterType::Color);
    }

    fn refresh_grid(&mut self) {
        let buttons = self.effects.iter().filter(|e| self.listed.lists(e.effect.kind)).map(|e| e.button.clone()).collect();
        if let Some(grid) = self.window.root.find_mut(ITEM_GRID).and_then(|g| g.find_tag_mut(GRID_CONTENT)) {
            grid.children = buttons;
        }
        self.window.arrange();
    }

    fn unhighlight(&mut self) {
        if let Some(effect) = self.selected.and_then(|index| self.effects.get_mut(index)) {
            set_visible(&mut effect.button, SELECTED, false);
        }
    }

    pub fn list(&mut self, listed: FilterType) {
        self.unhighlight();
        self.listed = listed;
        for kind in FilterType::ALL {
            let name = format!("{TYPE_PREFIX}{}", kind.name());
            if let Some(border) = self.window.node_at_mut(&[&name, "active_border"]) {
                border.visible = kind == listed;
            }
        }
        if let Some(grid) = self.window.root.find_mut(ITEM_GRID).and_then(|g| g.find_tag_mut(GRID_CONTENT)) {
            grid.scroll = 0;
        }
        self.refresh_grid();
    }

    pub fn deselect(&mut self) {
        self.slider.hide(&mut self.window);
        self.unhighlight();
        self.refresh_grid();
    }

    pub fn choose(&mut self, name: &str, level: i32, images: &EffectImages, ui: &UiContent, env: &mut Env) {
        let Some(index) = self.effects.iter().position(|e| e.effect.name == name && e.effect.level <= level) else { return };
        self.unhighlight();
        self.selected = Some(index);
        self.effects[index].choose(true);
        self.slider.show(&mut self.window, self.effects[index].value);
        self.describe(ui, env.text);
        self.refresh_grid();
        self.render(images, env.assets);
    }

    pub fn remove(&mut self, name: &str, images: &EffectImages, assets: &mut AssetStore) {
        let Some(index) = self.effects.iter().position(|e| e.effect.name == name) else { return };
        self.effects[index].choose(false);
        if self.selected == Some(index) {
            self.slider.hide(&mut self.window);
            self.selected = None;
        }
        self.refresh_grid();
        self.render(images, assets);
    }

    fn describe(&mut self, ui: &UiContent, text: &mut TextCache) {
        let Some(effect) = self.selected.and_then(|index| self.effects.get(index)) else { return };
        let percent = (effect.strength(self.slider.range()) * PERCENT) as i32;
        self.window.caption(EFFECT_INFO, format!("{} {percent}%", effect.description));
        fit_text(&mut self.window, EFFECT_INFO, ui, text);
    }

    fn set_strength(&mut self, value: i32, images: &EffectImages, ui: &UiContent, env: &mut Env) {
        let Some(effect) = self.selected.and_then(|index| self.effects.get_mut(index)) else { return };
        effect.value = value;
        self.describe(ui, env.text);
        self.render(images, env.assets);
    }

    pub fn press(&mut self, (x, y): (i32, i32), images: &EffectImages, ui: &UiContent, env: &mut Env) -> Pressed {
        let pressed = self.slider.press(&mut self.window, x, y);
        if let Pressed::Shaft { value } = pressed {
            self.set_strength(value, images, ui, env);
        }
        pressed
    }

    pub fn drag(&mut self, x: i32) {
        self.slider.drag(&mut self.window, x);
    }

    pub fn release(&mut self, images: &EffectImages, ui: &UiContent, env: &mut Env) {
        if let Some(value) = self.slider.release(&self.window) {
            self.set_strength(value, images, ui, env);
        }
    }

    pub fn toggle_zoom(&mut self, images: &EffectImages, assets: &mut AssetStore) {
        self.zoom = match self.zoom {
            PictureZoom::Normal => PictureZoom::Double,
            PictureZoom::Double => PictureZoom::Normal,
        };
        self.render(images, assets);
    }

    fn render(&mut self, images: &EffectImages, assets: &mut AssetStore) {
        let mut image = match self.zoom {
            PictureZoom::Normal => (*self.photo.image).clone(),
            PictureZoom::Double => zoomed(&self.photo.image),
        };
        let range = self.slider.range();
        for effect in self.effects.iter().filter(|e| e.on) {
            effect.apply(&mut image, images, effect.strength(range));
        }
        self.canvas.show(assets, image.clone());
        self.result = Rc::new(image);
    }

    pub fn chosen(&self) -> Vec<&'static str> {
        self.effects.iter().filter(|e| e.on).map(|e| e.effect.name).collect()
    }

    pub fn filters(&self) -> Vec<PictureFilter> {
        let range = self.slider.range();
        let alpha = |effect: &LabEffect| (effect.strength(range) * ALPHA_MAX) as i32;
        self.effects.iter().filter(|e| e.on).map(|e| PictureFilter { name: e.effect.name.into(), alpha: Some(alpha(e)) }).collect()
    }

    pub fn draw(&mut self, ui: &UiContent, env: &mut Env, frame: &mut Frame) {
        if !self.window.visible {
            return;
        }
        let image: Vec<Quad> = self.canvas.quad(env.assets).into_iter().collect();
        let listed = self.listed;
        let contents: Vec<(&str, Vec<Quad>)> = self
            .effects
            .iter_mut()
            .filter(|e| listed.lists(e.effect.kind))
            .map(|e| (e.slot.as_str(), e.content.quad(env.assets).into_iter().collect()))
            .collect();
        let mut bitmaps: Vec<(&str, &[Quad])> = vec![(IMAGE, &image)];
        bitmaps.extend(contents.iter().map(|(name, quads)| (*name, quads.as_slice())));
        WindowPainter::new(ui, env.assets, env.text, &mut frame.overlay).with_bitmaps(&bitmaps).window(&mut self.window, env.ui);
    }
}

fn fit_text(window: &mut Window, name: &str, ui: &UiContent, text: &mut TextCache) {
    let Some(node) = window.node_mut(name) else { return };
    let width = text_width(ui, text, node) + TEXT_WIDTH_MARGIN;
    let height = node.rect.h;
    node.resize_aligned(width, height);
}

fn add_type_buttons(window: &mut Window, template: &Node) {
    let content = window.root.find_tag(FRAME_CONTENT).map_or(0, |n| n.rect.x);
    let Some(grid) = window.root.find(ITEM_GRID).map(|n| n.rect) else { return };
    let count = FilterType::ALL.len() as i32;
    let step = template.rect.w + TYPE_GAP;
    let mut x = content + grid.x + (grid.w - (count * step - TYPE_GAP)) / 2;
    for kind in FilterType::ALL {
        let mut button = template.clone();
        button.name = format!("{TYPE_PREFIX}{}", kind.name()).into();
        button.vars.insert(TOOL_TIP.into(), kind.name().into());
        if let Some(icon) = button.find_mut("icon") {
            icon.vars.insert("asset_uri".into(), kind.icon().into());
        }
        (button.rect.x, button.rect.y) = (x, TYPE_TOP);
        window.root.children.push(button);
        x += step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_reach_the_effect_or_the_named_button() {
        let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["bgBorder", ITEM_GRID, GRID_CONTENT, "color_1"])), Click::Effect("color_1".into()));
        assert_eq!(classify(&path(&["bgBorder", ITEM_GRID, GRID_CONTENT, "color_1", REMOVE])), Click::RemoveEffect("color_1".into()));
        assert_eq!(classify(&path(&["bgBorder", "typebutton,composite"])), Click::Type(FilterType::Composite));
        assert_eq!(classify(&path(&["bgBorder", "zoom_button"])), Click::Zoom);
        assert_eq!(classify(&path(&["bgBorder"])), Click::Elsewhere);
    }
}
