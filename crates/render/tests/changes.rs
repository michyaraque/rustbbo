use render::{Blend, Clip, DrawList, Quad, Redraw, Region, Renderer, headless};

const SIZE: (u32, u32) = (160, 120);

struct Dice(u32);

impl Dice {
    fn roll(&mut self, sides: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 16) % sides
    }
}

fn image(dice: &mut Dice) -> Vec<u8> {
    let mut pixels: Vec<u8> = (0..12 * 12)
        .flat_map(|_| [dice.roll(256) as u8, dice.roll(256) as u8, dice.roll(256) as u8, [0, 128, 255, 255][dice.roll(4) as usize]])
        .collect();
    render::premultiply(&mut pixels);
    pixels
}

fn quad(dice: &mut Dice, region: &Region) -> Quad {
    let at = |v: u32| v as f32 - 10.0;
    let quad = Quad::sprite(region.rect, at(dice.roll(SIZE.0 / 2 + 20)), at(dice.roll(SIZE.1 / 2 + 20)), dice.roll(2) == 0);
    match dice.roll(8) {
        0 => quad.scaled(40.0, 30.0),
        1 => quad.clip(Clip::Rect { x: 20.0, y: 20.0, w: 30.0, h: 20.0 }),
        2 => quad.clip(Clip::Circle { cx: 30.0, cy: 30.0, r: 14.0 }),
        3 => quad.blend(Blend::Add),
        4 => quad.blend(Blend::Multiply),
        5 => quad.blend(Blend::Darken).tint(0x80C0FF, 200),
        6 => quad.greyscale().opacity(0.5),
        _ => quad,
    }
}

fn shuffle(dice: &mut Dice, quads: &mut Vec<Quad>, regions: &[Region]) {
    for _ in 0..dice.roll(4) {
        let at = dice.roll(quads.len() as u32 + 1) as usize;
        match dice.roll(3) {
            0 => {
                let region = &regions[dice.roll(regions.len() as u32) as usize];
                quads.insert(at, quad(dice, region));
            }
            1 if at < quads.len() => drop(quads.remove(at)),
            _ if at < quads.len() => {
                let moved = quads.remove(at).translated(dice.roll(9) as f32 - 4.0, dice.roll(9) as f32 - 4.0);
                quads.insert(dice.roll(quads.len() as u32 + 1) as usize, moved);
            }
            _ => {}
        }
    }
}

fn play(renderer: &mut Renderer, redraw: Redraw) -> Vec<Vec<u8>> {
    renderer.redraw_only(redraw);
    let mut dice = Dice(7);
    let mut regions: Vec<Region> = Vec::new();
    for _ in 0..6 {
        let pixels = image(&mut dice);
        regions.push(renderer.upload(12, 12, &pixels).expect("room in the atlas"));
    }
    let mut list = DrawList::default();
    for i in 0..60 {
        let quad = quad(&mut dice, &regions[i % 6]);
        list.push(quad);
    }
    let shots = (0..60).map(|frame| {
        shuffle(&mut dice, &mut list.quads, &regions);
        if frame % 9 == 4 {
            let pixels = image(&mut dice);
            renderer.refill(&regions[frame % 6], &pixels);
        }
        let zoom = if (20..30).contains(&frame) { 1 } else { 2 };
        renderer.render_to_rgba(SIZE, zoom, &list)
    });
    let shots = shots.collect();
    regions.into_iter().for_each(|region| renderer.free(region));
    shots
}

#[test]
fn drawing_only_what_changed_gives_the_same_pictures() {
    let Some(mut renderer) = headless() else { return };
    let whole = play(&mut renderer, Redraw::Everything);
    let changes = play(&mut renderer, Redraw::OnlyChanges);
    for (frame, (whole, changes)) in whole.iter().zip(&changes).enumerate() {
        assert!(whole == changes, "frame {frame}");
    }
}
