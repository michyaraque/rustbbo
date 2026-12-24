use super::*;
use crate::layout::Layout;

const XML: &str = r#"<layout name="menu"><window><container x="0" y="0" width="100" height="200" params="0" style="0" name="root"><children>
    <itemlist x="0" y="10" width="100" height="150" params="0" style="0" name="buttons"><children>
      <container x="0" y="0" width="100" height="26" params="0" style="0" name="sit"><children>
        <container_button x="0" y="0" width="100" height="26" params="0" style="3" name="button"/></children></container>
      <container x="0" y="27" width="100" height="26" params="0" style="0" name="stand"><children>
        <container_button x="0" y="0" width="100" height="26" params="0" style="3" name="button"/></children></container>
      <container x="0" y="54" width="100" height="26" params="0" style="0" name="wave"><children>
        <container_button x="0" y="0" width="100" height="26" params="0" style="3" name="button"/></children></container>
    </children></itemlist></children></container></window></layout>"#;

#[test]
fn viewport_lists_scroll_within_their_content() {
    let xml = r#"<layout><window><itemlist_vertical x="0" y="0" width="50" height="20" params="0" style="0" name="list" tags="_ITEMLIST"><children>
        <region x="0" y="0" width="50" height="15" params="0" style="0" name="a"/>
        <region x="0" y="0" width="50" height="15" params="0" style="0" name="b"/>
        <region x="0" y="0" width="50" height="15" params="0" style="0" name="c"/>
    </children></itemlist_vertical></window></layout>"#;
    let mut w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    w.arrange();
    assert_eq!((w.root.rect.h, w.root.extent), (20, 45));
    assert!(w.scroll_at(10, 10, 100));
    assert_eq!(w.root.scroll, 25);
    assert_eq!(w.root.find_mut("b").unwrap().rect.y, 15 - 25);
    assert!(!w.scroll_at(10, 30, 5));
}

#[test]
fn a_window_that_lets_clicks_through_keeps_only_its_buttons() {
    let mut w = Window::new(Layout::parse(XML, |_| None).unwrap().root);
    w.origin = (300, 400);
    let (button, gap) = ((310, 415), (310, 590));
    let covered = |w: &Window| {
        let mut frame = Frame::default();
        frame.begin();
        w.claim(&mut frame, 0..0);
        frame.end();
        (frame.covers(button.0, button.1), frame.covers(gap.0, gap.1))
    };
    assert_eq!(covered(&w), (true, true));
    w.lets_clicks_through = true;
    assert_eq!(covered(&w), (true, false));
    let hidden = Window { origin: w.origin, ..Window::new(Layout::parse(XML, |_| None).unwrap().root) };
    let mut frame = Frame::default();
    frame.begin();
    w.claim(&mut frame, 0..0);
    frame.end();
    frame.aim(gap.0, gap.1);
    assert!(w.contains(gap.0, gap.1) && !hidden.contains(gap.0, gap.1), "only the room is behind it");
    frame.unaim();
}

#[test]
fn a_list_that_shrinks_keeps_its_items_in_sight() {
    for kind in ["itemlist_vertical", "itemgrid_vertical"] {
        let item = |name: &str| Node { name: name.into(), rect: Rect::new(0, 0, 50, 15), ..Node::default() };
        let list = Node { kind: kind.into(), rect: Rect::new(0, 0, 50, 20), scrolled: true, ..Node::default() };
        let mut w = Window::new(Node { children: vec![item("a"), item("b"), item("c"), item("d")], ..list });
        w.arrange();
        assert!(w.scroll_at(10, 10, 100));
        assert_eq!((w.root.scroll, w.root.children[3].rect.y), (40, 5), "{kind}");
        w.root.children.truncate(2);
        w.arrange();
        assert_eq!((w.root.scroll, w.root.children[1].rect.y), (10, 5), "{kind}");
        w.root.children.truncate(1);
        w.arrange();
        assert_eq!((w.root.scroll, w.root.children[0].rect.y), (0, 0), "{kind}");
    }
}

