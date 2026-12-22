use render::{Blend, Clip, DrawList, Quad, headless};

fn px(img: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    img[i..i + 4].try_into().unwrap()
}

#[test]
fn draws_sprites_tiles_and_frees_pages() {
    let Some(mut r) = headless() else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let owned = r.upload(2, 1, &[255, 0, 0, 255, 0, 255, 0, 255]).unwrap();
    let mut list = DrawList::default();
    list.push(Quad { axis_x: [20.0, 0.0], axis_y: [0.0, 10.0], ..Quad::sprite(owned.rect, 0.0, 0.0, false) });
    list.push(Quad { axis_x: [20.0, 0.0], axis_y: [0.0, 10.0], ..Quad::sprite(owned.rect, 0.0, 10.0, true) });
    list.push(Quad { axis_x: [40.0, 0.0], axis_y: [0.0, 10.0], repeat: [2.0, 1.0], ..Quad::sprite(owned.rect, 0.0, 20.0, false) });
    list.push(r.solid([0.0, 30.0], [10.0, 0.0], [0.0, 10.0], 0xffffff, 128).blend(Blend::Add));
    let img = r.render_to_rgba((64, 64), 1, &list);
    assert_eq!(px(&img, 64, 5, 5), [255, 0, 0, 255]);
    assert_eq!(px(&img, 64, 15, 5), [0, 255, 0, 255]);
    assert_eq!(px(&img, 64, 5, 15), [0, 255, 0, 255]);
    assert_eq!(px(&img, 64, 25, 25), [255, 0, 0, 255]);
    assert_eq!(px(&img, 64, 35, 25), [0, 255, 0, 255]);
    let grey = px(&img, 64, 5, 35);
    assert!((126..=130).contains(&grey[0]), "{grey:?}");
    assert_eq!(px(&img, 64, 60, 60), [0, 0, 0, 255]);

    let pages = r.atlas.page_count();
    r.free(owned);
    assert_eq!(r.atlas.page_count(), pages, "white texel keeps page 0 alive");
}

#[test]
fn darken_keeps_minimum_and_ignores_transparency() {
    let Some(mut r) = headless() else {
        return;
    };
    let owned = r.upload(2, 1, &[255, 255, 255, 255, 0, 0, 0, 0]).unwrap();
    let mut list = DrawList::default();
    list.push(r.solid([0.0, 0.0], [20.0, 0.0], [0.0, 10.0], 0x80C0FF, 255));
    list.push(
        Quad { axis_x: [20.0, 0.0], axis_y: [0.0, 10.0], ..Quad::sprite(owned.rect, 0.0, 0.0, false) }
            .tint(0xFF4020, 255)
            .blend(Blend::Darken),
    );
    let img = r.render_to_rgba((32, 16), 1, &list);
    assert_eq!(px(&img, 32, 5, 5), [0x80, 0x40, 0x20, 255]);
    assert_eq!(px(&img, 32, 15, 5), [0x80, 0xC0, 0xFF, 255]);
}

#[test]
fn clips_to_circle_and_rect_and_brightens() {
    let Some(mut r) = headless() else {
        return;
    };
    let mut list = DrawList::default();
    list.push(r.solid([0.0, 0.0], [20.0, 0.0], [0.0, 20.0], 0x404040, 255).clip(Clip::Circle { cx: 10.0, cy: 10.0, r: 5.0 }));
    list.push(r.solid([20.0, 0.0], [20.0, 0.0], [0.0, 20.0], 0x404040, 255).brighten(0x101010).clip(Clip::Rect {
        x: 25.0,
        y: 0.0,
        w: 5.0,
        h: 20.0,
    }));
    let img = r.render_to_rgba((40, 20), 1, &list);
    assert_eq!(px(&img, 40, 10, 10), [0x40, 0x40, 0x40, 255]);
    assert_eq!(px(&img, 40, 15, 10), [0x40, 0x40, 0x40, 255]);
    assert_eq!(px(&img, 40, 16, 10), [0, 0, 0, 255]);
    assert_eq!(px(&img, 40, 2, 2), [0, 0, 0, 255]);
    assert_eq!(px(&img, 40, 26, 5), [0x50, 0x50, 0x50, 255]);
    assert_eq!(px(&img, 40, 31, 5), [0, 0, 0, 255]);
}

#[test]
fn greyscale_uses_flash_luminance() {
    let Some(mut r) = headless() else {
        return;
    };
    let owned = r.upload(1, 1, &[255, 0, 0, 255]).unwrap();
    let mut list = DrawList::default();
    list.push(Quad { axis_x: [4.0, 0.0], axis_y: [0.0, 4.0], ..Quad::sprite(owned.rect, 0.0, 0.0, false) }.greyscale());
    let img = r.render_to_rgba((4, 4), 1, &list);
    let p = px(&img, 4, 1, 1);
    assert!((53..=55).contains(&p[0]) && p[0] == p[1] && p[1] == p[2], "{p:?}");
}

#[test]
fn every_headless_renderer_draws_on_the_same_device() {
    let (Some(first), Some(second)) = (headless(), headless()) else {
        return;
    };
    assert_eq!(first.device, second.device);
}
