use render::{ComposeKind, Composite, GlowFilter, OuterGlow, Quad, headless};

const SIZE: usize = 16;
const PAD: usize = 6;
const SQUARE: usize = 4;
const BLUR: f64 = 4.0;
const STRENGTH: f64 = 2.0;

fn box_blur(input: &[f64], horizontal: bool) -> Vec<f64> {
    let radius = (BLUR - 1.0) / 2.0;
    let extent = radius.ceil() as i32;
    let edge = ((radius - (extent - 1) as f64) * 255.0).floor() / 255.0;
    let at = |x: i32, y: i32| input[y.clamp(0, SIZE as i32 - 1) as usize * SIZE + x.clamp(0, SIZE as i32 - 1) as usize];
    (0..SIZE * SIZE)
        .map(|i| {
            let (x, y) = ((i % SIZE) as i32, (i / SIZE) as i32);
            let total: f64 = (-extent..=extent)
                .map(|o| {
                    let w = if o.abs() < extent { 1.0 } else { edge };
                    let v = if horizontal { at(x + o, y) } else { at(x, y + o) };
                    v * w
                })
                .sum();
            (total * (255.0 / BLUR) + 0.00001).floor() / 255.0
        })
        .collect()
}

fn expected() -> Vec<[u8; 3]> {
    let inside = |i: usize| (PAD..PAD + SQUARE).contains(&(i % SIZE)) && (PAD..PAD + SQUARE).contains(&(i / SIZE));
    let source: Vec<f64> = (0..SIZE * SIZE).map(|i| if inside(i) { 1.0 } else { 0.0 }).collect();
    let blurred = box_blur(&box_blur(&source, true), false);
    (0..SIZE * SIZE)
        .map(|i| {
            let glow = (blurred[i] * STRENGTH).clamp(0.0, 1.0) * (1.0 - source[i]);
            [(glow * 255.0).round() as u8, 0, 0]
        })
        .collect()
}

#[test]
fn outer_knockout_glow_matches_the_reference_filter() {
    let Some(mut r) = headless() else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let pixels = [[90u8, 160, 30, 255]; SQUARE * SQUARE];
    let bytes: Vec<u8> = pixels.iter().flatten().copied().collect();
    let sprite = r.upload(SQUARE as u32, SQUARE as u32, &bytes).unwrap();
    let source = [Quad::sprite(sprite.rect, PAD as f32, PAD as f32, false)];
    let glow = OuterGlow { color: 0xFF0000, alpha: 1.0, blur_x: BLUR, blur_y: BLUR, strength: STRENGTH };
    let job = Composite { width: SIZE as u32, height: SIZE as u32, quads: &source, kind: ComposeKind::Glow { first: glow, second: None } };
    let composed = r.compose(&job).unwrap();
    let mut list = render::DrawList::default();
    list.push(Quad::sprite(composed.rect, 0.0, 0.0, false));
    let img = r.render_to_rgba((SIZE as u32, SIZE as u32), 1, &list);
    for (i, want) in expected().iter().enumerate() {
        let got = [img[i * 4], img[i * 4 + 1], img[i * 4 + 2]];
        assert_eq!(&got, want, "pixel {},{}", i % SIZE, i / SIZE);
    }
}

#[test]
fn image_composition_keeps_the_sprite_pixels() {
    let Some(mut r) = headless() else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let bytes = [10u8, 20, 30, 255].repeat(4);
    let sprite = r.upload(2, 2, &bytes).unwrap();
    let source = [Quad::sprite(sprite.rect, 1.0, 1.0, false)];
    let composed = r.compose(&Composite { width: 4, height: 4, quads: &source, kind: ComposeKind::Image }).unwrap();
    let mut list = render::DrawList::default();
    list.push(Quad::sprite(composed.rect, 0.0, 0.0, false));
    let img = r.render_to_rgba((4, 4), 1, &list);
    assert_eq!(&img[(4 + 1) * 4..(4 + 1) * 4 + 3], &[10, 20, 30]);
    assert_eq!(&img[0..3], &[0, 0, 0]);
}

fn quantize(v: f64) -> f64 {
    (v * 255.0).round() / 255.0
}

fn glow_pass(source: &[[f64; 4]], f: &GlowFilter) -> Vec<[f64; 4]> {
    let mut alpha: Vec<f64> = source.iter().map(|p| p[3]).collect();
    for _ in 0..f.quality {
        alpha = box_blur(&box_blur(&alpha, true), false);
    }
    let rgb = [((f.color >> 16) & 255) as f64 / 255.0, ((f.color >> 8) & 255) as f64 / 255.0, (f.color & 255) as f64 / 255.0];
    source
        .iter()
        .zip(&alpha)
        .map(|(src, &b)| {
            let amount = f.alpha * (if f.inner { 1.0 - b } else { b } * f.strength).clamp(0.0, 1.0);
            let glow = [rgb[0] * amount, rgb[1] * amount, rgb[2] * amount, amount];
            let out: [f64; 4] = std::array::from_fn(|c| if f.inner { glow[c] * src[3] + src[c] * (1.0 - amount) } else { glow[c] * (1.0 - src[3]) + src[c] });
            out.map(quantize)
        })
        .collect()
}

