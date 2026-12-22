use ui::layout::Node;

const DEFAULT_PICTURE: &str = "bitmap_asset_name";
const PICTURE: &str = "asset_uri";
const CENTRED: [(&str, &str); 3] = [("pivot_point", "center"), ("stretched_x", "false"), ("stretched_y", "false")];
const STROKE_SUFFIX: &str = "_stroke";
const STROKE_TAG: &str = "stroke";

pub const LOADING: Animation =
    Animation { frames: &["load_1", "load_2", "load_3", "load_4", "load_5", "load_6", "load_7", "load_8"], frame_ms: 100.0 };

#[derive(Debug, Clone, Copy)]
pub struct Animation {
    pub frames: &'static [&'static str],
    pub frame_ms: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Playing {
    animation: Animation,
    started_ms: f64,
    shown: Option<usize>,
}

impl Playing {
    pub fn new(animation: Animation, now_ms: f64) -> Self {
        Self { animation, started_ms: now_ms, shown: None }
    }

    pub fn next(&mut self, now_ms: f64) -> Option<&'static str> {
        let steps = ((now_ms - self.started_ms) / self.animation.frame_ms).max(0.0) as usize;
        let index = (steps + 1) % self.animation.frames.len();
        (self.shown.replace(index) != Some(index)).then(|| self.animation.frames[index])
    }
}

pub fn set_picture(node: &mut Node, asset: &str) {
    if node.var(PICTURE) == Some(asset) {
        return;
    }
    node.vars.insert(PICTURE.into(), asset.into());
    for (key, value) in CENTRED {
        node.vars.insert(key.into(), value.into());
    }
}

pub fn clear_picture(node: &mut Node) {
    node.vars.remove(PICTURE);
}

pub fn show_default_pictures(node: &mut Node) {
    if let Some(asset) = node.vars.get(DEFAULT_PICTURE).filter(|asset| !asset.is_empty()).cloned() {
        set_picture(node, &asset);
    }
    node.children.iter_mut().for_each(show_default_pictures);
}

pub fn picture(root: &mut Node, name: &str, asset: &str) {
    if let Some(node) = root.find_mut(name) {
        set_picture(node, asset);
    }
}

fn with_stroke(root: &mut Node, name: &str, mut change: impl FnMut(&mut Node)) {
    if let Some(node) = root.find_mut(name) {
        change(node);
    }
    if let Some(node) = root.find_mut(&format!("{name}{STROKE_SUFFIX}")) {
        change(node);
    }
}

pub fn caption(root: &mut Node, name: &str, text: &str) {
    with_stroke(root, name, |node| node.set_caption(text));
}

pub fn show(root: &mut Node, name: &str, visible: bool) {
    with_stroke(root, name, |node| node.visible = visible);
}

pub fn font_size(root: &mut Node, name: &str, size: &str) {
    with_stroke(root, name, |node| {
        node.vars.insert("font_size".into(), size.into());
    });
}

pub fn text_color(node: &mut Node, color: u32) {
    node.vars.insert("text_color".into(), format!("0x{color:06x}").into());
}

pub fn color_strokes(root: &mut Node, color: u32) {
    if root.has_tag(STROKE_TAG) {
        text_color(root, color);
    }
    root.children.iter_mut().for_each(|child| color_strokes(child, color));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animations_start_on_their_second_frame_and_only_report_changes() {
        let mut playing = Playing::new(LOADING, 1000.0);
        assert_eq!(playing.next(1000.0), Some("load_2"));
        assert_eq!(playing.next(1099.0), None);
        assert_eq!(playing.next(1100.0), Some("load_3"));
        assert_eq!(playing.next(1700.0), Some("load_1"));
    }
}
