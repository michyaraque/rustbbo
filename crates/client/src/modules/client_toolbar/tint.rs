use ui::skin::Rect;

const FULL: u32 = 255;
const FILL_SHADE: u32 = 114;
const EDGE: i32 = 2;
const EDGE_FROM_TOP: i32 = 1;
const EDGE_FROM_BOTTOM: i32 = 4;
const FILL_FROM_TOP: i32 = EDGE_FROM_TOP + EDGE;

fn edge(color: u32) -> u32 {
    let [_, r, g, b] = color.to_be_bytes().map(u32::from);
    let shade = r.max(g).max(b).max(FILL_SHADE);
    let [r, g, b] = [r, g, b].map(|channel| (channel * FULL / shade) as u8);
    u32::from_be_bytes([0, r, g, b])
}

pub fn tinted(area: Rect, color: u32) -> [(Rect, u32); 3] {
    let row = |y: i32| Rect::new(area.x, area.y + y, area.w, EDGE);
    let fill = Rect::new(area.x, area.y + FILL_FROM_TOP, area.w, area.h - FILL_FROM_TOP);
    [(row(EDGE_FROM_TOP), edge(color)), (fill, color), (row(area.h - EDGE_FROM_BOTTOM), edge(color))]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_is_the_colour_with_the_light_of_the_original() {
        assert_eq!(edge(0x720000), 0xFF0000);
        assert_eq!(edge(0x391C00), 0x7F3E00);
        assert_eq!(edge(0xDD4499), 0xFF4EB0);
        assert_eq!(edge(0), 0);
    }

    #[test]
    fn the_edges_go_where_the_original_has_them() {
        let [(top, _), (fill, _), (bottom, _)] = tinted(Rect::new(-5, 670, 1110, 54), 0x720000);
        assert_eq!((top.y, top.h), (671, 2));
        assert_eq!((fill.y, fill.y + fill.h), (673, 724));
        assert_eq!((bottom.y, bottom.h), (720, 2));
    }
}
