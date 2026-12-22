use super::Window;
use crate::layout::Node;
use crate::param::{H_SCALE_TRIGGER, SCALE_TARGET, V_SCALE_TRIGGER};
use crate::scrollbar;
use crate::target;

const TRIGGERS: u32 = H_SCALE_TRIGGER | V_SCALE_TRIGGER;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ScaleDrag {
    target: Vec<usize>,
    flags: u32,
    mouse: (i32, i32),
}

impl ScaleDrag {
    pub(super) fn begin(root: &Node, pressed: &[usize], mouse: (i32, i32)) -> Option<Self> {
        let flags = scrollbar::at_path(root, pressed).params & TRIGGERS;
        if flags == 0 {
            return None;
        }
        let target = (0..=pressed.len()).rev().map(|n| &pressed[..n]).find(|p| scrollbar::at_path(root, p).params & SCALE_TARGET != 0)?;
        Some(Self { target: target.to_vec(), flags, mouse })
    }
}

fn limited(value: i32, (min, max): (i32, i32)) -> i32 {
    let value = value.max(min);
    if max > 0 { value.min(max) } else { value }
}

impl Window {
    pub(super) fn drag_scale(&mut self, mouse: (i32, i32)) {
        let Some(drag) = self.scale.as_mut() else { return };
        let dx = if drag.flags & H_SCALE_TRIGGER != 0 { mouse.0 - drag.mouse.0 } else { 0 };
        let dy = if drag.flags & V_SCALE_TRIGGER != 0 { mouse.1 - drag.mouse.1 } else { 0 };
        if dx == 0 && dy == 0 {
            return;
        }
        let node = scrollbar::at_path_mut(&mut self.root, &drag.target);
        let width = limited(node.rect.w + dx, node.width_limits);
        let height = limited(node.rect.h + dy, node.height_limits);
        let (applied_x, applied_y) = (width - node.rect.w, height - node.rect.h);
        node.resize(width, height);
        drag.mouse = (drag.mouse.0 + applied_x, drag.mouse.1 + applied_y);
        self.resized = (self.resized.0 + applied_x, self.resized.1 + applied_y);
        self.arrange();
    }

    pub(super) fn scales_at(&self, mouse: (i32, i32)) -> bool {
        target::under(&self.root, self.origin, mouse).is_some_and(|at| ScaleDrag::begin(&self.root, &at, mouse).is_some())
    }

    pub fn set_scalable(&mut self, scalable: bool) {
        self.root.params = if scalable { self.root.params | SCALE_TARGET } else { self.root.params & !SCALE_TARGET };
        crate::expand::setup_scaling(&mut self.root);
    }

    pub fn take_resize(&mut self) -> Option<(i32, i32)> {
        Some(std::mem::take(&mut self.resized)).filter(|&delta| delta != (0, 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::Pointer;
    use crate::layout::Layout;

    const XML: &str = r#"<layout><window><frame x="0" y="0" width="200" height="100" width_min="150" params="65536" style="0" name="frame"><children>
        <container x="190" y="90" width="10" height="10" params="13377" style="0" name="grip"/>
        </children></frame></window></layout>"#;

    #[test]
    fn dragging_the_grip_scales_the_target_within_its_limits() {
        let mut window = Window::new(Layout::parse(XML, |_| None).unwrap().root);
        let drag = ScaleDrag::begin(&window.root, &[0], (195, 95)).unwrap();
        assert_eq!(drag.target, Vec::<usize>::new());
        window.scale = Some(drag);
        window.drag_scale((215, 105));
        assert_eq!((window.root.rect.w, window.root.rect.h), (220, 110));
        assert_eq!(window.root.children[0].rect.x, 210);
        window.drag_scale((0, 105));
        assert_eq!(window.root.rect.w, 150);
        assert_eq!(window.take_resize(), Some((-50, 10)));
        assert_eq!(window.take_resize(), None);
    }

    #[test]
    fn the_grip_shows_a_hand_while_the_window_can_be_scaled() {
        let mut window = Window::new(Layout::parse(XML, |_| None).unwrap().root);
        assert_eq!(window.pointer_at(195, 95), Some(Pointer::Hand));
        assert_eq!(window.pointer_at(100, 50), Some(Pointer::Arrow));
        window.root.params &= !SCALE_TARGET;
        assert_eq!(window.pointer_at(195, 95), Some(Pointer::Arrow));
    }
}
