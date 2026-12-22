#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    pub fn intersects(&self, o: &Rect) -> bool {
        !(self.x + self.w <= o.x || self.x >= o.x + o.w || self.bottom() <= o.y || self.y >= o.bottom())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rects_touching_do_not_intersect() {
        let a = Rect { x: 0.0, y: 0.0, w: 10.0, h: 10.0 };
        assert!(!a.intersects(&Rect { x: 10.0, y: 0.0, w: 10.0, h: 10.0 }));
        assert!(a.intersects(&Rect { x: 9.0, y: 9.0, w: 10.0, h: 10.0 }));
    }
}
