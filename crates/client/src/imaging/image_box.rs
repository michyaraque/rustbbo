use render::{Clip, Quad};

pub fn extent(quads: &[Quad]) -> Option<[f32; 4]> {
    quads
        .iter()
        .map(|q| [q.origin[0], q.origin[1], q.origin[0] + q.axis_x[0], q.origin[1] + q.axis_y[1]])
        .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

pub fn centre(quads: &mut [Quad], (width, height): (i32, i32)) {
    let Some([left, top, right, bottom]) = extent(quads) else { return };
    let x = ((width - (right - left) as i32) / 2) as f32 - left;
    let y = ((height - (bottom - top) as i32) / 2) as f32 - top;
    let clip = Clip::Rect { x: 0.0, y: 0.0, w: width as f32, h: height as f32 };
    for quad in quads {
        *quad = quad.translated(x, y).clip(clip);
    }
}

#[cfg(test)]
mod tests {
    use render::TexRect;

    use super::*;

    fn quad(x: f32, y: f32, w: u16, h: u16) -> Quad {
        Quad::sprite(TexRect { w, h, ..TexRect::default() }, x, y, false)
    }

    #[test]
    fn images_are_centred_by_their_whole_extent() {
        let mut quads = [quad(-10.0, -20.0, 20, 10), quad(0.0, 0.0, 15, 11)];
        centre(&mut quads, (81, 80));
        assert_eq!((quads[0].origin, quads[1].origin), ([28.0, 24.0], [38.0, 44.0]));
        assert_eq!(quads[0].clip, Clip::Rect { x: 0.0, y: 0.0, w: 81.0, h: 80.0 });
    }

    #[test]
    fn larger_images_overflow_evenly_and_are_cut() {
        let mut quads = [quad(0.0, 0.0, 49, 40)];
        centre(&mut quads, (39, 39));
        assert_eq!(quads[0].origin, [-5.0, 0.0]);
        centre(&mut [], (39, 39));
    }
}
