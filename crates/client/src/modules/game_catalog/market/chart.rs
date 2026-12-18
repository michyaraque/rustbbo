use assets::image::Rgba;

const X_MIN: f32 = -30.0;
const GRID_LINES: i32 = 5;
const GRID: [u8; 3] = [0xCC, 0xCC, 0xCC];
const LINE: [u8; 3] = [0x00, 0x00, 0xFF];
const GRID_WIDTH: f32 = 1.0;
const LINE_WIDTH: f32 = 2.0;
const MITER_LIMIT: f32 = 10.0;
const SAMPLES: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chart {
    x: Vec<i32>,
    y: Vec<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Labels {
    pub max_width: f32,
    pub zero_width: f32,
    pub height: f32,
}

type Point = (f32, f32);

impl Chart {
    pub fn new(x: Vec<i32>, y: Vec<i32>) -> Self {
        Self { x, y }
    }

    pub fn available(&self) -> bool {
        self.x.len() > 1
    }

    pub fn y_max(&self) -> i32 {
        let max = self.y.iter().copied().max().unwrap_or(0).max(0);
        let digits = max.to_string().len() as u32;
        let step = 10i32.pow(digits.saturating_sub(1));
        (max + step - 1) / step * step
    }

    pub fn zero_position(labels: Labels, height: i32) -> (f32, f32) {
        (labels.max_width - labels.zero_width + 1.0, height as f32 - labels.height - 1.0)
    }

    pub fn draw(&self, width: i32, height: i32, labels: Labels) -> Rgba {
        let mut canvas = Canvas::new(width.max(0) as usize, height.max(0) as usize);
        if !self.available() {
            return canvas.into_rgba();
        }
        let y_max = self.y_max() as f32;
        let chart_width = width as f32 - labels.max_width - 2.0;
        let plot_height = height as f32 - labels.height;
        let origin = (width as f32 - chart_width, (height as f32 - plot_height) / 2.0);
        let at = |(x, y): Point| (x + origin.0, y + origin.1);
        let mut grid = vec![[at((0.0, 0.0)), at((0.0, plot_height))]];
        for l in 0..=GRID_LINES {
            let y = (plot_height - 1.0) / GRID_LINES as f32 * l as f32;
            grid.push([at((0.0, y)), at((chart_width - 1.0, y))]);
        }
        canvas.stroke(grid.iter().map(|s| s.to_vec()), GRID_WIDTH, GRID);
        let points: Vec<Point> = self
            .x
            .iter()
            .zip(&self.y)
            .map(|(&x, &y)| at((chart_width + chart_width / -X_MIN * x as f32, plot_height - plot_height / y_max * y as f32)))
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .collect();
        canvas.stroke(std::iter::once(points), LINE_WIDTH, LINE);
        canvas.into_rgba()
    }
}

struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<[f32; 4]>,
    mask: Vec<bool>,
}

fn cross(a: Point, b: Point, p: Point) -> f32 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

fn inside_convex(poly: &[Point], p: Point) -> bool {
    let mut sign = 0.0f32;
    for i in 0..poly.len() {
        let c = cross(poly[i], poly[(i + 1) % poly.len()], p);
        if c != 0.0 {
            if sign != 0.0 && c.signum() != sign {
                return false;
            }
            sign = c.signum();
        }
    }
    true
}

fn normal(a: Point, b: Point, half: f32) -> Option<Point> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    (len > 0.0).then(|| (-dy / len * half, dx / len * half))
}

fn segment_quad(a: Point, b: Point, half: f32) -> Option<[Point; 4]> {
    let (nx, ny) = normal(a, b, half)?;
    Some([(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)])
}

fn join(a: Point, b: Point, c: Point, half: f32) -> Option<Vec<Point>> {
    let (n1, n2) = (normal(a, b, half)?, normal(b, c, half)?);
    let turn = cross(a, b, c);
    if turn == 0.0 {
        return None;
    }
    let side = if turn > 0.0 { -1.0 } else { 1.0 };
    let p1 = (b.0 + n1.0 * side, b.1 + n1.1 * side);
    let p2 = (b.0 + n2.0 * side, b.1 + n2.1 * side);
    let bisector = ((n1.0 + n2.0) * side, (n1.1 + n2.1) * side);
    let length = (bisector.0 * bisector.0 + bisector.1 * bisector.1).sqrt();
    if length == 0.0 {
        return Some(vec![b, p1, p2]);
    }
    let cos = length / (2.0 * half);
    let miter = half / cos;
    if miter * 2.0 / (2.0 * half) > MITER_LIMIT {
        return Some(vec![b, p1, p2]);
    }
    let tip = (b.0 + bisector.0 / length * miter, b.1 + bisector.1 / length * miter);
    Some(vec![b, p1, tip, p2])
}

