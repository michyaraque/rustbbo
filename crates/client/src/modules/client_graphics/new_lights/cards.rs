use ui::animation::{AnimatedColor, Glide, Pace};
use ui::window::Window;

use crate::engine::options::RoomLighting;

const CHANGE_MS: f64 = 180.0;
const PACE: Pace = Pace { slowest: 0.4, frames: 7.0 };
const REST: i32 = 5;
const LIFTED: f64 = 4.0;
const SUNK: f64 = -1.0;
const SHADOW_BELOW: i32 = 2;
const PALEST_SHADOW: f64 = 0.08;
const SHADOW_GROWTH: f64 = 0.05;
const PARTS: [(&str, i32); 4] = [("frame", 0), ("picture", 3), ("name", 210), ("hint", 229)];

struct Look {
    fill: u32,
    stroke: u32,
    thickness: &'static str,
}

const CHOSEN: Look = Look { fill: 0xD3E6EE, stroke: 0x418DB0, thickness: "4" };
const OTHER: Look = Look { fill: 0xFFFFFF, stroke: 0xB7B7B7, thickness: "2" };

pub struct Card {
    pub id: &'static str,
    pub lighting: RoomLighting,
    pub picture: &'static str,
    pub png: &'static [u8],
}

pub const CARDS: [Card; 3] = [
    Card { id: "off", lighting: RoomLighting::Off, picture: "new_lights_off", png: include_bytes!("pictures/off.png") },
    Card { id: "soft", lighting: RoomLighting::Soft, picture: "new_lights_soft", png: include_bytes!("pictures/soft.png") },
    Card { id: "night", lighting: RoomLighting::Night, picture: "new_lights_night", png: include_bytes!("pictures/night.png") },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pointer {
    pub over: Option<RoomLighting>,
    pub is_down: bool,
}

struct Motion {
    lift: Glide,
    fill: AnimatedColor,
    stroke: AnimatedColor,
}

impl Motion {
    fn resting(look: &Look, now: f64) -> Self {
        let still = |color| {
            let mut animated = AnimatedColor::new(CHANGE_MS);
            animated.snap_to(color, now);
            animated
        };
        Self { lift: Glide::resting_at(0.0, PACE), fill: still(look.fill), stroke: still(look.stroke) }
    }
}

pub struct Cards {
    motions: [Motion; 3],
}

impl Cards {
    pub fn new(chosen: RoomLighting, now: f64) -> Self {
        Self { motions: CARDS.map(|card| Motion::resting(look(card.lighting, chosen), now)) }
    }

    pub fn follow(&mut self, window: &mut Window, chosen: RoomLighting, pointer: Pointer, now: f64, dt_ms: f64) {
        for (card, motion) in CARDS.iter().zip(&mut self.motions) {
            let look = look(card.lighting, chosen);
            let height = match (pointer.over == Some(card.lighting), pointer.is_down) {
                (false, _) => 0.0,
                (true, false) => LIFTED,
                (true, true) => SUNK,
            };
            if motion.lift.target() != height {
                motion.lift.aim(height);
            }
            for (color, wanted) in [(&mut motion.fill, look.fill), (&mut motion.stroke, look.stroke)] {
                if color.target() != wanted {
                    color.set_target(wanted, now);
                }
                color.update(now);
            }
            motion.lift.advance(dt_ms);
            show(window, card.id, motion, look.thickness);
        }
    }
}

fn look(lighting: RoomLighting, chosen: RoomLighting) -> &'static Look {
    if lighting == chosen { &CHOSEN } else { &OTHER }
}

fn show(window: &mut Window, id: &str, motion: &Motion, thickness: &str) {
    let lift = motion.lift.value();
    let top = REST - lift.round() as i32;
    for (part, below) in PARTS {
        if let Some(node) = window.node_mut(&format!("{id}_{part}")) {
            node.rect.y = top + below;
        }
    }
    if let Some(shadow) = window.node_mut(&format!("{id}_shadow")) {
        shadow.rect.y = REST + SHADOW_BELOW + (lift.max(0.0) / 2.0).round() as i32;
        shadow.blend = (PALEST_SHADOW + SHADOW_GROWTH * lift.max(0.0)) as f32;
    }
    if let Some(frame) = window.node_mut(&format!("{id}_frame")) {
        frame.color = Some(motion.fill.value());
        frame.vars.insert("stroke_color".into(), format!("0xff{:06x}", motion.stroke.value()).into());
        frame.vars.insert("stroke_thickness".into(), thickness.into());
    }
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;

    use super::*;

    const FRAME_MS: f64 = 1000.0 / 60.0;

    fn window() -> Window {
        let part = |name: String| Node { name: name.into(), ..Node::default() };
        let parts = CARDS.iter().flat_map(|card| ["shadow", "frame", "picture", "name", "hint"].map(|name| part(format!("{}_{name}", card.id))));
        Window::new(Node { children: parts.collect(), ..Node::default() })
    }

    fn after(cards: &mut Cards, window: &mut Window, chosen: RoomLighting, pointer: Pointer, from: f64, frames: usize) -> (i32, u32) {
        for frame in 0..frames {
            cards.follow(window, chosen, pointer, from + frame as f64 * FRAME_MS, FRAME_MS);
        }
        let frame = window.root.find("night_frame").expect("the card is there");
        (frame.rect.y, frame.color.unwrap_or_default())
    }

    #[test]
    fn a_card_rises_under_the_pointer_and_takes_its_colour_little_by_little() {
        let (mut window, mut cards) = (window(), Cards::new(RoomLighting::Soft, 0.0));
        let over = Pointer { over: Some(RoomLighting::Night), is_down: false };
        assert_eq!(after(&mut cards, &mut window, RoomLighting::Soft, Pointer::default(), 0.0, 1), (REST, OTHER.fill));
        assert_eq!(after(&mut cards, &mut window, RoomLighting::Soft, over, 20.0, 40), (REST - LIFTED as i32, OTHER.fill));
        let pressed = Pointer { is_down: true, ..over };
        assert_eq!(after(&mut cards, &mut window, RoomLighting::Soft, pressed, 800.0, 40).0, REST - SUNK as i32);
        let halfway = after(&mut cards, &mut window, RoomLighting::Night, over, 1600.0, 5).1;
        assert!(halfway != OTHER.fill && halfway != CHOSEN.fill, "{halfway:06x}");
        assert_eq!(after(&mut cards, &mut window, RoomLighting::Night, Pointer::default(), 1700.0, 60), (REST, CHOSEN.fill));
    }
}