#[test]
fn rows_scrolled_out_of_a_clipping_list_take_no_clicks() {
    let xml = r#"<layout><window><container x="0" y="0" width="50" height="60" params="0" style="0" name="root"><children>
        <button x="0" y="0" width="50" height="20" params="0" style="0" name="filter"/>
        <itemlist_vertical x="0" y="20" width="50" height="20" params="0" style="0" name="list" tags="_ITEMLIST"><children>
          <button x="0" y="0" width="50" height="15" params="0" style="0" name="a"/>
          <button x="0" y="0" width="50" height="15" params="0" style="0" name="b"/>
          <button x="0" y="0" width="50" height="15" params="0" style="0" name="c"/>
        </children></itemlist_vertical></children></container></window></layout>"#;
    let mut w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    w.arrange();
    assert!(w.scroll_at(10, 30, 100));
    assert_eq!(w.hit(10, 10).unwrap(), vec!["root", "filter"]);
    assert_eq!(w.hit(10, 25).unwrap(), vec!["root", "list", "c"]);
}

#[test]
fn stacks_visible_items_and_hits_named_buttons() {
    let mut w = Window::new(Layout::parse(XML, |_| None).unwrap().root);
    w.origin = (50, 50);
    w.show("stand", false);
    w.arrange();
    assert_eq!(w.root.find_mut("wave").unwrap().rect.y, 26);
    assert_eq!(w.root.find_mut("buttons").unwrap().rect.h, 52);
    let path = w.hit(60, 50 + 10 + 30).unwrap();
    assert_eq!(path, vec!["root", "buttons", "wave", "button"]);
    assert!(w.hit(60, 50 + 5).is_none());
    w.hover(60, 50 + 10 + 30, false);
    assert_eq!(w.root.find_mut("wave").unwrap().children[0].state, State::Hovering);
    assert_eq!(w.root.find_mut("sit").unwrap().children[0].state, State::Default);
}

#[test]
fn the_scrollbar_lift_takes_the_press_instead_of_the_window_drag() {
    let xml = r#"<layout><window><frame x="0" y="0" width="200" height="100" params="32769" style="0" name="frame"><children>
        <header x="0" y="0" width="200" height="20" params="257" style="0" name="titlebar"/>
        <scrollbar_vertical x="180" y="20" width="17" height="80" params="0" style="0" name="bar"><children>
          <scrollbar_slider_track_vertical x="0" y="0" width="17" height="80" params="1" style="0" name="slider_track"><children>
            <scrollbar_slider_bar_vertical x="0" y="0" width="17" height="40" params="33057" style="0" name="slider_bar"/>
          </children></scrollbar_slider_track_vertical></children></scrollbar_vertical>
        </children></frame></window></layout>"#;
    let mut w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    w.origin = (10, 10);
    assert!(w.drag_handle(60, 15));
    assert!(!w.drag_handle(195, 40));
    assert!(!w.drag_handle(60, 60));
    let mut frame = Frame::default();
    frame.press(60, 60);
    w.pointer(&mut frame);
    w.claim(&mut frame, 0..0);
    frame.end();
    assert!(w.accepts(&frame, 60, 60));
}

#[test]
fn the_pressed_element_shows_its_pressed_state_until_release_or_mouse_out() {
    let mut w = Window::new(Layout::parse(XML, |_| None).unwrap().root);
    w.arrange();
    let state = |w: &Window| w.root.find("sit").unwrap().children[0].state;
    let mut frame = Frame::default();
    let step = |w: &mut Window, frame: &mut Frame, mouse: (i32, i32)| {
        frame.begin();
        frame.mouse = mouse;
        w.pointer(frame);
        w.claim(frame, 0..0);
        frame.end();
    };
    w.hover(5, 15, false);
    frame.press(5, 15);
    step(&mut w, &mut frame, (5, 15));
    assert_eq!(state(&w), State::Pressed);
    w.hover(6, 15, false);
    step(&mut w, &mut frame, (6, 15));
    assert_eq!(state(&w), State::Pressed);
    frame.release();
    step(&mut w, &mut frame, (6, 15));
    assert_eq!(state(&w), State::Hovering);
    frame.press(5, 15);
    step(&mut w, &mut frame, (5, 15));
    step(&mut w, &mut frame, (5, 150));
    assert_eq!(state(&w), State::Default);
    step(&mut w, &mut frame, (5, 15));
    assert_eq!(state(&w), State::Default);
}

