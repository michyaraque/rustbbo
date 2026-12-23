use glam::DVec3;
use platform::clock::Instant;
use plugins::overlay::{Anchor, Corner, Drawing, Mark};
use plugins::room::FurniId;
use render::{Quad, TexRect};
use ui::skin::Rect;
use ui::window::{Context, WindowId};

use super::running::Running;
use super::window::{Painter, Subject, avatar_size, shorten};
use crate::engine::text::{FontFace, Style};
use crate::host::{Ctx, Frame, State};
use crate::scene::dressing::PaintedTile;
use crate::widgets::context_menu::locate;

const MOST_MARKS: usize = 500;
const LONGEST_TEXT: usize = 300;
const TEXT_SIZE: u16 = 12;
const TEXT_FACE: &str = "Ubuntu";
const PADDING: i32 = 4;
const GAP: i32 = 4;
const CORNER_MARGIN: i32 = 12;
const BAR_HEIGHT: i32 = 56;
const COLUMN_WIDTH: i32 = 204;

/// What the plugins draw over the room. It is asked for when something may have changed and placed again in each frame.
#[derive(Default)]
pub struct Overlays {
    shown: Vec<Shown>,
    painter: Painter,
    window: Option<WindowId>,
}

struct Shown {
    plugin: String,
    action: usize,
    marks: Vec<Mark>,
}

fn point(state: &State, x: f64, y: f64, z: f64) -> Option<[f32; 2]> {
    let (x, y, _) = state.room.as_ref()?.screen(DVec3::new(x, y, z))?;
    let (x, y) = state.screen.on_screen((x, y));
    Some([x as f32, y as f32])
}

fn floor(state: &State, x: f64, y: f64) -> f64 {
    state.room.as_ref().map_or(0.0, |room| room.tile_height(x.round() as i32, y.round() as i32))
}

fn above(place: locate::Place) -> [f32; 2] {
    let (rect, (x, _)) = place;
    [x as f32, rect.top as f32]
}

/// The point over which something is placed, and the one a line goes to.
fn anchored(state: &State, at: Anchor) -> Option<[f32; 2]> {
    match at {
        Anchor::Tile(tile) => {
            let (x, y) = (f64::from(tile.x), f64::from(tile.y));
            point(state, x, y, floor(state, x, y))
        }
        Anchor::User(index) => locate::unit(state, index).map(above),
        Anchor::Furni(FurniId { number, on_wall: false }) => locate::floor_furni(state, number).map(above),
        Anchor::Furni(FurniId { number, on_wall: true }) => locate::wall_furni(state, number).map(above),
        Anchor::Corner(_) => None,
    }
}

fn line(white: TexRect, from: [f32; 2], to: [f32; 2], width: f32) -> Quad {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = dx.hypot(dy).max(1.0);
    let across = [-dy / length * width, dx / length * width];
    let origin = [from[0] - across[0] / 2.0, from[1] - across[1] / 2.0];
    Quad { origin, axis_x: [dx, dy], axis_y: across, ..Quad::sprite(white, 0.0, 0.0, false) }
}

/// How far above somebody the menu of the client ends, at most.
const MENU_DISTANCE: f32 = 24.0;

/// The top of what is over somebody: their own, or the one of the menu of the client while it is open, which would hide it.
fn over_the_menu(state: &State, [x, top]: [f32; 2]) -> [f32; 2] {
    let is_theirs = |menu: &Rect| {
        let (middle, bottom) = ((menu.x + menu.w / 2) as f32, (menu.y + menu.h) as f32);
        (middle - x).abs() <= 2.0 && (menu.y as f32) < top && (top - bottom).abs() <= MENU_DISTANCE
    };
    let menu = state.ui.claimed_in(Context::Widgets).find(is_theirs);
    [x, menu.map_or(top, |menu| menu.y as f32)]
}

#[derive(Default)]
struct Corners([i32; 4]);

