use ui::skin::Rect;
use ui::window::Window;

pub const BUTTON: &str = "slider_button";
pub const BASE: &str = "slider_base";
pub const AREA: &str = "slider_movement_area";
const BASE_ASSET: &str = "dimmer_slider_base";
const BUTTON_ASSET: &str = "dimmer_slider_button";

#[derive(Debug)]
pub struct Slider {
    area: &'static [&'static str],
    range: i32,
    grab: Option<i32>,
}

pub fn set_asset(window: &mut Window, path: &[&str], asset: &str) {
    if let Some(node) = window.node_at_mut(path) {
        node.vars.insert("asset_uri".into(), asset.into());
    }
}

impl Slider {
    pub fn new(window: &Window, area: &'static [&'static str]) -> Self {
        let range = window.node_at(area).map_or(0, |track| track.rect.w - track.find(BUTTON).map_or(0, |button| button.rect.w));
        Self { area, range: range.max(1), grab: None }
    }

    pub fn painted(window: &mut Window, area: &'static [&'static str; 2]) -> Self {
        set_asset(window, &[area[0], BASE], BASE_ASSET);
        set_asset(window, &[area[0], area[1], BUTTON], BUTTON_ASSET);
        Self::new(window, area)
    }

    pub fn range(&self) -> i32 {
        self.range
    }

    pub fn is_grabbed(&self) -> bool {
        self.grab.is_some()
    }

    fn button(&self, window: &Window) -> Option<Rect> {
        window.node_at(self.area)?.find(BUTTON).map(|button| button.rect)
    }

    pub fn position(&self, window: &Window) -> i32 {
        self.button(window).map_or(0, |rect| rect.x)
    }

    pub fn place(&self, window: &mut Window, x: i32) {
        if x != self.position(window) {
            self.relocate(window, x);
        }
    }

    fn relocate(&self, window: &mut Window, x: i32) {
        let Some(track) = window.node_at_mut(self.area) else { return };
        let height = track.rect.h;
        if let Some(button) = track.find_mut(BUTTON) {
            button.rect.x = x.clamp(0, self.range);
            button.rect.y = button.rect.y.min(height - button.rect.h).max(0);
        }
    }

    pub fn grab(&mut self, window: &Window, x: i32, y: i32) -> bool {
        let shown = window.rect_at(self.area).zip(self.button(window));
        self.grab = shown
            .map(|(track, button)| Rect { x: track.x + button.x, y: track.y + button.y, ..button })
            .filter(|rect| rect.contains(x, y))
            .map(|rect| x - rect.x);
        self.grab.is_some()
    }

    pub fn drag(&self, window: &mut Window, x: i32) -> bool {
        let (Some(grab), Some(area)) = (self.grab, window.rect_at(self.area)) else { return false };
        let before = self.position(window);
        self.relocate(window, x - grab - area.x);
        self.position(window) != before
    }

    pub fn release(&mut self) -> bool {
        self.grab.take().is_some()
    }

    pub fn local(&self, window: &Window, x: i32) -> i32 {
        window.rect_at(self.area).map_or(0, |area| x - area.x)
    }
}

pub fn position_of(value: i32, (min, max): (i32, i32), range: i32) -> i32 {
    (f64::from(range) * (f64::from(value - min) / f64::from(max - min))) as i32
}

pub fn value_at(position: i32, (min, max): (i32, i32), range: i32) -> i32 {
    (f64::from(position) / f64::from(range) * f64::from(max - min)) as i32 + min
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: &str = r#"<div theme="classic" id="root" class="absolute"><div id="hue"><canvas id="slider_base"/><div id="slider_movement_area"><canvas id="slider_button"/></div></div></div>
    <style>
    #root { width: 300px; height: 60px; }
    #hue { left: 10px; top: 10px; width: 251px; height: 42px; }
    #slider_base { width: 201px; height: 12px; }
    #slider_movement_area { width: 206px; height: 17px; }
    #slider_button { top: 7px; width: 12px; height: 17px; }
    </style>"#;

    #[test]
    fn the_button_stays_inside_its_track() {
        let mut window = Window::new(crate::views::fixture(VIEW));
        let mut slider = Slider::painted(&mut window, &["hue", AREA]);
        assert_eq!(slider.range(), 194);
        slider.place(&mut window, 0);
        assert_eq!(window.node_at(&["hue", BUTTON]).map(|n| n.rect.y), Some(7));
        slider.place(&mut window, 100);
        assert_eq!(window.node_at(&["hue", BUTTON]).map(|n| (n.rect.x, n.rect.y)), Some((100, 0)));
        assert!(!slider.grab(&window, 20, 12));
        assert!(slider.grab(&window, 115, 12));
        assert!(slider.drag(&mut window, 1000));
        assert!(!slider.drag(&mut window, 1100));
        assert_eq!(slider.position(&window), 194);
        assert!(slider.release() && !slider.release());
    }

    #[test]
    fn values_and_positions_truncate_like_the_reference() {
        let span = (76, 255);
        assert_eq!([position_of(76, span, 194), position_of(255, span, 194), position_of(200, span, 194)], [0, 194, 134]);
        assert_eq!([value_at(0, span, 194), value_at(194, span, 194), value_at(134, span, 194)], [76, 255, 199]);
    }
}