#[test]
fn empty_auto_sized_text_keeps_only_its_gutter() {
    let mut node = Node { kind: "text".into(), params: 0, rect: crate::skin::Rect::new(0, 0, 190, 30), ..Node::default() };
    node.vars.insert("auto_size".into(), "left".into());
    node.vars.insert("word_wrap".into(), "true".into());
    node.height_limits = (0, 45);
    let mut window = Window::new(Node { rect: crate::skin::Rect::new(0, 0, 190, 30), children: vec![node], ..Node::default() });
    window.autosize(&TextStyles::default(), 0, &mut |_, _, _| (190, 13));
    let child = &window.root.children[0];
    assert_eq!((child.rect.w, child.rect.h), (190, 4));
}

#[test]
fn centred_buttons_keep_their_centre_when_fitted_to_the_caption() {
    let xml = r#"<layout><window><container x="0" y="0" width="300" height="50" params="0" style="0" name="root"><children>
        <button x="100" y="0" width="122" height="28" params="917521" style="0" name="save"><children>
          <label x="0" y="0" width="80" height="14" params="0" style="0" name="_BTN_TEXT" caption="Save"/></children></button>
        <button x="0" y="0" width="122" height="28" params="0" style="0" name="plain"><children>
          <label x="0" y="0" width="80" height="14" params="0" style="0" name="_BTN_TEXT" caption="Save"/></children></button>
    </children></container></window></layout>"#;
    let mut w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    w.autosize(&TextStyles::default(), 0, &mut |_, _, _| (80, 14));
    assert_eq!((w.root.find("save").unwrap().rect.x, w.root.find("save").unwrap().rect.w), (119, 84));
    assert_eq!(w.root.find("plain").unwrap().rect.x, 0);
    w.autosize(&TextStyles::default(), 0, &mut |_, _, _| (80, 14));
    assert_eq!(w.root.find("save").unwrap().rect.x, 119);
}

#[test]
fn button_captions_shrink_to_their_text_and_centre_in_the_button() {
    let xml = r#"<layout><window><container x="0" y="0" width="300" height="50" params="0" style="0" name="root"><children>
        <button x="0" y="0" width="120" height="22" params="131089" style="0" name="ready"><children>
          <label x="46" y="-3" width="28" height="28" params="3264" style="0" name="_BTN_TEXT" caption="Ready"/></children></button>
    </children></container></window></layout>"#;
    let mut w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    w.root.find_mut("ready").unwrap().width_limits = (120, 120);
    w.autosize(&TextStyles::default(), 0, &mut |_, _, _| (31, 11));
    let label = w.root.find("_BTN_TEXT").unwrap().rect;
    assert_eq!((label.x, label.y, label.w, label.h), (60 - 17, 11 - 7, 35, 15));
}

#[test]
fn only_regions_and_controls_show_the_hand() {
    let xml = r#"<layout><window><frame x="0" y="0" width="50" height="60" params="32801" style="0" name="frame"><children>
        <container x="0" y="0" width="50" height="20" params="1" style="0" name="panel"/>
        <region x="0" y="20" width="50" height="20" params="1" style="0" name=""/>
        </children></frame></window></layout>"#;
    let w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    assert_eq!([10, 30, 50].map(|y| w.pointer_at(10, y)), [Some(Pointer::Arrow), Some(Pointer::Hand), Some(Pointer::Arrow)]);
}

