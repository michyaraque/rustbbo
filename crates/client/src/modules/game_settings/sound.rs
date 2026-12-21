use ui::layout::Node;
use ui::window::Window;

use crate::modules::game_sound::Volumes;

const GRAPHICS: &str = "graphics_settings";
const MOVEMENT_AREA: &str = "slider_movement_area";
const BUTTON: &str = "slider_button";
const ICON_PREFIX: &str = "toolbar_memenu_settings_";
const ASSET_URI: &str = "asset_uri";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeKind {
    Ui,
    Furni,
    Trax,
    Wired,
}

impl VolumeKind {
    const ALL: [VolumeKind; 4] = [Self::Ui, Self::Furni, Self::Trax, Self::Wired];

    fn container(self) -> &'static str {
        match self {
            Self::Ui => "ui_volume_container",
            Self::Furni => "furni_volume_container",
            Self::Trax => "trax_volume_container",
            Self::Wired => "wired_volume_container",
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    fn of(path: &[String]) -> Option<Self> {
        Self::ALL.into_iter().find(|k| path.iter().any(|n| n == k.container()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundClick {
    Back,
    Off(VolumeKind),
    On(VolumeKind),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliderDrag {
    pub kind: VolumeKind,
    grab: i32,
    start: i32,
}

pub struct SoundView {
    pub window: Window,
    values: [f64; 4],
}

impl SoundView {
    pub fn new(template: &Node, volumes: Volumes) -> Self {
        let mut window = Window::new(template.clone());
        window.show(GRAPHICS, false);
        let mut view = Self { window, values: [0.0; 4] };
        view.update_settings(volumes);
        view
    }

    pub fn volumes(&self) -> Volumes {
        let [generic, furni, trax, samples] = self.values.map(|v| v as f32);
        Volumes { generic, furni, trax, samples }
    }

    pub fn update_settings(&mut self, volumes: Volumes) {
        self.values = [volumes.generic as f64, volumes.furni as f64, volumes.trax as f64, volumes.samples as f64];
        for kind in VolumeKind::ALL {
            self.set_value(kind, self.values[kind.index()]);
        }
    }

    pub fn save_volume(&mut self, kind: VolumeKind, value: f64) -> Volumes {
        self.values[kind.index()] = value;
        let volumes = self.volumes();
        self.update_settings(volumes);
        volumes
    }

    fn reference_width(&self, kind: VolumeKind) -> i32 {
        let area = self.window.node_at(&[kind.container(), MOVEMENT_AREA]);
        let button = self.window.node_at(&[kind.container(), BUTTON]);
        area.zip(button).map_or(0, |(a, b)| a.rect.w - b.rect.w)
    }

    fn set_value(&mut self, kind: VolumeKind, value: f64) {
        let width = self.reference_width(kind);
        if let Some(button) = self.window.node_at_mut(&[kind.container(), BUTTON]) {
            button.rect.x = slider_position(width, value);
        }
        let (on, off) = if value == 0.0 { ("sounds_on_white", "sounds_off_color") } else { ("sounds_on_color", "sounds_off_white") };
        for (icon, asset) in [("sounds_on_icon", on), ("sounds_off_icon", off)] {
            if let Some(n) = self.window.node_at_mut(&[kind.container(), icon]) {
                n.vars.insert(ASSET_URI.into(), format!("{ICON_PREFIX}{asset}").into());
            }
        }
    }

    pub fn click(&self, path: &[String]) -> Option<SoundClick> {
        let last = path.last()?;
        match last.as_str() {
            "back_btn" => Some(SoundClick::Back),
            "sounds_off" | "sounds_off_icon" => VolumeKind::of(path).map(SoundClick::Off),
            "sounds_on" | "sounds_on_icon" => VolumeKind::of(path).map(SoundClick::On),
            _ => None,
        }
    }

    pub fn grab(&self, x: i32, y: i32) -> Option<SliderDrag> {
        let path = self.window.hit(x, y)?;
        if !path.iter().any(|n| n == BUTTON) {
            return None;
        }
        let kind = VolumeKind::of(&path)?;
        let start = self.window.node_at(&[kind.container(), BUTTON])?.rect.x;
        Some(SliderDrag { kind, grab: x, start })
    }

    pub fn drag(&mut self, drag: &SliderDrag, x: i32) -> Volumes {
        let width = self.reference_width(drag.kind);
        let position = (drag.start + x - drag.grab).clamp(0, width.max(0));
        if let Some(button) = self.window.node_at_mut(&[drag.kind.container(), BUTTON]) {
            button.rect.x = position;
        }
        self.save_volume(drag.kind, slider_value(width, position))
    }
}

fn slider_position(width: i32, value: f64) -> i32 {
    (width as f64 * value).trunc() as i32
}

fn slider_value(width: i32, position: i32) -> f64 {
    if width == 0 { 0.0 } else { position as f64 / width as f64 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn container(kind: VolumeKind) -> Node {
        let button = Node { kind: "region".into(), name: BUTTON.into(), rect: Rect::new(132, 0, 12, 15), params: 33073, ..Node::default() };
        let area = Node { name: MOVEMENT_AREA.into(), rect: Rect::new(0, 9, 144, 15), children: vec![button], ..Node::default() };
        let icon = |name: &str| Node { kind: "static_bitmap".into(), name: name.into(), ..Node::default() };
        let off = Node { kind: "region".into(), name: "sounds_off".into(), children: vec![icon("sounds_off_icon")], ..Node::default() };
        let on = Node { kind: "region".into(), name: "sounds_on".into(), children: vec![icon("sounds_on_icon")], ..Node::default() };
        Node { name: kind.container().into(), rect: Rect::new(14, 48, 285, 28), children: vec![area, off, on], ..Node::default() }
    }

    fn view(volumes: Volumes) -> SoundView {
        let root = Node {
            kind: "border".into(),
            rect: Rect::new(1, 1, 312, 170),
            children: VolumeKind::ALL.map(container).to_vec(),
            ..Node::default()
        };
        SoundView::new(&root, volumes)
    }

    fn x(v: &SoundView, kind: VolumeKind) -> i32 {
        v.window.node_at(&[kind.container(), BUTTON]).unwrap().rect.x
    }

    fn icon(v: &SoundView, kind: VolumeKind, name: &str) -> String {
        v.window.node_at(&[kind.container(), name]).and_then(|n| n.var(ASSET_URI)).unwrap_or_default().to_string()
    }

    #[test]
    fn sliders_follow_the_volumes_over_the_reference_width() {
        let v = view(Volumes { generic: 0.0, furni: 0.5, trax: 1.0, samples: 0.25 });
        assert_eq!(VolumeKind::ALL.map(|kind| x(&v, kind)), [0, 66, 132, 33]);
        assert_eq!(icon(&v, VolumeKind::Ui, "sounds_on_icon"), "toolbar_memenu_settings_sounds_on_white");
        assert_eq!(icon(&v, VolumeKind::Ui, "sounds_off_icon"), "toolbar_memenu_settings_sounds_off_color");
        assert_eq!(icon(&v, VolumeKind::Trax, "sounds_on_icon"), "toolbar_memenu_settings_sounds_on_color");
    }

    #[test]
    fn dragging_is_bound_to_the_movement_area() {
        let mut v = view(Volumes { generic: 1.0, furni: 1.0, trax: 1.0, samples: 1.0 });
        let drag = SliderDrag { kind: VolumeKind::Furni, grab: 200, start: 132 };
        assert_eq!(v.drag(&drag, 202).furni, 1.0);
        let volumes = v.drag(&drag, 167);
        assert_eq!(x(&v, VolumeKind::Furni), 99);
        assert_eq!(volumes.furni, 0.75);
        assert_eq!(v.drag(&drag, 0).furni, 0.0);
        assert_eq!(x(&v, VolumeKind::Furni), 0);
    }

    #[test]
    fn icon_buttons_set_silence_or_full_volume() {
        let mut v = view(Volumes::default());
        let path = |kind: VolumeKind, name: &str| vec![String::new(), kind.container().to_string(), name.to_string()];
        assert_eq!(v.click(&path(VolumeKind::Trax, "sounds_off")), Some(SoundClick::Off(VolumeKind::Trax)));
        assert_eq!(v.click(&path(VolumeKind::Ui, "sounds_on_icon")), Some(SoundClick::On(VolumeKind::Ui)));
        assert_eq!(v.save_volume(VolumeKind::Ui, 1.0).generic, 1.0);
        assert_eq!(x(&v, VolumeKind::Ui), 132);
    }
}
