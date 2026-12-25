use ahash::AHashMap;
use proto::messages::{GetPetCommands, GetPetInfo, PetCommands, UnitKind};
use render::Quad;
use ui::layout::Node;
use ui::skin::State;
use ui::window::{Context, Window};

use super::pet_view;
use crate::host::{Ctx, Event, Frame};
use crate::imaging::pet_image::{PetImages, PetLook, pet_figure};
use crate::windows::WindowPainter;

const DISABLE_SECONDS: f64 = 1.1;
const DEFAULT_LOCATION: (i32, i32) = (100, 70);
const SKILL_COLORS: (u32, u32) = (8_734_654, 10_513_106);
const HORSE: i32 = 15;
const CONTAINER: &str = "commands_container";
const IMAGE_SLOT: &str = "avatar_image";
const SKILL_SLOT: &str = "status_skill_bitmap";
const COMMAND_PREFIX: &str = "pet_command_";
const ROW_HEIGHT: i32 = 25;
const SECOND_COLUMN: i32 = 86;
const CHROME: i32 = 160;
const CHROME_ENHANCED: i32 = 180;
const HELP_LINK: &str = "habbopages/help/pets/training";
const IMAGE_DIRECTION: i32 = 90;
const IMAGE_SCALE: i32 = 64;

#[derive(Debug, Clone, PartialEq)]
pub struct Skill {
    pub pet_type: i32,
    pub progress: f64,
    pub span: f64,
}

pub struct ForPet<'a> {
    pub id: i32,
    pub name: &'a str,
    pub figure: &'a str,
    pub skill: Skill,
}

#[derive(Default)]
pub struct Training {
    window: Option<Window>,
    template: Option<Node>,
    pet_id: i32,
    pet_name: String,
    figure: String,
    commands: AHashMap<i32, PetCommands>,
    reenable_at: Option<f64>,
    drag: Option<(i32, i32)>,
    images: PetImages,
    image: Vec<Quad>,
    image_size: Option<(i32, i32)>,
    skill_bar: Vec<Quad>,
}

pub fn lower_threshold(level: i32, thresholds: &[i32]) -> i32 {
    thresholds.iter().copied().take_while(|&t| t <= level).last().unwrap_or(0)
}

pub fn upper_threshold(level: i32, thresholds: &[i32]) -> i32 {
    let lower = lower_threshold(level, thresholds);
    match thresholds.iter().position(|&t| t == lower) {
        Some(i) if i + 1 < thresholds.len() => thresholds[i + 1],
        Some(_) => lower,
        None => thresholds.first().copied().unwrap_or(lower),
    }
}

pub fn command_slot(index: usize) -> (i32, i32) {
    let row = (index / 2) as i32 * ROW_HEIGHT;
    if index % 2 == 1 { (SECOND_COLUMN, row) } else { (0, row) }
}

