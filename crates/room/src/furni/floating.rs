use super::Z_MULTIPLIER;

const MAX_ICONS: usize = 4;
const FLOAT_PIXELS: i64 = 2;
const FLOAT_STEP_MS: f64 = 300.0;
const POSITIONS: [&[[f64; 4]]; MAX_ICONS + 1] = [
    &[],
    &[[0.0, -68.0, 17.0, 17.0]],
    &[[16.0, -70.0, 4.0, 4.0], [-14.0, -59.0, 4.0, 4.0]],
    &[[12.0, -52.0, 2.0, 2.0], [-17.0, -70.0, 3.0, 2.0], [17.0, -87.0, 7.0, 2.0]],
    &[[14.0, -50.0, 2.0, 2.0], [-14.0, -59.0, 2.0, 2.0], [19.0, -78.0, 4.0, 2.0], [-20.0, -90.0, 4.0, 2.0]],
];
const NEAR_ALPHA: f64 = 0.9;
const FAR_ALPHA: f64 = 0.4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloatingItem {
    pub wall: bool,
    pub type_id: i32,
    pub extra: String,
}

impl FloatingItem {
    fn parse(text: &str) -> Self {
        let mut parts = text.split(',');
        Self {
            wall: parts.next() == Some("true"),
            type_id: parts.next().and_then(|id| id.parse().ok()).unwrap_or(0),
            extra: parts.next().unwrap_or_default().to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Spot {
    item: FloatingItem,
    x: f64,
    y: f64,
    flip: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloatingPlace {
    pub x: i32,
    pub y: i32,
    pub flip: bool,
    pub alpha: u8,
    pub relative_depth: f64,
}

#[derive(Debug, Clone, Default)]
pub struct FloatingIcons {
    visuals: String,
    spots: Vec<Spot>,
    mirrored: bool,
}

fn alpha(y: f64) -> f64 {
    let far = (y + 40.0) / -60.0;
    (NEAR_ALPHA + (FAR_ALPHA - NEAR_ALPHA) * far).clamp(FAR_ALPHA, NEAR_ALPHA)
}

fn float(time_ms: f64) -> i64 {
    let step = (time_ms / FLOAT_STEP_MS) as i64 % (FLOAT_PIXELS * 2);
    if step > FLOAT_PIXELS { FLOAT_PIXELS * 2 - step } else { step }
}

fn round(v: f64) -> i32 {
    (v + 0.5).floor() as i32
}

impl FloatingIcons {
    pub fn show(&mut self, visuals: &str, mut random: impl FnMut() -> f64) {
        if self.visuals == visuals {
            return;
        }
        self.visuals = visuals.to_string();
        self.mirrored = random() < 0.5;
        let items: Vec<FloatingItem> = visuals.split(';').filter(|v| !v.is_empty()).take(MAX_ICONS).map(FloatingItem::parse).collect();
        self.spots = POSITIONS[items.len()]
            .iter()
            .zip(items)
            .map(|(&[x, y, spread_x, spread_y], item)| Spot {
                item,
                x: x + random() * (spread_x + 1.0) - spread_x / 2.0,
                y: y + random() * (spread_y + 1.0) - spread_y / 2.0,
                flip: random() < 0.5,
            })
            .collect();
    }

    pub fn items(&self) -> impl Iterator<Item = &FloatingItem> {
        self.spots.iter().map(|s| &s.item)
    }

    pub fn place(&self, index: usize, (width, height): (i32, i32), direction: i32, layers: usize, time_ms: f64) -> FloatingPlace {
        let spot = &self.spots[index];
        let turned = self.mirrored != (direction / 2 % 2 == 1);
        let x = if turned { -spot.x } else { spot.x };
        FloatingPlace {
            x: round(x - f64::from(width) / 2.0),
            y: round(spot.y + f64::from(height) / 2.0 - float(time_ms) as f64),
            flip: turned != spot.flip,
            alpha: (alpha(spot.y) * 255.0) as u8,
            relative_depth: (0.001 + spot.y / 10_000.0 - (layers + index) as f64 * 0.001) * Z_MULTIPLIER,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_float_two_pixels_up_and_down() {
        let steps: Vec<i64> = (0..5).map(|i| float(f64::from(i) * FLOAT_STEP_MS)).collect();
        assert_eq!(steps, [0, 1, 2, 1, 0]);
    }

    #[test]
    fn visuals_name_the_items_and_turn_with_the_chest() {
        let mut icons = FloatingIcons::default();
        icons.show("false,17;true,40,12", || 0.5);
        let items: Vec<&FloatingItem> = icons.items().collect();
        assert_eq!((items[0].wall, items[0].type_id), (false, 17));
        assert_eq!((items[1].wall, items[1].type_id, items[1].extra.as_str()), (true, 40, "12"));
        let (front, side) = (icons.place(0, (20, 30), 0, 5, 0.0), icons.place(0, (20, 30), 2, 5, 0.0));
        assert_eq!((front.x, front.y), (7, -54));
        assert_eq!((side.x, side.y), (-26, -54));
        assert_ne!(front.flip, side.flip);
        icons.show("", || 0.5);
        assert_eq!(icons.items().count(), 0);
    }

    #[test]
    fn higher_icons_are_fainter() {
        assert_eq!((alpha(-40.0), alpha(-100.0), alpha(-200.0)), (NEAR_ALPHA, FAR_ALPHA, FAR_ALPHA));
    }
}