#[test]
fn regions_with_the_interactive_cursor_disabled_keep_the_arrow() {
    let xml = r#"<layout><window><container x="0" y="0" width="50" height="40" params="0" style="0" name="root"><children>
        <region x="0" y="0" width="50" height="20" params="1" style="0" name="plain"/>
        <region x="0" y="20" width="50" height="20" params="1" style="0" name="capturer">
          <variables><var key="interactive_cursor_disabled" value="true" type="Boolean"/></variables></region>
        </children></container></window></layout>"#;
    let w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    assert_eq!(w.pointer_at(10, 10), Some(Pointer::Hand));
    assert_eq!(w.pointer_at(10, 30), Some(Pointer::Arrow));
}

#[test]
fn wrapped_text_grows_the_parents_it_reflects_into() {
    let xml = r#"<layout><window><container x="0" y="0" width="200" height="100" params="0" style="0" name="frame"><children>
        <text x="10" y="10" width="180" height="40" height_min="40" params="8388624" style="0" name="summary" caption="long text"><variables>
          <var key="auto_size" value="left"/><var key="word_wrap" value="true"/></variables></text>
        <region x="10" y="60" width="50" height="20" params="1024" style="0" name="ok"/>
      </children></container></window></layout>"#;
    let mut w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    w.arrange();
    w.autosize(&TextStyles::default(), 0, &mut |_, _, _| (180, 76));
    assert_eq!(w.root.rect.h, 140);
    assert_eq!(w.root.find_mut("ok").unwrap().rect.y, 100);
    w.autosize(&TextStyles::default(), 0, &mut |_, _, _| (180, 10));
    assert_eq!(w.root.find_mut("summary").unwrap().rect.h, 40);
    assert_eq!(w.root.rect.h, 100);
}

#[test]
fn draggable_windows_stay_inside_the_desktop() {
    let window = |x: i32, y: i32, params: u32| {
        let xml = format!(
            r#"<layout><window><container x="{x}" y="{y}" width="100" height="50" params="{params}" style="0"/></window></layout>"#
        );
        Window::new(Layout::parse(&xml, |_| None).unwrap().root)
    };
    let mut w = window(950, -20, crate::param::DRAG_TARGET);
    w.keep_inside((1000, 600));
    assert_eq!((w.root.rect.x, w.root.rect.y), (900, 0));
    w.keep_inside((0, 0));
    assert_eq!((w.root.rect.x, w.root.rect.y), (900, 0));
    w.keep_inside((80, 40));
    assert_eq!((w.root.rect.x, w.root.rect.y), (0, 0));
    let mut hud = window(950, -1, 0);
    hud.keep_inside((1000, 600));
    assert_eq!((hud.root.rect.x, hud.root.rect.y), (950, -1));
    let mut anchored = window(1100, 0, crate::param::DRAG_TARGET);
    anchored.anchored = true;
    anchored.keep_inside((1000, 600));
    assert_eq!(anchored.root.rect.x, 1100);
}

#[test]
fn scrollable_lists_hide_a_disabled_scrollbar_and_widen_the_list() {
    let xml = r#"<layout><window><scrollable_itemlist_vertical x="0" y="0" width="40" height="30" params="0" style="0" name="scroll"><children>
        <itemlist_vertical x="0" y="0" width="23" height="30" params="0" style="0" name="list" tags="_ITEMLIST"><children>
          <region x="0" y="0" width="23" height="20" params="0" style="0" name="a"/>
        </children></itemlist_vertical>
        <scrollbar_vertical x="23" y="0" width="17" height="30" params="0" style="0" name="bar" tags="_SCROLLBAR"/>
    </children></scrollable_itemlist_vertical></window></layout>"#;
    let mut w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    w.arrange();
    assert!(!w.root.find("bar").unwrap().visible);
    assert_eq!(w.root.find("list").unwrap().rect.w, 40);
    w.root.find_mut("a").unwrap().rect.h = 50;
    w.arrange();
    assert!(w.root.find("bar").unwrap().visible);
    assert_eq!(w.root.find("list").unwrap().rect.w, 23);
}