#[test]
fn chained_glow_filters_feed_each_result_into_the_next() {
    let Some(mut r) = headless() else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let color = [90u8, 160, 30, 255];
    let bytes = color.repeat(SQUARE * SQUARE);
    let sprite = r.upload(SQUARE as u32, SQUARE as u32, &bytes).unwrap();
    let source = [Quad::sprite(sprite.rect, PAD as f32, PAD as f32, false)];
    let outer = GlowFilter { color: 0xFF0000, alpha: 0.7, blur_x: BLUR, blur_y: BLUR, strength: STRENGTH, quality: 2, inner: false, knockout: false };
    let inner = GlowFilter { color: 0x0000FF, alpha: 0.5, blur_x: BLUR, blur_y: BLUR, strength: 1.0, quality: 1, inner: true, knockout: false };
    let job = Composite { width: SIZE as u32, height: SIZE as u32, quads: &source, kind: ComposeKind::Filters([Some(outer), Some(inner)]) };
    let composed = r.compose(&job).unwrap();
    let mut list = render::DrawList::default();
    list.push(Quad::sprite(composed.rect, 0.0, 0.0, false));
    let img = r.render_to_rgba((SIZE as u32, SIZE as u32), 1, &list);
    let inside = |i: usize| (PAD..PAD + SQUARE).contains(&(i % SIZE)) && (PAD..PAD + SQUARE).contains(&(i / SIZE));
    let start: Vec<[f64; 4]> =
        (0..SIZE * SIZE).map(|i| if inside(i) { color.map(|c| c as f64 / 255.0) } else { [0.0; 4] }).collect();
    let want = glow_pass(&glow_pass(&start, &outer), &inner);
    for (i, w) in want.iter().enumerate() {
        for c in 0..3 {
            let expected = (w[c] * 255.0).round() as i32;
            let got = img[i * 4 + c] as i32;
            assert!((got - expected).abs() <= 1, "pixel {},{} channel {c}: {got} vs {expected}", i % SIZE, i / SIZE);
        }
    }
}

#[test]
fn masks_open_the_image_below_and_the_last_one_wins() {
    let Some(mut r) = headless() else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let mut colored = |color: [u8; 4]| r.upload(1, 1, &color).unwrap().rect;
    let (wall, black, white) = (colored([90, 160, 30, 255]), colored([0, 0, 0, 255]), colored([255; 4]));
    let at = |tex, x: f32, width: f32| Quad::sprite(tex, x, 0.0, false).scaled(width, 1.0);
    let quads = [at(wall, 0.0, 6.0), at(black, 1.0, 4.0), at(white, 3.0, 1.0)];
    let job = Composite { width: 6, height: 1, quads: &quads, kind: ComposeKind::Masked { masks: 2 } };
    let composed = r.compose(&job).unwrap();
    let mut list = render::DrawList::default();
    list.push(Quad::sprite(composed.rect, 0.0, 0.0, false));
    let img = r.render_to_rgba((6, 1), 1, &list);
    let shown: Vec<bool> = img.chunks(4).map(|pixel| pixel[..3] == [90, 160, 30]).collect();
    assert_eq!(shown, [true, false, false, true, false, true]);
}

#[test]
fn a_halved_image_averages_each_two_by_two_block() {
    let Some(mut r) = headless() else { return };
    let block = [[10u8, 0, 0, 255], [20, 40, 0, 255], [30, 40, 200, 255], [40, 80, 0, 255]];
    let sprite = r.upload(2, 2, &block.concat()).unwrap();
    let source = [Quad { repeat: [25.0, 24.0], ..Quad::sprite(sprite.rect, 0.0, 0.0, false).scaled(50.0, 48.0) }];
    let composed = r.compose(&Composite { width: 25, height: 24, quads: &source, kind: ComposeKind::Half }).unwrap();
    let mut list = render::DrawList::default();
    list.push(Quad::sprite(composed.rect, 0.0, 0.0, false));
    let img = r.render_to_rgba((25, 24), 1, &list);
    for (i, px) in img.as_chunks::<4>().0.iter().enumerate() {
        assert_eq!(px, &[25, 40, 50, 255], "pixel {},{}", i % 25, i / 25);
    }
}
