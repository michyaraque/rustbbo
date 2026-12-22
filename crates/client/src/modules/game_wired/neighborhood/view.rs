use ui::layout::Node;
use ui::param::{INPUT_PROCESSOR, PARENT_CONTEXT};
use ui::skin::{Rect, State};
use ui::window::KEEP_STATE;

use super::super::form::{ControlId, ToggleAsset};
use super::super::hit::Hit;
use super::super::layout::{Env, Layouter, at, container};
use super::super::style;
use super::super::widgets::{ASSET_BUTTON, ASSET_IMAGE};
use super::bitmap::asset;
use super::drawing::FloorDrawing;

const BORDER_VIEW: &str = "border_view";
const MARGIN: i32 = 5;
const SPLITTER_WIDTH: i32 = 1;

impl<E: Env> Layouter<'_, E> {
    pub(in super::super) fn floor(&mut self, id: ControlId, drawing: &FloorDrawing, e: i32) -> Node {
        let picture = drawing.picture(|image| self.env.image_size(asset(image)).unwrap_or((0, 0)));
        let bitmap = Node {
            kind: "bitmap".into(),
            name: Hit::Floor(id).name().into(),
            rect: Rect::new((e - picture.width) / 2, MARGIN, picture.width, picture.height),
            params: INPUT_PROCESSOR | PARENT_CONTEXT,
            ..Node::default()
        };
        let mut border = self.env.view(BORDER_VIEW).unwrap_or_default();
        border.color = Some(self.style.m.advanced_background_color);
        border.resize(e, picture.height + 2 * MARGIN);
        border.children = vec![bitmap];
        at(border, 0, 0)
    }

    pub(in super::super) fn toggle_asset(&mut self, id: ControlId, button: ToggleAsset) -> Node {
        let mut node = self.style.element(ASSET_BUTTON);
        node.name = Hit::Button(id).name().into();
        let name = style::asset_full_name(self.style.kind, button.asset, |n| self.env.has_asset(n));
        if let Some(image) = node.find_mut(ASSET_IMAGE) {
            image.vars.insert("asset_uri".into(), name.into());
        }
        if button.selected {
            node.state = if self.style.m.volter { State::Hovering } else { State::Pressed };
            node.tags.push(KEEP_STATE.into());
        }
        at(node, 0, 0)
    }

    pub(in super::super) fn vertical_splitter(&self) -> Node {
        let height = self.style.element(ASSET_BUTTON).rect.h;
        Node { background: true, color: Some(self.style.m.vertical_splitter_color), ..container(SPLITTER_WIDTH, height, Vec::new()) }
    }
}
