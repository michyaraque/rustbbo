use super::floor::{Floor, Size};

const HALF_TILE: (i32, i32) = (8, 4);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawMode {
    #[default]
    Add,
    Remove,
    Root,
}

impl DrawMode {
    pub const ALL: [Self; 3] = [Self::Add, Self::Remove, Self::Root];

    pub fn asset(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Remove => "remove",
            Self::Root => "reference",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeKind {
    Line,
    Rectangle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Image {
    Taken,
    Untaken,
    Root,
    Border(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sprite {
    pub image: Image,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub sprites: Vec<Sprite>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stroke {
    last: (i32, i32),
    rectangle: Option<Rectangle>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rectangle {
    start: (i32, i32),
    before: Floor,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FloorDrawing {
    floor: Floor,
    size: Size,
    root: (i32, i32),
    mode: DrawMode,
    stroke: Option<Stroke>,
    points: Vec<(i32, i32)>,
    revision: u64,
}

fn to_screen((x, y): (i32, i32)) -> (i32, i32) {
    (HALF_TILE.0 * (x - y + 1), HALF_TILE.1 * (x + y + 1))
}

fn from_screen((x, y): (i32, i32)) -> (i32, i32) {
    let (across, down) = (f64::from(x) / f64::from(HALF_TILE.0 * 2), f64::from(y) / f64::from(HALF_TILE.1 * 2));
    ((down + across - 1.0).trunc() as i32, (down - across - 1.0).trunc() as i32)
}

impl FloorDrawing {
    pub fn floor(&self) -> &Floor {
        &self.floor
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn root(&self) -> (i32, i32) {
        self.root
    }

    pub fn mode(&self) -> DrawMode {
        self.mode
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn open(&mut self, floor: Floor, size: Size) {
        self.floor = floor;
        self.size = if floor.fits(size) { size } else { Size::Big };
        self.stroke = None;
        self.revision += 1;
    }

    pub fn set_size(&mut self, size: Size) {
        self.size = size;
        self.revision += 1;
    }

    pub fn set_root(&mut self, root: (i32, i32)) {
        self.root = root;
        self.revision += 1;
    }

    pub fn set_mode(&mut self, mode: DrawMode) {
        self.mode = mode;
    }

    fn apply(&mut self, tile: (i32, i32)) {
        let shown = 0..self.size.side();
        if !shown.contains(&tile.0) || !shown.contains(&tile.1) {
            return;
        }
        let centred = (tile.0 - self.size.radius(), tile.1 - self.size.radius());
        match self.mode {
            DrawMode::Add => self.floor.set(centred, true),
            DrawMode::Remove => self.floor.set(centred, false),
            DrawMode::Root => self.root = centred,
        }
    }

    pub fn press(&mut self, tile: (i32, i32), stroke: StrokeKind) {
        let before = self.floor;
        self.apply(tile);
        let rectangle = (stroke == StrokeKind::Rectangle && self.mode != DrawMode::Root).then_some(Rectangle { start: tile, before });
        self.stroke = Some(Stroke { last: tile, rectangle });
        self.revision += 1;
    }

    pub fn drag(&mut self, tile: (i32, i32)) -> bool {
        let Some(stroke) = self.stroke.as_mut().filter(|s| s.last != tile) else { return false };
        let last = std::mem::replace(&mut stroke.last, tile);
        if let Some(Rectangle { start, before }) = stroke.rectangle {
            self.floor = before;
            for x in start.0.min(tile.0)..=start.0.max(tile.0) {
                for y in start.1.min(tile.1)..=start.1.max(tile.1) {
                    self.apply((x, y));
                }
            }
        } else {
            self.apply(tile);
            let mut points = std::mem::take(&mut self.points);
            room::line::points(last, tile, &mut points);
            for &point in points.iter().filter(|p| **p != last && **p != tile) {
                self.apply(point);
            }
            self.points = points;
        }
        self.revision += 1;
        true
    }

    pub fn release(&mut self) {
        self.stroke = None;
    }

    pub fn tile_at(&self, x: i32, y: i32, width: i32) -> (i32, i32) {
        from_screen((x - width / 2, y))
    }

    pub fn picture(&self, mut extent: impl FnMut(Image) -> (i32, i32)) -> Picture {
        let (side, radius) = (self.size.side(), self.size.radius());
        let mut sprites = Vec::with_capacity((side * side + side * 4 + 5) as usize);
        let mut put = |tile: (i32, i32), image: Image| {
            let (x, y) = to_screen(tile);
            sprites.push(Sprite { image, x, y });
        };
        for y in 0..side {
            for x in 0..side {
                let taken = self.floor.is_occupied((x - radius, y - radius));
                put((x, y), if taken { Image::Taken } else { Image::Untaken });
            }
        }
        let shown = -radius..=radius;
        if shown.contains(&self.root.0) && shown.contains(&self.root.1) {
            put((self.root.0 + radius, self.root.1 + radius), Image::Root);
        }
        for i in 0..side {
            put((i, -1), Image::Border(0));
            put((i, side), Image::Border(4));
        }
        for i in 0..side {
            put((-1, i), Image::Border(6));
            put((side, i), Image::Border(2));
        }
        for (tile, border) in [((-1, -1), 7), ((side, -1), 1), ((side, side), 3), ((-1, side), 5)] {
            put(tile, Image::Border(border));
        }
        let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for s in &sprites {
            let (w, h) = extent(s.image);
            (left, top) = (left.min(s.x), top.min(s.y));
            (right, bottom) = (right.max(s.x + w), bottom.max(s.y + h));
        }
        for s in &mut sprites {
            s.x -= left;
            s.y -= top;
        }
        Picture { width: right - left, height: bottom - top, sprites }
    }
}