#[test]
fn centring_places_the_bounds_in_the_middle_of_the_desktop() {
    let mut w = Window::new(Node { rect: Rect::new(22, 40, 420, 400), ..Node::default() });
    w.center((1100, 720));
    let b = w.bounds();
    assert_eq!((b.x, b.y, b.w, b.h), (340, 160, 420, 400));
}

#[test]
fn hover_keeps_states_the_owner_manages() {
    let mut kept = Node { name: "kept".into(), state: State::Pressed, rect: Rect::new(0, 0, 10, 10), ..Node::default() };
    kept.tags.push(KEEP_STATE.into());
    let plain = Node { name: "plain".into(), state: State::Pressed, rect: Rect::new(20, 0, 10, 10), ..Node::default() };
    let mut window = Window::new(Node { rect: Rect::new(0, 0, 40, 10), children: vec![kept, plain], ..Node::default() });
    window.hover(35, 5, false);
    assert_eq!(window.root.children[0].state, State::Pressed);
    assert_eq!(window.root.children[1].state, State::Default);
}

#[test]
fn bottom_aligned_texts_grow_upwards() {
    let xml = r#"<layout><window><container x="0" y="0" width="90" height="30" params="0" style="0" name="root"><children>
        <text x="0" y="15" width="4" height="4" params="1048592" style="0" name="bottom" caption="Price"><variables>
          <var key="auto_size" value="left" type="String"/></variables></text>
        <text x="0" y="15" width="4" height="4" params="16" style="0" name="top" caption="Price"><variables>
          <var key="auto_size" value="left" type="String"/></variables></text>
    </children></container></window></layout>"#;
    let mut w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    w.autosize(&TextStyles::default(), 0, &mut |_, _, _| (31, 13));
    let rect = |name: &str| w.root.find(name).unwrap().rect;
    assert_eq!((rect("bottom").y, rect("bottom").h), (2, 17));
    assert_eq!((rect("top").y, rect("top").h), (15, 17));
}

#[test]
fn containers_that_shrink_to_their_children_respect_their_size_limits() {
    let child = Node { rect: Rect::new(10, 0, 80, 20), ..Node::default() };
    let shrinking = Node {
        rect: Rect::new(0, 0, 206, 28),
        params: crate::param::RESIZE_TO_CHILDREN,
        width_limits: (206, 328),
        height_limits: (28, 0),
        children: vec![child],
        ..Node::default()
    };
    let mut window = Window::new(Node { children: vec![shrinking], ..Node::default() });
    window.arrange();
    assert_eq!((window.root.children[0].rect.w, window.root.children[0].rect.h), (206, 28));
    window.root.children[0].children[0].rect.w = 400;
    window.arrange();
    assert_eq!(window.root.children[0].rect.w, 328);
}

#[test]
fn fitted_lists_grow_around_their_items() {
    let xml = r#"<layout><window><itemlist_horizontal x="0" y="0" width="60" height="20" params="147472" style="0"><variables>
        <var key="scale_to_fit_items" value="true" type="Boolean"/></variables><children>
        <itemlist_vertical x="0" y="0" width="30" height="20" params="147472" style="0" name="plant"><variables>
          <var key="scale_to_fit_items" value="true" type="Boolean"/></variables><children>
          <region x="0" y="0" width="30" height="40" params="0" style="0" name="image"/>
          <region x="0" y="0" width="34" height="15" params="0" style="0" name="rarity"/>
        </children></itemlist_vertical>
        <region x="0" y="0" width="30" height="20" params="0" style="0" name="other"/>
    </children></itemlist_horizontal></window></layout>"#;
    let mut w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    w.arrange();
    assert_eq!((w.root.rect.w, w.root.rect.h), (64, 55));
    assert_eq!(w.root.find("other").map(|n| n.rect.x), Some(34));
}

