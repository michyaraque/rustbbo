use ui::window::Window;

const CONTAINER: &str = "slider_container";
const BUTTON: &str = "slider_button";
const MOVEMENT_AREA: &str = "slider_movement_area";
const BASE: &str = "slider_base";
const SHAFT: &str = "shaft_click_area";
const ASSET_URI: &str = "asset_uri";

#[derive(Debug, Default)]
pub struct StrengthSlider {
    base_width: i32,
    range: i32,
    grabbed: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    Elsewhere,
    Handle,
    Shaft { value: i32 },
}

impl StrengthSlider {
    pub fn new(window: &mut Window) -> Self {
        let width = |window: &Window, name: &str| window.root.find(name).map_or(0, |n| n.rect.w);
        let base_width = width(window, BASE);
        let range = width(window, MOVEMENT_AREA) - width(window, BUTTON);
        for (name, asset) in [(BASE, "camera_fx_slider_bottom_active"), (BUTTON, "camera_fx_slider_button")] {
            if let Some(node) = window.node_mut(name) {
                node.vars.insert(ASSET_URI.into(), asset.into());
            }
        }
        let slider = Self { base_width, range: range.max(1), grabbed: None };
        slider.hide(window);
        slider
    }

    pub fn range(&self) -> i32 {
        self.range
    }

    pub fn hide(&self, window: &mut Window) {
        window.show(CONTAINER, false);
    }

    pub fn show(&self, window: &mut Window, value: i32) {
        window.show(CONTAINER, true);
        self.move_to(window, value);
    }

    fn move_to(&self, window: &mut Window, value: i32) {
        let x = value.clamp(0, self.range);
        if let Some(button) = window.node_mut(BUTTON) {
            button.rect.x = x;
        }
        if let Some(base) = window.node_mut(BASE) {
            base.rect.w = x * self.base_width / self.range;
        }
    }

    pub fn press(&mut self, window: &mut Window, x: i32, y: i32) -> Pressed {
        if !window.root.find(CONTAINER).is_some_and(|n| n.visible) {
            return Pressed::Elsewhere;
        }
        if let Some(button) = window.rect_of(BUTTON).filter(|r| r.contains(x, y)) {
            self.grabbed = Some(x - button.x);
            return Pressed::Handle;
        }
        match window.rect_of(SHAFT).filter(|r| r.contains(x, y)) {
            Some(shaft) => {
                let value = x - shaft.x - (self.base_width - self.range) / 2;
                self.move_to(window, value);
                Pressed::Shaft { value }
            }
            None => Pressed::Elsewhere,
        }
    }

    pub fn drag(&self, window: &mut Window, x: i32) {
        if let (Some(grab), Some(area)) = (self.grabbed, window.rect_of(MOVEMENT_AREA)) {
            self.move_to(window, x - grab - area.x);
        }
    }

    pub fn release(&mut self, window: &Window) -> Option<i32> {
        self.grabbed.take()?;
        window.root.find(BUTTON).map(|n| n.rect.x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: &str = r#"<div theme="classic" id="slider_container" class="absolute">
      <ui-region id="shaft_click_area"/><canvas id="slider_base"/>
      <div id="slider_movement_area"><canvas id="slider_button"/></div>
    </div>
    <style>
    #slider_container { width: 320px; height: 59px; }
    #shaft_click_area { left: 14px; top: 35px; width: 292px; height: 8px; }
    #slider_base { left: 16px; top: 36px; width: 288px; height: 6px; }
    #slider_movement_area { left: 4px; top: 27px; width: 312px; height: 24px; }
    #slider_button { width: 24px; height: 24px; }
    </style>"#;

    #[test]
    fn the_handle_and_the_shaft_set_the_strength() {
        let mut window = Window::new(crate::views::fixture(VIEW));
        let mut slider = StrengthSlider::new(&mut window);
        assert_eq!(slider.range(), 288);
        assert_eq!(slider.press(&mut window, 20, 30), Pressed::Elsewhere);
        slider.show(&mut window, 144);
        assert_eq!(window.root.find(BASE).unwrap().rect.w, 144);
        assert_eq!(slider.press(&mut window, 160, 30), Pressed::Handle);
        slider.drag(&mut window, 1000);
        assert_eq!(slider.release(&window), Some(288));
        assert_eq!(slider.release(&window), None);
        assert_eq!(slider.press(&mut window, 64, 38), Pressed::Shaft { value: 50 });
    }
}