impl Corners {
    fn place(&mut self, screen: (i32, i32), corner: Corner, (width, height): (i32, i32)) -> [f32; 2] {
        let used = &mut self.0[corner as usize];
        let right = screen.0 - COLUMN_WIDTH - width - CORNER_MARGIN;
        let bottom = screen.1 - BAR_HEIGHT - height - CORNER_MARGIN - *used;
        let (x, y) = match corner {
            Corner::TopRight => (right, CORNER_MARGIN + *used),
            Corner::BottomLeft => (CORNER_MARGIN, bottom),
            Corner::BottomRight => (right, bottom),
            _ => (CORNER_MARGIN, CORNER_MARGIN + *used),
        };
        *used += height + GAP;
        [x as f32, y as f32]
    }
}

fn faded(quad: Quad, opacity: u8) -> Quad {
    Quad { opacity: quad.opacity * f32::from(opacity) / 100.0, ..quad }
}

impl Overlays {
    pub fn forget(&mut self, plugin: &str) {
        self.shown.retain(|shown| shown.plugin != plugin);
    }

    /// Keeps the marks of a method. The ones of all the methods of a plugin count together.
    pub fn set(&mut self, plugin: &str, action: usize, mut marks: Vec<Mark>) {
        self.shown.retain(|shown| (shown.plugin.as_str(), shown.action) != (plugin, action));
        let others: usize = self.shown.iter().filter(|shown| shown.plugin == plugin).map(|shown| shown.marks.len()).sum();
        marks.truncate(MOST_MARKS.saturating_sub(others));
        for mark in &mut marks {
            if let Drawing::Text { text, .. } = &mut mark.drawing {
                shorten(text, LONGEST_TEXT);
            }
        }
        if !marks.is_empty() {
            self.shown.push(Shown { plugin: plugin.to_owned(), action, marks });
        }
    }

    /// The floor the plugins paint, which the room draws under what stands on it.
    pub fn paint_floor(&self, painted: &mut Vec<PaintedTile>) {
        painted.clear();
        painted.extend(self.shown.iter().flat_map(|shown| &shown.marks).filter_map(|mark| match (mark.at, &mark.drawing) {
            (Anchor::Tile(tile), Drawing::Tile { color }) => {
                Some(PaintedTile { at: (tile.x, tile.y), color: color.number(), opacity: f32::from(mark.opacity) / 100.0 })
            }
            _ => None,
        }));
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, running: &mut [Running]) {
        if self.shown.is_empty() || ctx.state.room.is_none() {
            return;
        }
        let start = frame.overlay.quads.len();
        let mut corners = Corners::default();
        let mut drawn = Vec::new();
        for shown in &self.shown {
            let Some(plugin) = running.iter_mut().find(|plugin| plugin.about().id == shown.plugin && plugin.is_well()) else { continue };
            let start = Instant::now();
            for mark in &shown.marks {
                draw(&mut self.painter, ctx.state, frame, plugin, mark, &mut corners, &mut drawn);
            }
            plugin.count(start.elapsed());
        }
        let id = *self.window.get_or_insert_with(WindowId::next);
        ctx.state.ui.claim_window(id, Context::Room, Rect::default(), None, start..frame.overlay.quads.len());
    }
}

