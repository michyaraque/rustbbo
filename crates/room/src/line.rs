fn low(x0: i32, y0: i32, x1: i32, y1: i32, out: &mut Vec<(i32, i32)>) {
    let dx = x1 - x0;
    let (dy, step) = if y1 - y0 < 0 { (y0 - y1, -1) } else { (y1 - y0, 1) };
    let mut d = 2 * dy - dx;
    let mut y = y0;
    for x in x0..=x1 {
        out.push((x, y));
        if d > 0 {
            y += step;
            d += 2 * (dy - dx);
        } else {
            d += 2 * dy;
        }
    }
}

fn high(x0: i32, y0: i32, x1: i32, y1: i32, out: &mut Vec<(i32, i32)>) {
    let dy = y1 - y0;
    let (dx, step) = if x1 - x0 < 0 { (x0 - x1, -1) } else { (x1 - x0, 1) };
    let mut d = 2 * dx - dy;
    let mut x = x0;
    for y in y0..=y1 {
        out.push((x, y));
        if d > 0 {
            x += step;
            d += 2 * (dx - dy);
        } else {
            d += 2 * dx;
        }
    }
}

pub fn points(from: (i32, i32), to: (i32, i32), out: &mut Vec<(i32, i32)>) {
    out.clear();
    let ((x0, y0), (x1, y1)) = (from, to);
    if (y1 - y0).abs() < (x1 - x0).abs() {
        if x0 > x1 { low(x1, y1, x0, y0, out) } else { low(x0, y0, x1, y1, out) }
    } else if y0 > y1 {
        high(x1, y1, x0, y0, out)
    } else {
        high(x0, y0, x1, y1, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        points(from, to, &mut out);
        out
    }

    #[test]
    fn shallow_and_steep_lines_cover_every_step() {
        assert_eq!(line((0, 0), (4, 2)), vec![(0, 0), (1, 0), (2, 1), (3, 1), (4, 2)]);
        assert_eq!(line((4, 2), (0, 0)), vec![(0, 0), (1, 0), (2, 1), (3, 1), (4, 2)]);
        assert_eq!(line((0, 0), (1, 3)), vec![(0, 0), (0, 1), (1, 2), (1, 3)]);
        assert_eq!(line((2, 2), (2, 2)), vec![(2, 2)]);
        assert_eq!(line((0, 3), (3, 0)), vec![(3, 0), (2, 1), (1, 2), (0, 3)]);
    }
}
