use render::{Clip, Quad, TexRect};

const WIDTH: i32 = 3;
const HEIGHT: i32 = 5;
const GAP: i32 = 1;
const FORMS: [&str; 10] = [
    "#### ## ## ####",
    " # ##  #  # ###",
    "###  #####  ###",
    "###  ####  ####",
    "# ## ####  #  #",
    "####  ###  ####",
    "####  #### ####",
    "###  #  #  #  #",
    "#### ##### ####",
    "#### ####  ####",
];

type Stroke = (i32, i32, i32, i32);

#[derive(Debug, Clone)]
pub struct Digits {
    white: TexRect,
    strokes: [Vec<Stroke>; 10],
}

fn strokes(form: &str) -> Vec<Stroke> {
    let ink: Vec<bool> = form.chars().map(|dot| dot == '#').collect();
    let mut found: Vec<Stroke> = Vec::new();
    for (y, row) in (0..).zip(ink.chunks(WIDTH as usize)) {
        let mut x = 0;
        while x < WIDTH {
            let length = row.iter().skip(x as usize).take_while(|is_ink| **is_ink).count() as i32;
            if length > 0 {
                match found.iter_mut().find(|(left, top, width, height)| (*left, *width, top + *height) == (x, length, y)) {
                    Some(above) => above.3 += 1,
                    None => found.push((x, y, length, 1)),
                }
            }
            x += length + 1;
        }
    }
    found
}

impl Digits {
    pub fn new(white: TexRect) -> Self {
        Self { white, strokes: FORMS.map(strokes) }
    }

    pub fn write(&self, number: i32, (x, y): (i32, i32), size: i32, color: u32, clip: Clip, out: &mut Vec<Quad>) {
        let digits: Vec<_> =
            number.to_string().bytes().filter_map(|digit| self.strokes.get(usize::from(digit.wrapping_sub(b'0')))).collect();
        let width = digits.len() as i32 * (WIDTH + GAP) - GAP;
        let (left, top) = (x - width * size / 2, y - HEIGHT * size / 2);
        for (at, strokes) in (0..).zip(digits) {
            let left = left + at * (WIDTH + GAP) * size;
            out.extend(strokes.iter().map(|&(x, y, width, height)| {
                Quad::sprite(self.white, (left + x * size) as f32, (top + y * size) as f32, false)
                    .scaled((width * size) as f32, (height * size) as f32)
                    .tint(color, 255)
                    .clip(clip)
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strokes_of_a_digit_cover_its_form_once() {
        for form in FORMS {
            let mut drawn = vec![' '; form.len()];
            for (left, top, width, height) in strokes(form) {
                for (x, y) in (top..top + height).flat_map(|y| (left..left + width).map(move |x| (x, y))) {
                    assert_eq!(std::mem::replace(&mut drawn[(y * WIDTH + x) as usize], '#'), ' ');
                }
            }
            assert_eq!(drawn.into_iter().collect::<String>(), form);
        }
    }

    #[test]
    fn a_number_is_written_around_its_middle() {
        let mut out = Vec::new();
        Digits::new(TexRect::default()).write(11, (100, 50), 2, 0, Clip::None, &mut out);
        let left = out.iter().map(|quad| quad.origin[0] as i32).min();
        let top = out.iter().map(|quad| quad.origin[1] as i32).min();
        assert_eq!((left, top), (Some(93), Some(45)));
    }
}
