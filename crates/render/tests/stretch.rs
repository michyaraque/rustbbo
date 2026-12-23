use render::{DrawList, Magnification, Quad, Redraw, headless};

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

fn stripes(renderer: &mut render::Renderer, columns: u32) -> DrawList {
    let pixels: Vec<u8> = (0..columns).flat_map(|column| if column % 2 == 0 { WHITE } else { BLACK }).collect();
    let tex = renderer.upload(columns, 1, &pixels).expect("upload").rect;
    let mut list = DrawList::default();
    list.push(Quad::sprite(tex, 0.0, 0.0, false));
    list
}

fn reds(rgba: &[u8], width: usize) -> Vec<u8> {
    rgba.iter().step_by(4).take(width).copied().collect()
}

#[test]
fn a_pixel_and_a_half_blends_only_the_pixel_between_two() {
    let Some(mut renderer) = headless() else { return };
    let list = stripes(&mut renderer, 4);
    let rgba = renderer.render_to_rgba((6, 2), Magnification::percent(150), &list);
    let row = reds(&rgba, 6);
    assert_eq!((row[0], row[2], row[3], row[5]), (255, 0, 255, 0));
    assert!(row[1].abs_diff(128) <= 1 && row[4].abs_diff(128) <= 1, "{row:?}");
}

#[test]
fn a_whole_magnification_blends_nothing() {
    let Some(mut renderer) = headless() else { return };
    let list = stripes(&mut renderer, 4);
    assert_eq!(reds(&renderer.render_to_rgba((8, 2), Magnification::percent(200), &list), 8), [255, 255, 0, 0, 255, 255, 0, 0]);
}

#[test]
fn drawing_only_the_changes_gives_the_same_picture() {
    let Some(mut renderer) = headless() else { return };
    let list = stripes(&mut renderer, 6);
    let mut moved = DrawList::default();
    moved.push(list.quads[0].translated(1.0, 1.0));
    for percent in [125, 150, 175] {
        let zoom = Magnification::percent(percent);
        renderer.redraw_only(Redraw::Everything);
        let whole = [&list, &moved].map(|list| renderer.render_to_rgba((16, 9), zoom, list));
        renderer.redraw_only(Redraw::OnlyChanges);
        let changes = [&list, &moved].map(|list| renderer.render_to_rgba((16, 9), zoom, list));
        assert!(whole == changes, "{percent}");
    }
}

#[test]
fn a_window_that_changes_its_size_is_drawn_again() {
    let Some(mut renderer) = headless() else { return };
    let list = stripes(&mut renderer, 4);
    let zoom = Magnification::percent(150);
    assert!(renderer.prepare((30, 30), zoom, &list));
    assert!(!renderer.prepare((30, 30), zoom, &list));
    assert!(renderer.prepare((29, 30), zoom, &list));
    assert!(renderer.prepare((29, 30), Magnification::percent(200), &list));
}
