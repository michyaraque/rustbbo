use render::{ComposeKind, Composite, DrawList, Quad, Renderer, headless_alone};

const SIZE: (u32, u32) = (64, 64);
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

fn lose(renderer: &Renderer) {
    renderer.device.destroy();
    renderer.device.poll(wgpu::PollType::Poll).expect("a destroyed device answers");
}

#[test]
fn a_new_device_shows_the_same_picture_at_the_same_places() {
    let Some(mut renderer) = headless_alone() else { return };
    let red = renderer.upload(1, 1, &RED).expect("atlas room");
    let green = renderer.upload(1, 1, &GREEN).expect("atlas room");
    let sources = [Quad::sprite(red.rect, 0.0, 0.0, false).scaled(4.0, 8.0), Quad::sprite(green.rect, 4.0, 0.0, false).scaled(4.0, 8.0)];
    let composite = Composite { width: 8, height: 8, quads: &sources, kind: ComposeKind::Image };
    let composed = renderer.compose(&composite).expect("atlas room");
    let mut list = DrawList::default();
    list.push(Quad::sprite(renderer.white(), 0.0, 0.0, false).scaled(64.0, 16.0).tint(0x33_66_99, 255));
    list.push(Quad::sprite(red.rect, 2.0, 20.0, false).scaled(10.0, 10.0));
    list.push(Quad::sprite(composed.rect, 20.0, 20.0, false));
    let before = renderer.render_to_rgba(SIZE, 1, &list);
    assert!(!renderer.is_lost());

    lose(&renderer);
    assert!(renderer.is_lost());
    let late = renderer.upload(1, 1, &GREEN).expect("places are still given while there is no device");
    renderer.free(composed);
    assert!(renderer.compose(&composite).is_some_and(|region| {
        renderer.free(region);
        true
    }));
    let target = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: SIZE.0, height: SIZE.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut crowded = DrawList::default();
    crowded.extend_from(&[], (0..9000).map(|x| Quad::sprite(late.rect, x as f32, 0.0, false)));
    renderer.render(&target.create_view(&Default::default()), SIZE, 1, &crowded);

    let mut renewed = headless_alone().expect("a second device");
    renewed.inherit(renderer);
    assert!(!renewed.is_lost());
    let blank = renewed.render_to_rgba(SIZE, 1, &list);
    assert_ne!(blank, before);
    renewed.refill(&red, &RED);
    renewed.refill(&green, &GREEN);
    renewed.refill(&late, &GREEN);
    let composed = renewed.compose(&composite).expect("atlas room");
    list.quads[2].tex = composed.rect;
    assert_eq!(renewed.render_to_rgba(SIZE, 1, &list), before);
}
