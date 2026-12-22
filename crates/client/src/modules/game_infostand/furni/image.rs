use proto::messages::{StuffData, StuffValues};
use ui::window::Window;

use super::{ELEMENTS, IMAGE_CONTAINER};

pub(super) const IMAGE: &str = "image";
pub(super) const EXTERNAL_IMAGE: &str = "external_image";
pub(super) const MAX_IMAGE_WIDTH: i32 = 140;
pub(super) const MAX_IMAGE_HEIGHT: i32 = 200;
pub(super) const IMAGE_DIRECTION: i32 = 180;
pub(super) const IMAGE_SCALE: i32 = 64;
pub(super) const INITIAL_STATE: i32 = -1;
pub(super) const BLANK_IMAGE_HEIGHT: i32 = 40;

pub(super) fn image_state(data: &StuffData) -> i32 {
    if data.values == StuffValues::Legacy { INITIAL_STATE } else { data.state_number() }
}

pub(super) fn fit_image(window: &mut Window, height: i32) -> bool {
    let holder = if window.root.find(IMAGE_CONTAINER).is_some() { IMAGE_CONTAINER } else { ELEMENTS };
    let Some(container) = window.node_mut(holder) else { return false };
    let Some(at) = container.children.iter().position(|c| &*c.name == IMAGE) else { return false };
    let image = &mut container.children[at];
    let wanted = height.min(MAX_IMAGE_HEIGHT).max(image.height_limits.0);
    let delta = wanted - image.rect.h;
    if delta == 0 {
        return false;
    }
    let width = image.rect.w;
    image.resize(width, wanted);
    if image.params & ui::param::REFLECT_V != 0 {
        container.rect.h += delta;
        let size = (container.rect.w, container.rect.h);
        for (i, sibling) in container.children.iter_mut().enumerate() {
            if i != at {
                sibling.follow_parent(0, delta, size);
            }
        }
    }
    true
}
