use ui::layout::Node;

pub const TRACK: &str = "slider_track";
pub const FILL: &str = "slider_fill";
pub const KNOB: &str = "slider_knob";

pub fn place(node: &mut Node, position: f32) {
    let Some((track, knob)) = node.find(TRACK).zip(node.find(KNOB)).map(|(track, knob)| (track.rect, knob.rect)) else { return };
    let x = ((track.w - knob.w) as f32 * position.clamp(0.0, 1.0)).round() as i32;
    if let Some(knob) = node.find_mut(KNOB) {
        knob.rect.x = x;
    }
    if let Some(fill) = node.find_mut(FILL) {
        fill.visible = x > 0;
        let height = fill.rect.h;
        fill.resize(x + knob.w / 2, height);
    }
}

pub fn position(left: i32, width: i32, knob: i32, x: i32) -> f32 {
    let room = (width - knob).max(1);
    ((x - left - knob / 2) as f32 / room as f32).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_knob_center_follows_the_pointer_inside_the_track() {
        assert_eq!(position(100, 140, 14, 107), 0.0);
        assert_eq!(position(100, 140, 14, 170), 0.5);
        assert_eq!(position(100, 140, 14, 400), 1.0);
        assert_eq!(position(100, 140, 14, 0), 0.0);
    }
}