#[test]
fn fitted_lists_respect_their_size_limits() {
    let xml = r#"<layout><window><itemlist_vertical x="0" y="0" width="140" height="20" width_min="140" width_max="140" height_min="30" params="147472" style="0" name="pet"><variables>
        <var key="scale_to_fit_items" value="true" type="Boolean"/></variables><children>
        <region x="1" y="0" width="140" height="17" params="0" style="0" name="name"/>
    </children></itemlist_vertical></window></layout>"#;
    let mut w = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    w.arrange();
    assert_eq!((w.root.rect.w, w.root.rect.h), (140, 30));
}

#[test]
fn a_vertical_box_stacks_its_children_and_a_horizontal_one_does_not() {
    let child = |visible| Node { rect: Rect::new(3, 4, 10, 20), visible, ..Node::default() };
    let boxed = |vertical: &str| {
        let vars = [("vertical", vertical), ("spacing", "6"), ("padding_horizontal", "2"), ("padding_vertical", "1")];
        let vars = vars.into_iter().map(|(key, value)| (key.into(), value.into())).collect();
        let node = Node { kind: "boxsizer".into(), vars, children: vec![child(true), child(false), child(true)], ..Node::default() };
        let mut window = Window::new(node);
        window.arrange();
        (window.root.children[0].rect, window.root.children[2].rect)
    };
    assert_eq!(boxed("true"), (Rect::new(2, 1, 10, 20), Rect::new(2, 27, 10, 20)));
    assert_eq!(boxed("false"), (Rect::new(2, 1, 10, 20), Rect::new(18, 1, 10, 20)));
}

fn sized(xml: &str, text: (i32, i32)) -> Window {
    let mut window = Window::new(Layout::parse(xml, |_| None).unwrap().root);
    window.autosize(&TextStyles::default(), 0, &mut |_, _, _| text);
    window
}

fn rect_of(window: &Window, name: &str) -> (i32, i32) {
    window.root.find(name).map(|node| (node.rect.x, node.rect.w)).unwrap()
}

#[test]
fn parents_follow_the_width_of_their_text_and_keep_their_right_edge() {
    let xml = r#"<layout><window><container x="0" y="0" width="100" height="30" params="0" style="0" name="root"><children>
        <border x="60" y="0" width="29" height="18" params="262160" style="0" name="counter"><children>
          <text x="4" y="0" width="21" height="16" params="4194320" style="0" name="count" caption="7"><variables>
            <var key="auto_size" value="left"/></variables></text>
          <region x="20" y="0" width="5" height="16" params="64" style="0" name="end"/>
        </children></border>
        <border x="0" y="0" width="29" height="18" params="16" style="0" name="tag"><children>
          <label x="4" y="0" width="21" height="16" params="4194320" style="0" name="caption" caption="7"/>
        </children></border>
    </children></container></window></layout>"#;
    let mut w = sized(xml, (5, 12));
    assert_eq!(rect_of(&w, "count"), (4, 9));
    assert_eq!(rect_of(&w, "end").0, 8);
    assert_eq!(rect_of(&w, "counter"), (72, 17));
    assert_eq!(rect_of(&w, "tag"), (0, 17));
    w.autosize(&TextStyles::default(), 0, &mut |_, _, _| (15, 12));
    assert_eq!(rect_of(&w, "counter"), (62, 27));
}

#[test]
fn reflected_widths_stay_within_the_limits_of_the_parent() {
    let xml = r#"<layout><window><container x="0" y="0" width="60" height="30" width_min="50" width_max="80" params="0" style="0" name="root"><children>
        <text x="0" y="0" width="40" height="16" params="4194304" style="0" name="name" caption="Alma"><variables>
          <var key="auto_size" value="left"/></variables></text>
    </children></container></window></layout>"#;
    assert_eq!(sized(xml, (6, 12)).root.rect.w, 50);
    assert_eq!(sized(xml, (200, 12)).root.rect.w, 80);
}

