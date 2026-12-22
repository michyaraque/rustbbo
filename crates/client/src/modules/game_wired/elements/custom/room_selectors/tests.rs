use proto::messages::{Specifics, WiredKind};

use super::super::super::super::area::AreaRequest;
use super::super::super::super::form::{Control, ControlId, Form};
use super::super::super::tests::def;
use super::super::super::{EditContext, Element, find};
use super::super::{Captured, Request};
use crate::scene::area_selection::Area;

const SELECTOR: Specifics = Specifics::Selector { filter: false, invert: false };

fn open(code: i32, ints: &[i32]) -> (Element, Form) {
    let mut form = Form::default();
    let mut element = find(WiredKind::Selector, code).unwrap().build(&mut form);
    element.edit_start(&def(code, ints.to_vec(), "", SELECTOR), EditContext::default(), &mut form);
    (element, form)
}

fn buttons(form: &Form) -> Vec<ControlId> {
    form.controls.iter().enumerate().filter(|(_, c)| matches!(c, Control::Button(_))).map(|(i, _)| ControlId(i)).collect()
}

#[test]
fn area_selectors_keep_their_area() {
    for code in [7, 13] {
        let (element, form) = open(code, &[3, 4, 5, 6]);
        assert_eq!(element.int_params(&form), vec![3, 4, 5, 6]);
        assert_eq!((element.string_param(&form), element.variable_ids(&form)), (String::new(), Vec::new()));
        let area = Area { x: 3, y: 4, width: 5, length: 6 };
        assert_eq!(element.opened(), Request::Area(AreaRequest::Activate(area)));
        assert_eq!(element.closed(), Request::Area(AreaRequest::Release));
    }
}

#[test]
fn the_area_buttons_follow_the_room_selection() {
    let (mut element, mut form) = open(7, &[0, 0, 0, 0]);
    let [select, clear] = buttons(&form)[..] else { panic!("two buttons") };
    assert!(form.enabled_controls().is_empty());
    element.captured(&mut form, Captured::AreaReady);
    assert_eq!(form.enabled_controls(), vec![select, clear]);
    assert_eq!(element.pressed(&mut form, select), Request::Area(AreaRequest::Select));
    assert_eq!(form.enabled_controls(), vec![clear]);
    element.captured(&mut form, Captured::Area(Area { x: 1, y: 2, width: 3, length: 2 }));
    assert_eq!(form.enabled_controls(), vec![select, clear]);
    assert_eq!(element.int_params(&form), vec![1, 2, 3, 2]);
    assert_eq!(element.pressed(&mut form, clear), Request::Area(AreaRequest::Clear));
    element.captured(&mut form, Captured::Area(Area::default()));
    assert_eq!(element.int_params(&form), vec![0, 0, 0, 0]);
}
