use super::draft::Drawing;

pub const MAX_AREA: i32 = 3025;
pub const MAX_SIDE_LENGTH: i32 = 64;
const BLOCKED: u8 = b'x';
const RADIX: u32 = 33;
const HIGHEST: i32 = RADIX as i32 - 1;
const ROW_END: char = '\r';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Growth {
    Grown,
    Blocked,
    LimitReached,
}

#[derive(Debug, Clone, Default)]
pub struct FloorPlan {
    rows: Vec<Vec<u8>>,
    width: i32,
    height: i32,
    reserved: Option<Vec<Vec<bool>>>,
    buffer: Option<Vec<Vec<u8>>>,
    entry: Option<(i32, i32)>,
    entry_dir: i32,
    showed_popup: bool,
    pub large_allowed: bool,
    revision: u64,
}

fn height_char(height: i32) -> u8 {
    if height < 0 {
        return BLOCKED;
    }
    std::char::from_digit(height as u32, RADIX).map_or(b'0', |c| c as u8)
}

fn set_char_at(row: &mut Vec<u8>, index: usize, c: u8) {
    if index < row.len() {
        row[index] = c;
    } else {
        row.push(c);
    }
}

impl FloorPlan {
    pub fn of(drawing: &Drawing, occupied: &[(i32, i32)], large_allowed: bool) -> Self {
        let row = |row: &Vec<Option<u8>>| {
            row.iter().map(|height| height_char(height.map_or(-1, |height| i32::from(height).min(HIGHEST)))).collect()
        };
        let mut plan = Self { rows: drawing.rows.iter().map(row).collect(), entry: drawing.entry, large_allowed, ..Self::default() };
        plan.check_dimensions();
        plan.occupied(occupied);
        plan.set_entry_dir(drawing.entry_dir);
        plan
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn load(&mut self, text: &str) {
        self.rows = text.split(ROW_END).filter(|r| !r.is_empty()).map(|r| r.as_bytes().to_vec()).collect();
        self.check_dimensions();
        self.showed_popup = false;
        self.touch();
    }

    pub fn data(&self) -> String {
        let mut out = String::with_capacity(self.rows.iter().map(|r| r.len() + 1).sum());
        for row in &self.rows {
            out.push_str(&String::from_utf8_lossy(row));
            out.push(ROW_END);
        }
        out
    }

    pub fn drawing(&self) -> Drawing {
        let height = |x, y| u8::try_from(self.height_at(x, y)).ok();
        let rows = (0..self.height).map(|y| (0..self.width).map(|x| height(x, y)).collect()).collect();
        Drawing { rows, entry: self.entry, entry_dir: self.entry_dir }
    }

    pub fn reserved_tiles(&self) -> Vec<(i32, i32)> {
        let tiles = (0..self.height).flat_map(|y| (0..self.width).map(move |x| (x, y)));
        tiles.filter(|&(x, y)| self.is_reserved(x, y)).collect()
    }

    pub fn draw(&mut self, drawing: &Drawing) -> bool {
        let occupied = self.reserved_tiles();
        let drawn = (drawing.rows.iter().map(Vec::len).max().unwrap_or(0) as i32, drawing.rows.len() as i32);
        let (width, height) = occupied.iter().fold(drawn, |(width, height), &(x, y)| (width.max(x + 1), height.max(y + 1)));
        let is_no_larger = width <= self.width && height <= self.height;
        if width == 0 || !(is_no_larger || self.check_size_limits(width, height)) {
            return false;
        }
        let tile = |x: i32, y: i32| {
            let drawn = || drawing.rows.get(y as usize)?.get(x as usize).copied().flatten();
            if self.is_reserved(x, y) { self.height_at(x, y) } else { drawn().map_or(-1, |height| i32::from(height).min(HIGHEST)) }
        };
        self.rows = (0..height).map(|y| (0..width).map(|x| height_char(tile(x, y))).collect()).collect();
        self.buffer = None;
        self.check_dimensions();
        if self.reserved.is_some() {
            self.occupied(&occupied);
        }
        if let Some((x, y)) = drawing.entry.filter(|&(x, y)| self.height_at(x, y) >= 0) {
            self.entry = Some((x, y));
        }
        self.set_entry_dir(drawing.entry_dir);
        self.touch();
        true
    }

    fn check_dimensions(&mut self) {
        let Some(first) = self.rows.first() else {
            (self.width, self.height) = (-1, -1);
            return;
        };
        self.width = first.len() as i32;
        self.height = self.rows.iter().take_while(|r| !r.is_empty()).count() as i32;
    }

    pub fn occupied(&mut self, tiles: &[(i32, i32)]) {
        let reserved = self.reserved.insert(vec![vec![false; self.width.max(0) as usize]; self.height.max(0) as usize]);
        for &(x, y) in tiles {
            if let Some(cell) = usize::try_from(y).ok().zip(usize::try_from(x).ok()).and_then(|(y, x)| reserved.get_mut(y)?.get_mut(x)) {
                *cell = true;
            }
        }
        self.touch();
    }

    pub fn height_at(&self, x: i32, y: i32) -> i32 {
        if x < 0 || x >= self.width || y < 0 || y >= self.height {
            return -1;
        }
        let c = self.rows.get(y as usize).and_then(|r| r.get(x as usize)).copied();
        match c {
            Some(BLOCKED) => -1,
            Some(c) => (c as char).to_digit(RADIX).map_or(0, |v| v as i32),
            None => 0,
        }
    }

    pub fn is_reserved(&self, x: i32, y: i32) -> bool {
        let Some(reserved) = self.reserved.as_ref() else { return false };
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else { return false };
        reserved.get(y).and_then(|r| r.get(x)).copied().unwrap_or(false)
    }

    pub fn is_entry(&self, x: i32, y: i32) -> bool {
        self.entry == Some((x, y))
    }

    pub fn entry(&self) -> Option<(i32, i32)> {
        self.entry
    }

    pub fn set_entry(&mut self, x: i32, y: i32) {
        self.entry = Some((x, y));
        self.touch();
    }

    pub fn entry_dir(&self) -> i32 {
        self.entry_dir
    }

    pub fn set_entry_dir(&mut self, dir: i32) {
        self.entry_dir = match dir {
            d if d < 0 => 7,
            d if d > 7 => 0,
            d => d,
        };
    }

    pub fn check_size_limits(&self, width: i32, height: i32) -> bool {
        !((!self.large_allowed && (width - 1) * (height - 1) > MAX_AREA) || width > MAX_SIDE_LENGTH || height > MAX_SIDE_LENGTH)
    }

    fn allow_draw_at(&self, x: i32, y: i32) -> bool {
        if !self.check_size_limits(y + 1, x + 1) {
            return false;
        }
        if x == 0 || y == 0 { self.first_column_blocked_except(y) && self.first_row_blocked_except(x) } else { true }
    }

    fn first_column_blocked_except(&self, y: i32) -> bool {
        (0..self.height).filter(|&r| r != y).all(|r| self.rows.get(r as usize).and_then(|row| row.first()) == Some(&BLOCKED))
    }

    fn first_row_blocked_except(&self, x: i32) -> bool {
        let first = self.rows.first();
        (0..self.width).filter(|&c| c != x).all(|c| first.and_then(|row| row.get(c as usize)) == Some(&BLOCKED))
    }

    fn add_column(&mut self, silent: bool) -> Growth {
        if !self.check_size_limits(self.width + 1, self.height) {
            return self.limit_reached(silent);
        }
        for t in 0..self.height.max(0) as usize {
            if let Some(row) = self.rows.get_mut(t).filter(|r| !r.is_empty()) {
                row.push(BLOCKED);
                if let Some(r) = self.reserved.as_mut().and_then(|r| r.get_mut(t)) {
                    r.push(false);
                }
            }
        }
        self.width += 1;
        Growth::Grown
    }

    fn add_row(&mut self, silent: bool) -> Growth {
        if !self.check_size_limits(self.width, self.height + 1) {
            return self.limit_reached(silent);
        }
        let width = self.width.max(0) as usize;
        self.rows.push(vec![BLOCKED; width]);
        if let Some(r) = self.reserved.as_mut() {
            r.push(vec![false; width]);
        }
        self.height += 1;
        Growth::Grown
    }

    fn limit_reached(&mut self, silent: bool) -> Growth {
        if !self.showed_popup && !silent {
            self.showed_popup = true;
            return Growth::LimitReached;
        }
        Growth::Blocked
    }

    pub fn set_height_at(&mut self, x: i32, y: i32, height: i32) -> Result<bool, Growth> {
        if x < 0 || y < 0 || !self.allow_draw_at(x, y) {
            return Ok(false);
        }
        while x >= self.width {
            match self.add_column(false) {
                Growth::Grown => {}
                Growth::Blocked => return Ok(false),
                Growth::LimitReached => return Err(Growth::LimitReached),
            }
        }
        while y >= self.height {
            match self.add_row(false) {
                Growth::Grown => {}
                Growth::Blocked => return Ok(false),
                Growth::LimitReached => return Err(Growth::LimitReached),
            }
        }
        if self.is_reserved(x, y) {
            return Ok(false);
        }
        let y = y as usize;
        if self.rows.len() <= y {
            self.rows.resize_with(y + 1, Vec::new);
        }
        set_char_at(&mut self.rows[y], x as usize, height_char(height));
        self.touch();
        Ok(true)
    }

    pub fn expand_columns(&mut self, x: i32) -> bool {
        while x >= self.width {
            if self.add_column(true) != Growth::Grown {
                return false;
            }
        }
        true
    }

    pub fn expand_rows(&mut self, y: i32) -> bool {
        while y >= self.height {
            if self.add_row(true) != Growth::Grown {
                return false;
            }
        }
        true
    }

    pub fn begin_temporary(&mut self) {
        self.buffer = Some(self.rows.clone());
        self.restore_temporary();
    }

    pub fn restore_temporary(&mut self) {
        if let Some(buffer) = self.buffer.as_ref() {
            self.rows.clone_from(buffer);
            self.check_dimensions();
            self.touch();
        }
    }

    pub fn submit_temporary(&mut self) {
        self.buffer = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(text: &str) -> FloorPlan {
        let mut p = FloorPlan::default();
        p.load(text);
        p.occupied(&[]);
        p
    }

    #[test]
    fn heights_read_in_base_33_with_blocked_tiles() {
        let p = plan("x0a\r1wX\r");
        assert_eq!((p.width(), p.height()), (3, 2));
        assert_eq!(p.height_at(0, 0), -1);
        assert_eq!(p.height_at(2, 0), 10);
        assert_eq!(p.height_at(1, 1), 32);
        assert_eq!(p.height_at(2, 1), 0);
        assert_eq!(p.height_at(3, 0), -1);
        assert_eq!(p.data(), "x0a\r1wX\r");
    }

    #[test]
    fn empty_maps_have_no_dimensions() {
        let p = plan("\r\r");
        assert_eq!((p.width(), p.height()), (-1, -1));
    }

    #[test]
    fn drawing_outside_grows_the_map_with_blocked_tiles() {
        let mut p = plan("xxx\rx00\r");
        assert_eq!(p.set_height_at(4, 3, 2), Ok(true));
        assert_eq!(p.data(), "xxxxx\rx00xx\rxxxxx\rxxxx2\r");
        assert_eq!(p.set_height_at(2, 2, 30), Ok(true));
        assert_eq!(p.height_at(2, 2), 30);
    }

    #[test]
    fn the_first_row_and_column_only_hold_a_single_door_tile() {
        let mut p = plan("xxx\rx00\rx00\r");
        assert_eq!(p.set_height_at(0, 1, 0), Ok(true));
        assert_eq!(p.set_height_at(0, 2, 0), Ok(false));
        assert_eq!(p.set_height_at(1, 0, 0), Ok(false));
        assert_eq!(p.set_height_at(0, 1, -1), Ok(true));
        assert_eq!(p.set_height_at(2, 0, 3), Ok(true));
        assert_eq!(p.data(), "xx3\rx00\rx00\r");
    }

    #[test]
    fn occupied_tiles_cannot_be_changed() {
        let mut p = plan("xxx\rx00\r");
        p.occupied(&[(1, 1), (9, 9)]);
        assert!(p.is_reserved(1, 1));
        assert_eq!(p.set_height_at(1, 1, 4), Ok(false));
        assert_eq!(p.set_height_at(2, 1, 4), Ok(true));
    }

    #[test]
    fn size_limits_warn_once_until_the_next_map() {
        let mut p = plan("xx\rx0\r");
        assert!(p.check_size_limits(56, 56));
        assert!(!p.check_size_limits(57, 57));
        assert!(!p.check_size_limits(65, 2));
        assert_eq!(p.set_height_at(64, 1, 0), Ok(false));
        assert_eq!(p.set_height_at(63, 1, 0), Ok(true));
        assert_eq!(p.set_height_at(1, 60, 0), Err(Growth::LimitReached));
        assert_eq!(p.set_height_at(1, 61, 0), Ok(false));
        p.large_allowed = true;
        assert!(p.check_size_limits(64, 64));
    }

    #[test]
    fn temporary_edits_restore_from_the_buffer() {
        let mut p = plan("xxx\rx00\r");
        p.begin_temporary();
        assert_eq!(p.set_height_at(3, 3, 1), Ok(true));
        p.restore_temporary();
        assert_eq!(p.data(), "xxx\rx00\r");
        assert_eq!((p.width(), p.height()), (3, 2));
        assert_eq!(p.set_height_at(2, 1, 5), Ok(true));
        p.submit_temporary();
        p.restore_temporary();
        assert_eq!(p.height_at(2, 1), 5);
    }

    #[test]
    fn a_drawing_leaves_what_has_furni_and_what_does_not_fit() {
        let mut p = plan("xxx\rx02\r");
        p.occupied(&[(2, 1)]);
        let small = Drawing { rows: vec![vec![Some(5)]], entry: Some((0, 0)), entry_dir: 4 };
        assert!(p.draw(&small));
        assert_eq!(p.data(), "5xx\rxx2\r");
        assert_eq!((p.entry(), p.entry_dir(), p.is_reserved(2, 1)), (Some((0, 0)), 4, true));
        assert_eq!(p.drawing().rows, [[Some(5), None, None], [None, None, Some(2)]]);
        assert!(!p.draw(&Drawing { rows: vec![vec![Some(0); 65]], ..Drawing::default() }));
        assert!(!plan("x0\r").draw(&Drawing::default()));
        assert_eq!(p.data(), "5xx\rxx2\r");
        p.load("xxxx\rx000\rx000\r");
        assert!(p.draw(&Drawing { rows: vec![vec![None; 4], vec![Some(90); 4]], ..Drawing::default() }));
        assert_eq!(p.data(), "xxxx\rww0w\r");
    }

    #[test]
    fn a_plan_made_of_a_drawing_is_the_same_plan() {
        let mut p = plan("xxx\rx0w\r");
        p.occupied(&[(2, 1)]);
        p.set_entry(1, 1);
        p.set_entry_dir(6);
        let copy = FloorPlan::of(&p.drawing(), &p.reserved_tiles(), false);
        assert_eq!((copy.data(), copy.drawing(), copy.reserved_tiles()), (p.data(), p.drawing(), vec![(2, 1)]));
    }

    #[test]
    fn entry_direction_wraps_around() {
        let mut p = plan("x0\r");
        p.set_entry_dir(-1);
        assert_eq!(p.entry_dir(), 7);
        p.set_entry_dir(8);
        assert_eq!(p.entry_dir(), 0);
    }
}
