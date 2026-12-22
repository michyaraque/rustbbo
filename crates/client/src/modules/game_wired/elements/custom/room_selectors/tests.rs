use proto::messages::{Specifics, WiredKind};

use super::super::super::super::area::AreaRequest;
use super::super::super::super::form::{Control, ControlId, Form, ToggleAsset};
use super::super::super::super::neighborhood::{FloorDrawing, Size, StrokeKind};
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

const NEIGHBORHOOD: [i32; 17] = [1, -3, 12, 7, 0, 0, 32768, 0, 67_108_864, 0, 0, 0, 0, 0, 268_435_456, 65536, 16_777_232];
const NEAR: [i32; 4] = [0, 2, -1, 0b1011];

fn toggles(form: &Form) -> Vec<(ControlId, ToggleAsset)> {
    let toggle = |(i, c): (usize, &Control)| if let Control::Toggle(t) = c { Some((ControlId(i), *t)) } else { None };
    form.controls.iter().enumerate().filter_map(toggle).collect()
}

fn selected(form: &Form) -> Vec<&'static str> {
    toggles(form).into_iter().filter(|(_, t)| t.selected).map(|(_, t)| t.asset).collect()
}

fn floor_mut(form: &mut Form) -> (ControlId, &mut FloorDrawing) {
    let found = form
        .controls
        .iter_mut()
        .enumerate()
        .find_map(|(i, c)| if let Control::Floor(d) = c { Some((ControlId(i), d.as_mut())) } else { None });
    found.unwrap()
}

#[test]
fn neighborhood_selectors_keep_their_tiles_reference_and_source() {
    for code in [6, 12] {
        let (element, form) = open(code, &NEIGHBORHOOD);
        assert_eq!(element.int_params(&form), NEIGHBORHOOD);
        assert_eq!((element.string_param(&form), element.variable_ids(&form)), (String::new(), Vec::new()));
        let (element, form) = open(code, &NEAR);
        let params = element.int_params(&form);
        assert_eq!((&params[..4], params.len()), (&NEAR[..], 17));
        assert!(params[4..].iter().all(|&p| p == 0));
    }
}

#[test]
fn tiles_far_from_the_centre_open_the_big_grid_and_lock_it() {
    let (element, form) = open(6, &NEIGHBORHOOD);
    assert_eq!(element.width_modifier(), Some(1.7));
    let (size, button) = toggles(&form)[3];
    assert_eq!(button.asset, "reduce_image");
    assert!(!form.enabled_controls().contains(&size));
}

#[test]
fn the_grid_size_button_is_remembered() {
    let (mut element, mut form) = open(6, &NEAR);
    let (size, button) = toggles(&form)[3];
    assert_eq!((button.asset, element.width_modifier()), ("enlarge_image", None));
    assert_eq!(element.pressed(&mut form, size), Request::PreferNeighborhood(Size::Big));
    assert_eq!((toggles(&form)[3].1.asset, element.width_modifier()), ("reduce_image", Some(1.7)));
    assert_eq!(element.pressed(&mut form, size), Request::PreferNeighborhood(Size::Small));
    let mut form = Form::default();
    let mut element = find(WiredKind::Selector, 6).unwrap().build(&mut form);
    let context = EditContext { neighborhood: Size::Big, ..EditContext::default() };
    element.edit_start(&def(6, NEAR.to_vec(), "", SELECTOR), context, &mut form);
    assert_eq!(element.width_modifier(), Some(1.7));
}

#[test]
fn drawing_updates_the_tiles_and_the_reference_inputs() {
    let (mut element, mut form) = open(12, &NEAR);
    assert_eq!(selected(&form), ["add"]);
    let (floor, drawing) = floor_mut(&mut form);
    drawing.press((5, 7), StrokeKind::Line);
    drawing.release();
    element.changed(&mut form, Some(floor));
    assert_eq!(element.int_params(&form)[..3], [0, 2, -1]);
    assert_eq!(element.int_params(&form)[3], 0b1011 | 1 << 22);
    let reference = toggles(&form)[2].0;
    element.pressed(&mut form, reference);
    assert_eq!(selected(&form), ["reference"]);
    let (floor, drawing) = floor_mut(&mut form);
    drawing.press((1, 9), StrokeKind::Line);
    element.changed(&mut form, Some(floor));
    let inputs: Vec<ControlId> = (0..form.controls.len()).map(ControlId).filter(|&id| form.number(id).is_some()).collect();
    let [x, y] = inputs[..] else { panic!("two inputs") };
    assert_eq!((form.number(x).unwrap().value, form.number(y).unwrap().value), (-4, 4));
    form.number_mut(y).unwrap().set_value(-30);
    element.changed(&mut form, Some(y));
    assert_eq!(element.int_params(&form)[..3], [0, -4, -30]);
}
