use super::super::super::super::area::AreaRequest;
use super::super::super::super::form::{Block, Caption, Control, ControlId, Form, Ink, List, Text, section};
use super::super::{Captured, Def, Logic, Request, p};
use crate::scene::area_selection::Area;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InArea {
    select: ControlId,
    clear: ControlId,
    area: Area,
}

fn button(form: &mut Form, caption: Caption) -> ControlId {
    let id = form.add(Control::Button(caption));
    form.set_section_disabled(id, true);
    id
}

impl Logic for InArea {
    fn build(form: &mut Form) -> Self {
        let metrics = form.metrics();
        let info = Text::multiline(p("area_selection.info")).colored(Ink::Soft);
        let select = button(form, p("area_selection.select"));
        let clear = button(form, p("area_selection.clear"));
        let buttons = List::line(vec![Block::Control(select), Block::Control(clear)]).spaced(metrics.button_row_spacing);
        form.blocks.push(section(p("area_selection"), Block::List(List::vertical(vec![Block::Text(info), Block::List(buttons)]))));
        Self { select, clear, area: Area::default() }
    }

    fn edit_start(&mut self, def: &Def, _form: &mut Form) {
        self.area = Area { x: def.int(0), y: def.int(1), width: def.int(2), length: def.int(3) };
    }

    fn opened(&self) -> Request {
        Request::Area(AreaRequest::Activate(self.area))
    }

    fn closed(&self) -> Request {
        Request::Area(AreaRequest::Release)
    }

    fn int_params(&self, _form: &Form) -> Vec<i32> {
        vec![self.area.x, self.area.y, self.area.width, self.area.length]
    }

    fn pressed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.select {
            form.set_section_disabled(self.select, true);
            return Request::Area(AreaRequest::Select);
        }
        if control == self.clear { Request::Area(AreaRequest::Clear) } else { Request::None }
    }

    fn area(&self) -> Option<(ControlId, Area)> {
        Some((self.select, self.area))
    }

    fn captured(&mut self, form: &mut Form, value: Captured) {
        match value {
            Captured::AreaReady => {
                form.set_section_disabled(self.select, false);
                form.set_section_disabled(self.clear, false);
            }
            Captured::Area(area) => {
                form.set_section_disabled(self.select, false);
                self.area = area;
            }
            _ => {}
        }
    }
}