fn draw(
    painter: &mut Painter,
    state: &mut State,
    frame: &mut Frame,
    plugin: &Running,
    mark: &Mark,
    corners: &mut Corners,
    drawn: &mut Vec<Quad>,
) {
    let white = state.screen.white;
    let moved = |[x, y]: [f32; 2]| [x + mark.right as f32, y + mark.down as f32];
    let mut place = |state: &State, size: (i32, i32)| -> Option<[f32; 2]> {
        let corner = match mark.at {
            Anchor::Corner(corner) => corners.place(state.screen.size(), corner, size),
            at => {
                let [x, y] = match at {
                    Anchor::User(_) | Anchor::Furni(_) => over_the_menu(state, anchored(state, at)?),
                    Anchor::Tile(_) | Anchor::Corner(_) => anchored(state, at)?,
                };
                [x - (size.0 / 2) as f32, y - size.1 as f32 - GAP as f32]
            }
        };
        Some(moved(corner).map(f32::round))
    };
    match &mark.drawing {
        Drawing::Line { to, color, width } => {
            let (Some(from), Some(to)) = (anchored(state, mark.at), anchored(state, *to)) else { return };
            let quad = line(white, moved(from), moved(to), *width as f32).tint(color.number(), u8::MAX);
            frame.overlay.push(faded(quad, mark.opacity));
        }
        Drawing::Tile { .. } => {}
        Drawing::Text { text, color, background } => {
            let style = Style::new(FontFace::of(TEXT_FACE, true, false), TEXT_SIZE, color.number());
            let (width, height) = (state.text.width(style, text).ceil() as i32, state.text.line_height(style).ceil() as i32);
            let size = (width + 2 * PADDING, height + PADDING);
            let Some([x, y]) = place(state, size) else { return };
            if let Some(background) = background {
                let quad = Quad::sprite(white, x, y, false).scaled(size.0 as f32, size.1 as f32).tint(background.number(), 200);
                frame.overlay.push(faded(quad, mark.opacity));
            }
            let start = frame.overlay.quads.len();
            let (x, y) = (x + PADDING as f32, y + (PADDING / 2) as f32);
            if background.is_none() {
                state.text.draw(&mut frame.overlay, Style { color: 0, ..style }, x + 1.0, y + 1.0, text);
            }
            state.text.draw(&mut frame.overlay, style, x, y, text);
            for quad in &mut frame.overlay.quads[start..] {
                *quad = faded(*quad, mark.opacity);
            }
        }
        Drawing::Image(_) | Drawing::Avatar { .. } => {
            let (subject, size) = match &mark.drawing {
                Drawing::Avatar { figure, facing, is_head } => {
                    let subject = Subject::Avatar { figure: figure.as_str().into(), facing: *facing, is_head: *is_head };
                    (subject, avatar_size(*is_head))
                }
                Drawing::Image(image) => {
                    let Some(size) = plugin.cover().images().size(image.file()) else { return };
                    (Subject::Image(image.file().into()), size)
                }
                _ => return,
            };
            let Some([x, y]) = place(state, size) else { return };
            painter.draw(state, plugin.cover(), &subject, drawn);
            for quad in drawn.iter() {
                frame.overlay.push(faded(quad.translated(x, y), mark.opacity));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_of_a_plugin_have_a_limit_however_they_are_shared_out() {
        let mark = Mark {
            at: Anchor::Corner(Corner::TopLeft),
            drawing: Drawing::Text { text: "a".repeat(5_000), color: plugins::color::Color::RED, background: None },
            right: 0,
            down: 0,
            opacity: 100,
        };
        let mut overlays = Overlays::default();
        (0..10).for_each(|action| overlays.set("evil", action, vec![mark.clone(); 200]));
        overlays.set("other", 0, vec![mark; 200]);
        let count =
            |plugin: &str| overlays.shown.iter().filter(|shown| shown.plugin == plugin).map(|shown| shown.marks.len()).sum::<usize>();
        assert_eq!((count("evil"), count("other")), (MOST_MARKS, 200));
        let marks = overlays.shown.iter().flat_map(|shown| &shown.marks);
        assert!(marks.into_iter().all(|mark| matches!(&mark.drawing, Drawing::Text { text, .. } if text.len() <= LONGEST_TEXT)));
    }

    #[test]
    fn the_marks_of_a_corner_go_one_below_another() {
        let mut corners = Corners::default();
        let first = corners.place((1000, 700), Corner::TopLeft, (40, 20));
        let second = corners.place((1000, 700), Corner::TopLeft, (40, 20));
        assert_eq!((first, second), ([12.0, 12.0], [12.0, 36.0]));
        let low = corners.place((1000, 700), Corner::BottomRight, (40, 20));
        assert_eq!(low, [744.0, 612.0]);
    }

    #[test]
    fn a_line_goes_from_one_point_to_the_other_with_its_width() {
        let quad = line(TexRect::default(), [10.0, 10.0], [30.0, 10.0], 4.0);
        assert_eq!((quad.origin, quad.axis_x, quad.axis_y), ([10.0, 8.0], [20.0, 0.0], [0.0, 4.0]));
    }
}