impl Training {
    pub fn visible(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.visible)
    }

    pub fn pet_id(&self) -> i32 {
        self.pet_id
    }

    pub fn show(&mut self, ctx: &Ctx, visible: bool) {
        if visible && self.window.is_none() {
            let Some(boot) = ctx.state.boot.as_ref() else { return };
            let mut window = Window::new(boot.content.ui.pets.commands.root.clone()).in_context(Context::Widgets);
            self.template = window.node_mut(CONTAINER).and_then(|c| (!c.children.is_empty()).then(|| c.children.remove(0)));
            let r = window.root.rect;
            window.origin = (DEFAULT_LOCATION.0 - r.x, DEFAULT_LOCATION.1 - r.y);
            self.window = Some(window);
        }
        if let Some(w) = self.window.as_mut() {
            w.visible = visible;
        }
        self.reenable_at = None;
    }

    pub fn close(&mut self) {
        self.window = None;
        self.drag = None;
    }

    pub fn show_for_pet(&mut self, ctx: &mut Ctx, pet: ForPet) {
        let enhanced = flag(ctx, "pet.enhancements.enabled");
        let Some(window) = self.window.as_mut() else { return };
        window.show("status_skill_container", enhanced && pet.skill.pet_type == HORSE);
        let (value, max) = (pet.skill.progress * 100.0, pet.skill.span * 100.0);
        window.caption("status_skill_value_text", format!("{value}/{max}"));
        let next = ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(&format!("infostand.pet.text.skill.next.{}", pet.skill.pet_type)));
        window.caption("status_skill_text", next.unwrap_or_default());
        pet_view::bar(value, max, SKILL_COLORS, ctx.state.text.white, &mut self.skill_bar);
        if self.pet_id == pet.id {
            return;
        }
        self.pet_id = pet.id;
        self.pet_name = pet.name.to_string();
        self.figure = pet.figure.to_string();
        self.image_size = None;
        window.caption("pet_name", pet.name);
        match self.commands.get(&pet.id).cloned() {
            Some(commands) => self.apply(ctx, &commands),
            None => {
                self.disable_all();
                ctx.post(&GetPetCommands(pet.id));
            }
        }
    }

    pub fn set_commands(&mut self, ctx: &Ctx, commands: PetCommands) {
        let id = commands.pet_id;
        if id == self.pet_id {
            self.apply(ctx, &commands);
            self.reenable_at = None;
        }
        self.commands.insert(id, commands);
    }

    fn apply(&mut self, ctx: &Ctx, commands: &PetCommands) {
        let enhanced = flag(ctx, "pet.enhancements.enabled");
        let texts = ctx.state.boot.as_ref().map(|b| &b.gamedata.texts);
        let (Some(window), Some(template)) = (self.window.as_mut(), self.template.as_ref()) else { return };
        let Some(container) = window.node_mut(CONTAINER) else { return };
        for child in &mut container.children {
            child.visible = false;
        }
        for (i, id) in commands.all.iter().enumerate() {
            if container.children.len() <= i {
                container.children.push(template.clone());
            }
            let button = &mut container.children[i];
            button.name = format!("{COMMAND_PREFIX}{id}").into();
            button.visible = true;
            button.set_caption(&texts.and_then(|t| t.get(&format!("pet.command.{id}"))).unwrap_or_default());
            button.state = if commands.enabled.contains(id) { State::Default } else { State::Disabled };
            (button.rect.x, button.rect.y) = command_slot(i);
        }
        let lowest = container.children.iter().filter(|c| c.visible).map(|c| c.rect.y + c.rect.h).max().unwrap_or(0);
        container.rect.h = lowest;
        let width = window.root.rect.w;
        window.root.resize(width, lowest + if enhanced { CHROME_ENHANCED } else { CHROME });
        window.arrange();
    }

    fn disable_all(&mut self) {
        if let Some(container) = self.window.as_mut().and_then(|w| w.node_mut(CONTAINER)) {
            for child in &mut container.children {
                child.state = State::Disabled;
            }
        }
    }

    pub fn press(&mut self, ctx: &Ctx, x: i32, y: i32) -> bool {
        let Some(w) = self.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y)) else { return false };
        if w.drag_handle(x, y) {
            self.drag = Some((x - w.origin.0, y - w.origin.1));
        }
        true
    }

    pub fn release(&mut self) {
        self.drag = None;
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        let Some(w) = self.window.as_mut().filter(|w| w.visible) else { return };
        if let Some((dx, dy)) = self.drag {
            w.origin = (x - dx, y - dy);
        }
        w.hover(x, y, false);
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(w) = self.window.as_ref().filter(|w| w.visible && w.accepts(&ctx.state.ui, x, y)) else { return false };
        let Some(path) = w.hit(x, y) else { return true };
        let has = |name: &str| path.iter().any(|p| p == name);
        if has("header_button_close") {
            self.show(ctx, false);
        } else if has("header_button_help") {
            ctx.emit(Event::ClientLink(HELP_LINK.into()));
        } else if has(IMAGE_SLOT) {
            if ctx.state.units.map.values().any(|u| u.info.kind == UnitKind::Pet && u.info.web_id == self.pet_id) {
                ctx.post(&GetPetInfo(self.pet_id));
            }
            ctx.emit(Event::PetUpdateRequested { pet_id: self.pet_id });
        } else if let Some(id) = path.iter().find_map(|p| p.strip_prefix(COMMAND_PREFIX)).and_then(|id| id.parse::<i32>().ok()) {
            let enabled = w.root.find(&format!("{COMMAND_PREFIX}{id}")).is_some_and(|b| b.state != State::Disabled);
            if enabled {
                let command = ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(&format!("pet.command.{id}"))).unwrap_or_default();
                ctx.emit(Event::SendChat(format!("{} {command}", self.pet_name).trim().to_string()));
                self.disable_all();
                self.reenable_at = Some(ctx.time() + DISABLE_SECONDS);
            }
        }
        true
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.visible() {
            return;
        }
        if self.reenable_at.is_some_and(|t| ctx.time() >= t) {
            self.reenable_at = None;
            if let Some(commands) = self.commands.get(&self.pet_id).cloned() {
                self.apply(ctx, &commands);
            }
        }
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.clone() else { return };
        if self.image_size.is_none() {
            let figure = pet_figure(&self.figure);
            let look = PetLook { figure: &figure, direction: IMAGE_DIRECTION, scale: IMAGE_SCALE, full_body: true, posture: None };
            self.image_size = self.images.render(&mut state.assets, &boot.gamedata, look, &mut self.image).map(|s| (s.w, s.h));
            if let (Some((w, h)), Some(slot)) = (self.image_size, self.window.as_ref().and_then(|w| w.root.find(IMAGE_SLOT))) {
                let (x, y) = (((slot.rect.w - w) as f32 / 2.0).round(), ((slot.rect.h - h) as f32 / 2.0).round());
                let clip = render::Clip::Rect { x: 0.0, y: 0.0, w: slot.rect.w as f32, h: slot.rect.h as f32 };
                for q in &mut self.image {
                    *q = q.translated(x, y).clip(clip);
                }
            }
        }
        let Some(window) = self.window.as_mut() else { return };
        let slots: [(&str, &[Quad]); 2] = [(IMAGE_SLOT, &self.image), (SKILL_SLOT, &self.skill_bar)];
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(window, &mut state.ui);
    }
}

fn flag(ctx: &Ctx, key: &str) -> bool {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).is_some_and(|v| v == "true" || v == "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_thresholds_bracket_the_level() {
        let thresholds = [2, 5, 8];
        assert_eq!((lower_threshold(6, &thresholds), upper_threshold(6, &thresholds)), (5, 8));
        assert_eq!((lower_threshold(1, &thresholds), upper_threshold(1, &thresholds)), (0, 2));
        assert_eq!((lower_threshold(9, &thresholds), upper_threshold(9, &thresholds)), (8, 8));
        assert_eq!(upper_threshold(3, &[]), 0);
    }

    #[test]
    fn command_buttons_fill_two_columns() {
        assert_eq!(command_slot(0), (0, 0));
        assert_eq!(command_slot(1), (SECOND_COLUMN, 0));
        assert_eq!(command_slot(2), (0, ROW_HEIGHT));
        assert_eq!(command_slot(5), (SECOND_COLUMN, 2 * ROW_HEIGHT));
    }
}