impl Canvas {
    fn new(width: usize, height: usize) -> Self {
        Self { width, height, pixels: vec![[0.0; 4]; width * height], mask: vec![false; width * height * SAMPLES * SAMPLES] }
    }

    fn fill(&mut self, poly: &[Point]) {
        let (min_x, max_x) = poly.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)));
        let (min_y, max_y) = poly.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
        let n = SAMPLES as f32;
        let sw = self.width * SAMPLES;
        let x0 = ((min_x * n).floor().max(0.0)) as usize;
        let x1 = ((max_x * n).ceil().max(0.0) as usize).min(sw);
        let y0 = ((min_y * n).floor().max(0.0)) as usize;
        let y1 = ((max_y * n).ceil().max(0.0) as usize).min(self.height * SAMPLES);
        for sy in y0..y1 {
            for sx in x0..x1 {
                let p = ((sx as f32 + 0.5) / n, (sy as f32 + 0.5) / n);
                if inside_convex(poly, p) {
                    self.mask[sy * sw + sx] = true;
                }
            }
        }
    }

    fn stroke(&mut self, paths: impl Iterator<Item = Vec<Point>>, width: f32, color: [u8; 3]) {
        self.mask.fill(false);
        let half = width / 2.0;
        for path in paths {
            for pair in path.windows(2) {
                if let Some(quad) = segment_quad(pair[0], pair[1], half) {
                    self.fill(&quad);
                }
            }
            for triple in path.windows(3) {
                if let Some(wedge) = join(triple[0], triple[1], triple[2], half) {
                    self.fill(&wedge);
                }
            }
        }
        self.composite(color);
    }

    fn composite(&mut self, color: [u8; 3]) {
        let sw = self.width * SAMPLES;
        let total = (SAMPLES * SAMPLES) as f32;
        let rgb = color.map(|c| c as f32 / 255.0);
        for y in 0..self.height {
            for x in 0..self.width {
                let mut covered = 0;
                for sy in 0..SAMPLES {
                    let row = (y * SAMPLES + sy) * sw + x * SAMPLES;
                    covered += self.mask[row..row + SAMPLES].iter().filter(|&&m| m).count();
                }
                if covered == 0 {
                    continue;
                }
                let alpha = covered as f32 / total;
                let px = &mut self.pixels[y * self.width + x];
                for c in 0..3 {
                    px[c] = rgb[c] * alpha + px[c] * (1.0 - alpha);
                }
                px[3] = alpha + px[3] * (1.0 - alpha);
            }
        }
    }

    fn into_rgba(self) -> Rgba {
        let pixels = self.pixels.iter().flat_map(|p| p.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)).collect();
        Rgba { width: self.width as u32, height: self.height as u32, pixels }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABELS: Labels = Labels { max_width: 10.0, zero_width: 5.0, height: 10.0 };

    fn alpha(image: &Rgba, x: u32, y: u32) -> u8 {
        image.pixels[((y * image.width + x) * 4 + 3) as usize]
    }

    #[test]
    fn y_max_rounds_up_on_the_leading_digit() {
        assert_eq!(Chart::new(vec![-1, 0], vec![3, 7]).y_max(), 7);
        assert_eq!(Chart::new(vec![-1, 0], vec![12, 47]).y_max(), 50);
        assert_eq!(Chart::new(vec![-1, 0], vec![120, 301]).y_max(), 400);
    }

    #[test]
    fn a_single_day_draws_nothing() {
        let chart = Chart::new(vec![0], vec![5]);
        assert!(!chart.available());
        assert!(chart.draw(40, 30, LABELS).pixels.iter().all(|&b| b == 0));
    }

    #[test]
    fn grid_and_line_cover_the_plot() {
        let image = Chart::new(vec![-30, 0], vec![0, 10]).draw(72, 60, LABELS);
        assert_eq!(alpha(&image, 12, 20), 128);
        assert_eq!(alpha(&image, 0, 0), 0);
        let right = 71;
        let top = 5;
        assert!(alpha(&image, right, top) > 0);
        assert_eq!(Chart::zero_position(LABELS, 60), (6.0, 49.0));
    }
}