#[test]
fn centred_and_right_aligned_texts_keep_their_place_and_width() {
    let text = |name: &str, params: u32, align: &str| {
        format!(
            r#"<text x="50" y="0" width="100" height="16" params="{params}" style="0" name="{name}" caption="Hello"><variables>
            <var key="auto_size" value="{align}"/></variables></text>"#
        )
    };
    let (right, middle) = (crate::param::ALIGN_RIGHT, crate::param::ALIGN_CENTER);
    let xml = format!(
        r#"<layout><window><container x="0" y="0" width="300" height="30" params="0" style="0" name="root"><children>{}{}{}</children></container></window></layout>"#,
        text("centre", right, "center"),
        text("right", 0, "right"),
        text("left", middle, "left"),
    );
    let w = sized(&xml, (30, 12));
    assert_eq!(rect_of(&w, "centre"), (50, 100));
    assert_eq!(rect_of(&w, "right"), (50, 100));
    assert_eq!(rect_of(&w, "left"), (83, 34));
}

#[test]
fn titles_stay_centred_in_frames_narrower_than_their_template() {
    let mut header = Node {
        kind: "header".into(),
        rect: Rect::new(0, 0, 200, 33),
        children: vec![Node {
            kind: "label".into(),
            name: "title".into(),
            caption: "Room".into(),
            rect: Rect::new(94, 2, 12, 15),
            params: crate::param::H_CENTER | PARENT_CONTEXT,
            ..Node::default()
        }],
        ..Node::default()
    };
    header.resize(80, 33);
    let mut w = Window::new(header);
    w.autosize(&TextStyles::default(), 0, &mut |_, _, _| (30, 12));
    assert_eq!(rect_of(&w, "title"), (40 - 17, 34));
}

#[test]
fn a_settled_window_is_measured_again_only_after_a_change() {
    let label = Node { name: "label".into(), kind: "label".into(), caption: "Hi".into(), ..Node::default() };
    let mut window = Window::new(Node { children: vec![label], ..Node::default() });
    let measured = |window: &mut Window, fonts: u64| {
        let mut count = 0;
        window.autosize(&TextStyles::default(), fonts, &mut |_, _, _| {
            count += 1;
            (31, 11)
        });
        count
    };
    assert_eq!((measured(&mut window, 0), measured(&mut window, 0), measured(&mut window, 0)), (1, 1, 0));
    assert_eq!((measured(&mut window, 1), measured(&mut window, 1)), (1, 0));
    window.caption("label", "Hi");
    assert_eq!(measured(&mut window, 1), 0);
    window.caption("label", "Hello");
    assert_eq!(measured(&mut window, 1), 1);
}

#[test]
fn a_grid_opens_a_column_whenever_the_item_fits_beside_the_last_one() {
    for (width, columns) in [(32, 2), (33, 3), (45, 3), (46, 4)] {
        let item = |i: usize| Node { name: format!("item_{i}").into(), rect: Rect::new(0, 0, 10, 20), ..Node::default() };
        let vars = [("spacing".into(), "3".into())].into_iter().collect();
        let grid = Node { kind: "itemgrid_vertical".into(), rect: Rect::new(0, 0, width, 60), vars, ..Node::default() };
        let mut window = Window::new(Node { children: (0..8).map(item).collect(), ..grid });
        window.arrange();
        assert_eq!(window.root.children.iter().filter(|item| item.rect.y == 0).count(), columns, "width {width}");
        assert_eq!(crate::arrange::grid_columns(width, 10, 3), columns, "width {width}");
        assert_eq!((window.root.children[1].rect.x, window.root.children[columns].rect.y), (13, 23), "width {width}");
        window.root.vars.insert(crate::arrange::VERTICAL_SPACING.into(), "0".into());
        window.arrange();
        assert_eq!((window.root.children[1].rect.x, window.root.children[columns].rect.y), (13, 20), "width {width}");
    }
}
