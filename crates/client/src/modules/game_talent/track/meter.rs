use ui::layout::Node;

const CONTAINER: &str = "progress_container";
const DIVIDER: &str = "progress_level_divider";
const DIVIDER_PREFIX: &str = "progress_divider_level_";
const NEEDLE: &str = "progress_needle";
const GLOW: &str = "avatar_glow";
const BALLOON: &str = "progress_balloon";
const GLOW_MARGIN: i32 = 10;
const BALLOON_OFFSET: i32 = 5;
const EDGE: i32 = 40;
const ACHIEVED: &str = "talent_achieved_div";
const UNACHIEVED: &str = "talent_unachieved_div";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub total: f64,
    pub per_level: f64,
    pub levels: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jump {
    Start,
    End,
    Level(usize),
}

impl Progress {
    fn level_width(self, width: i32) -> i32 {
        (self.per_level * f64::from(width)).floor() as i32
    }

    pub fn jump(self, x: i32, width: i32) -> Jump {
        if x < EDGE {
            Jump::Start
        } else if x > width - EDGE {
            Jump::End
        } else {
            Jump::Level((x / self.level_width(width).max(1)) as usize)
        }
    }
}

pub fn prepare(root: &mut Node, progress: Progress) {
    let Some(meter) = root.find_mut(CONTAINER) else { return };
    if let Some(divider) = meter.take(DIVIDER) {
        let dividers = (1..progress.levels).map(|level| Node { name: format!("{DIVIDER_PREFIX}{level}").into(), ..divider.clone() });
        meter.children.extend(dividers);
    }
    if let Some(needle) = meter.take(NEEDLE) {
        meter.children.push(needle);
    }
}

pub fn place(root: &mut Node, progress: Progress, width: i32, face: (i32, i32)) {
    let Some(meter) = root.find_mut(CONTAINER) else { return };
    let done = (progress.total * f64::from(width)).floor() as i32;
    meter.resize(width, meter.rect.h);
    for (name, length) in [("unachieved_mid", width), ("achieved_mid", done)] {
        if let Some(bar) = meter.find_mut(name) {
            bar.rect.w = length;
        }
    }
    let Some(needle) = meter.find_mut(NEEDLE) else { return };
    needle.rect.y += needle.rect.h - face.1;
    (needle.rect.w, needle.rect.h) = face;
    needle.rect.x = (done - face.0 / 2).clamp(0, (width - face.0).max(0));
    let needle = needle.rect;
    if let Some(glow) = meter.find_mut(GLOW) {
        (glow.rect.x, glow.rect.y) = (needle.x - GLOW_MARGIN, needle.y - GLOW_MARGIN);
        (glow.rect.w, glow.rect.h) = (needle.w + 2 * GLOW_MARGIN, needle.h + 2 * GLOW_MARGIN);
    }
    if let Some(balloon) = meter.find_mut(BALLOON) {
        balloon.rect.x = needle.x + needle.w / 2 - balloon.rect.w / 2 + BALLOON_OFFSET;
    }
    let step = progress.level_width(width);
    for level in 1..progress.levels {
        if let Some(divider) = meter.find_mut(&format!("{DIVIDER_PREFIX}{level}")) {
            divider.rect.x = level as i32 * step;
            let asset = if divider.rect.x < done { ACHIEVED } else { UNACHIEVED };
            divider.vars.insert("asset_uri".into(), asset.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use ui::skin::Rect;

    use super::*;

    const PROGRESS: Progress = Progress { total: 0.375, per_level: 0.25, levels: 4 };

    #[test]
    fn the_needle_stands_at_the_progress() {
        let part = |name: &str, rect: Rect| Node { name: name.into(), rect, ..Node::default() };
        let children = vec![
            part("unachieved_mid", Rect::new(0, 40, 1000, 16)),
            part("achieved_mid", Rect::new(0, 40, 500, 16)),
            part(DIVIDER, Rect::new(100, 40, 2, 11)),
            part(GLOW, Rect::new(25, 15, 55, 55)),
            part(NEEDLE, Rect::new(36, 27, 33, 34)),
            part(BALLOON, Rect::new(42, 64, 120, 30)),
        ];
        let mut root = Node { children: vec![Node { children, ..part(CONTAINER, Rect::new(0, 309, 998, 80)) }], ..Node::default() };
        prepare(&mut root, PROGRESS);
        place(&mut root, PROGRESS, 800, (31, 40));
        let rect = |name: &str| root.find(name).map(|node| node.rect);
        assert_eq!(rect("achieved_mid"), Some(Rect::new(0, 40, 300, 16)));
        assert_eq!(rect(NEEDLE), Some(Rect::new(285, 21, 31, 40)));
        assert_eq!(rect(GLOW), Some(Rect::new(275, 11, 51, 60)));
        assert_eq!(rect(BALLOON).map(|r| r.x), Some(245));
        let divider = |level: usize| root.find(&format!("{DIVIDER_PREFIX}{level}")).and_then(|d| d.var("asset_uri").map(|a| (d.rect.x, a)));
        assert_eq!([divider(1), divider(2)], [Some((200, ACHIEVED)), Some((400, UNACHIEVED))]);
        assert_eq!(root.children[0].children.last().map(|last| &*last.name), Some(NEEDLE));
    }

    #[test]
    fn clicking_the_bar_jumps_to_a_level() {
        assert_eq!(PROGRESS.jump(10, 800), Jump::Start);
        assert_eq!(PROGRESS.jump(790, 800), Jump::End);
        assert_eq!(PROGRESS.jump(450, 800), Jump::Level(2));
    }
}
