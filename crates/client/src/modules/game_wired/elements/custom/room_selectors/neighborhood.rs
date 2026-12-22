use super::super::super::super::controls::NumberInput;
use super::super::super::super::form::{Block, Control, ControlId, Form, List, ToggleAsset, section};
use super::super::super::super::neighborhood::{DrawMode, Floor, FloorDrawing, Size};
use super::super::super::super::sources;
use super::super::{Def, Logic, Request, furni_or_users, named_number, number_value, p, set_number};

const FIRST_TILE_PARAM: usize = 3;
const ROOT_LIMIT: i32 = 64;
const ROOT_WIDTH: i32 = 20;
const BIG_WIDTH_MODIFIER: f32 = 1.7;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InNeighborhood {
    user_source: bool,
    modes: [ControlId; DrawMode::ALL.len()],
    size: ControlId,
    drawing: ControlId,
    root: (ControlId, ControlId),
    shown: Size,
}

fn floor(form: &Form, id: ControlId) -> Option<&FloorDrawing> {
    match form.control(id) {
        Some(Control::Floor(drawing)) => Some(drawing),
        _ => None,
    }
}

fn button(form: &mut Form, asset: &'static str) -> ControlId {
    form.add(Control::Toggle(ToggleAsset { asset, selected: false }))
}

impl InNeighborhood {
    fn draw(&self, form: &mut Form, change: impl FnOnce(&mut FloorDrawing)) {
        if let Some(Control::Floor(drawing)) = form.control_mut(self.drawing) {
            change(drawing);
        }
    }

    fn set_mode(&self, form: &mut Form, mode: DrawMode) {
        self.draw(form, |d| d.set_mode(mode));
        for (id, shown) in self.modes.into_iter().zip(DrawMode::ALL) {
            if let Some(Control::Toggle(button)) = form.control_mut(id) {
                button.selected = shown == mode;
            }
        }
    }

    fn refresh_size(&mut self, form: &mut Form) {
        let Some((size, fits)) = floor(form, self.drawing).map(|d| (d.size(), d.floor().fits(Size::Small))) else { return };
        self.shown = size;
        form.set_section_disabled(self.size, !fits);
        if let Some(Control::Toggle(button)) = form.control_mut(self.size) {
            button.asset = match size {
                Size::Small => "enlarge_image",
                Size::Big => "reduce_image",
            };
        }
    }

    fn show_root(&self, form: &mut Form, root: (i32, i32)) {
        set_number(form, self.root.0, root.0);
        set_number(form, self.root.1, root.1);
    }
}

impl Logic for InNeighborhood {
    fn build(form: &mut Form) -> Self {
        let metrics = form.metrics();
        let modes = DrawMode::ALL.map(|mode| button(form, mode.asset()));
        let size = button(form, "enlarge_image");
        let drawing = form.add(Control::Floor(Box::default()));
        let [add, remove, reference] = modes.map(Block::Control);
        let buttons = List::line(vec![add, remove, Block::VerticalSplitter, reference, Block::Right(Box::new(Block::Control(size)))])
            .spaced(metrics.generic_horizontal_spacing);
        let editor = List::vertical(vec![Block::List(buttons), Block::Control(drawing)]).spaced(metrics.generic_vertical_spacing);
        let input = || NumberInput::new(0, -ROOT_LIMIT, ROOT_LIMIT, ROOT_WIDTH, 0, false);
        let (x, x_block) = named_number(form, input(), "x:");
        let (y, y_block) = named_number(form, input(), "y:");
        let root = List::line(vec![x_block, y_block]).spaced(metrics.generic_horizontal_spacing);
        form.blocks.push(section(
            p("neighborhood_selection"),
            Block::List(List::vertical(vec![Block::List(editor), Block::Right(Box::new(Block::List(root)))])),
        ));
        let element = Self { user_source: false, modes, size, drawing, root: (x, y), shown: Size::Small };
        element.set_mode(form, DrawMode::Add);
        element
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        self.user_source = def.flag(0);
        let root = (def.int(1), def.int(2));
        let tiles = Floor::parse(def.def.int_params.get(FIRST_TILE_PARAM..).unwrap_or_default());
        self.draw(form, |d| {
            d.set_root(root);
            d.open(tiles, def.context.neighborhood);
        });
        self.show_root(form, root);
        self.set_mode(form, DrawMode::Add);
        self.refresh_size(form);
    }

    fn merged_type(&self, _form: &Form, _id: usize) -> i32 {
        furni_or_users(self.user_source)
    }

    fn set_merged_type(&mut self, _form: &mut Form, _id: usize, target: i32) {
        self.user_source = target == sources::USERS;
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let Some(drawing) = floor(form, self.drawing) else { return Vec::new() };
        let (x, y) = drawing.root();
        let mut params = vec![i32::from(self.user_source), x, y];
        params.extend(drawing.floor().params());
        params
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.root.0 || control == self.root.1 {
            let root = (number_value(form, self.root.0), number_value(form, self.root.1));
            self.draw(form, |d| d.set_root(root));
        } else if control == self.drawing {
            let placed = floor(form, self.drawing).filter(|d| d.mode() == DrawMode::Root).map(FloorDrawing::root);
            if let Some(root) = placed {
                self.show_root(form, root);
            }
            self.refresh_size(form);
        }
        Request::None
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if let Some(index) = self.modes.iter().position(|&id| id == control) {
            self.set_mode(form, DrawMode::ALL[index]);
            return Request::None;
        }
        if control != self.size {
            return Request::None;
        }
        let size = self.shown.other();
        self.draw(form, |d| d.set_size(size));
        self.refresh_size(form);
        Request::PreferNeighborhood(size)
    }

    fn width_modifier(&self) -> Option<f32> {
        (self.shown == Size::Big).then_some(BIG_WIDTH_MODIFIER)
    }
}
