use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;

use super::super::form::{AssetButton, Caption, ControlId, Text};
use super::super::layout::{Env, Layouter, at, container};
use super::{FxPreview, HEIGHT, WIDTH};

const BLOCK_HEIGHT: i32 = 112;
const LABEL_MARGIN: i32 = 6;
const BUTTON_MARGIN: i32 = 5;
const RANDOMIZE: AssetButton = AssetButton { asset: "variablefx_randomize", tooltip: "wiredfurni.params.variablefx.preview.randomize" };

pub fn slot(id: ControlId) -> String {
    format!("wired_{}_fxpreview", id.0)
}

impl<E: Env> Layouter<'_, E> {
    pub(in super::super) fn fx_preview(&mut self, id: ControlId, preview: &FxPreview, e: i32) -> Node {
        let soft = self.style.m.soft_text_color;
        let bitmap = Node {
            kind: "bitmap".into(),
            name: slot(id).into(),
            rect: Rect::new(((e - WIDTH) / 2).max(0), (BLOCK_HEIGHT - HEIGHT) / 2, WIDTH, HEIGHT),
            params: PARENT_CONTEXT,
            ..Node::default()
        };
        let level =
            Caption::Params { key: "wiredfurni.params.variablefx.preview.zoom".into(), params: vec![("level", preview.zoom.to_string())] };
        let level = self.localize(&level);
        let zoom = self.text(&Text::stretch(Caption::Raw(String::new())).colored(soft), &level, 0);
        let zoom_x = LABEL_MARGIN.max(e - zoom.rect.w - LABEL_MARGIN);
        let title = Text { bold: true, ..Text::multiline(Caption::Raw(String::new())) }.colored(soft);
        let caption = self.localize(&Caption::params("variablefx.preview"));
        let label = self.text(&title, &caption, (zoom_x - LABEL_MARGIN - self.style.m.generic_horizontal_spacing).max(0));
        let button = self.asset_button(id, RANDOMIZE);
        let corner = ((e - button.rect.w - BUTTON_MARGIN).max(0), (BLOCK_HEIGHT - button.rect.h - BUTTON_MARGIN).max(0));
        container(
            e,
            BLOCK_HEIGHT,
            vec![bitmap, at(label, LABEL_MARGIN, LABEL_MARGIN), at(zoom, zoom_x, LABEL_MARGIN), at(button, corner.0, corner.1)],
        )
    }
}
