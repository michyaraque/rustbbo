pub mod dialog;
mod disabling;
pub mod dropdown;
pub mod droplist;
pub mod editing;
pub mod extension_panel;
pub mod field_errors;
mod fields;
pub mod html_labels;
pub mod html_texts;
pub mod lazy_grid;
pub mod lazy_list;
mod lines;
pub mod link_color;
pub mod lists;
pub mod menu;
pub mod modal;
mod painter;
pub mod panel;
pub mod placeholders;
pub mod reading;
mod repaint;
pub mod rich_html;
pub mod shapes;
pub mod slices;
pub mod table;
pub mod view_panel;
pub mod words;

use render::DrawList;
use ui::layout::Node;
use ui::paint::TextSpec;
use ui::skin::Rect;

use self::lines::{draw_line, line_x};
use crate::content::UiContent;
use crate::engine::text::{FontFace, Style, TextCache};

pub use self::disabling::{disable_choices, disable_section, disable_section_by};
pub use self::fields::draw_edited_line;
use self::fields::read_words;
pub(crate) use self::lines::{GUTTER, style, wrap_lines};
pub use self::lines::{autosize, css_style, fitting_width, text_height, text_width, text_within, widest_line};
pub use self::painter::{WindowPainter, fade};

fn draw_html(cache: &mut TextCache, out: &mut DrawList, rect: Rect, html: &str, spec: &TextSpec) {
    let runs = ui::paint::html_runs(html);
    if spec.wrap || spec.caret {
        let mut end = 0;
        let mut line = 0;
        let inks: Vec<fields::Inked> = runs
            .iter()
            .map(|run| {
                end += run.text.chars().count() + run.line - line;
                line = run.line;
                fields::Inked { end, color: run.color.unwrap_or(spec.color) }
            })
            .collect();
        return fields::draw_wrapped(cache, out, rect, &ui::paint::plain_html(html), spec, &inks);
    }
    let base = style(spec, spec.color);
    let line_height = cache.line_height(base);
    let run_style = |r: &ui::paint::HtmlRun| Style {
        face: FontFace::of(spec.face, spec.bold || r.bold, spec.italic),
        color: r.color.unwrap_or(spec.color),
        ..base
    };
    let lines = runs.last().map_or(0, |r| r.line + 1);
    let mut y = rect.y as f32 + GUTTER;
    for line in 0..lines {
        if !spec.multiline && line > 0 {
            break;
        }
        let width: f32 = runs.iter().filter(|r| r.line == line).map(|r| cache.width(run_style(r), &r.text)).sum();
        let mut x = line_x(rect, spec.align, width);
        for r in runs.iter().filter(|r| r.line == line) {
            x += draw_line(cache, out, run_style(r), spec, (x, y), &r.text);
        }
        y += line_height;
    }
}

const DROP_ITEM: &str = "dropmenu_item";

pub fn drop_list(
    ui: &UiContent,
    text: &mut TextCache,
    menu: &Node,
    at: Rect,
    selected: Option<usize>,
    desktop: (i32, i32),
) -> ui::window::Window {
    let size = ui.templates.layout_size(&ui.theme.descriptions, DROP_ITEM, menu.style).unwrap_or_default();
    let items = menu
        .items
        .iter()
        .enumerate()
        .map(|(i, caption)| {
            let mut item = Node {
                kind: DROP_ITEM.into(),
                name: ui::dropmenu::item_name(i).into(),
                rect: Rect::new(0, 0, size.w, size.h),
                params: ui::param::INPUT_PROCESSOR | ui::param::EXPAND_TO_CHILDREN,
                style: menu.style,
                caption: ui::dropmenu::item_text(caption),
                ..Node::default()
            };
            ui::expand::expand(&mut item, &ui.theme.descriptions, &ui.templates);
            let mut window = ui::window::Window::new(item);
            autosize(&mut window, ui, text);
            window.root.into_node()
        })
        .collect();
    let mut view = Node {
        kind: menu.kind.clone(),
        rect: at,
        params: ui::param::EXPAND_TO_CHILDREN,
        style: menu.style,
        color: menu.color,
        ..Node::default()
    };
    ui::expand::expand(&mut view, &ui.theme.descriptions, &ui.templates);
    ui::dropmenu::expand_view(&mut view, items, selected, Rect::new(0, 0, desktop.0, desktop.1));
    let origin = (view.rect.x, view.rect.y);
    view.rect.x = 0;
    view.rect.y = 0;
    let mut window = ui::window::Window::new(view).in_context(ui::window::Context::Popups);
    window.origin = origin;
    window.arrange();
    window
}
