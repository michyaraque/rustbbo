pub mod breeding;
mod preview;
pub mod products;
pub mod rename;
pub mod seed;

use proto::messages::{RoomPet, UnitKind};
use ui::layout::Node;
use ui::window::Window;

use crate::content::localization::Params;
use crate::host::State;
use crate::modules::game_avatar::Unit;
use crate::windows::dialog::fit_to_content;

const CONTENT: &str = "_CONTENT";
const GROWN_LEVEL: i32 = 7;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PetRequest {
    Rename { pet_id: i32, name: String },
    CancelRename,
    Renamed { pet_id: i32 },
    Breed { pet_id: i32 },
    UseFurni { furni_id: i32 },
    UseOwnedFurni { item_id: i32, type_id: i32 },
    PlantSeed { furni_id: i32 },
}

pub fn pet_type(figure: &str) -> i32 {
    figure.split(' ').next().and_then(|kind| kind.parse().ok()).unwrap_or(-1)
}

fn room_pet(state: &State, index: i32) -> Option<(&Unit, &RoomPet)> {
    let unit = state.units.get(index)?;
    unit.info.pet.as_ref().filter(|_| unit.info.kind == UnitKind::Pet).map(|pet| (unit, pet))
}

fn index_of(state: &State, pet_id: i32) -> Option<i32> {
    let mut units = state.units.map.values();
    units.find(|unit| unit.info.kind == UnitKind::Pet && unit.info.web_id == pet_id).map(|unit| unit.info.index)
}

fn grown_posture(level: i32) -> String {
    if level < GROWN_LEVEL { format!("grw{level}") } else { "std".into() }
}

fn fill(window: &mut Window, path: &[&str], parameter: &str, value: &str) {
    if let Some(node) = window.node_at_mut(path) {
        node.caption = node.caption.fill_param(parameter, value);
    }
}

fn titled(frame: &Node, parameter: &str, value: &str) -> Window {
    let mut root = frame.clone();
    let title = root.caption.fill_param(parameter, value);
    root.set_caption(&title);
    Window::new(root)
}

fn set_content(window: &mut Window, content: Node) {
    if let Some(holder) = window.root.find_tag_mut(CONTENT) {
        holder.children.clear();
        holder.children.push(content);
    }
}

fn fit(window: &mut Window, state: &mut State) {
    if let Some(boot) = state.boot.as_ref() {
        crate::windows::autosize(window, &boot.content.ui, &mut state.text);
    }
    fit_to_content(window);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pet_types_and_plant_postures_come_from_the_figure_and_level() {
        assert_eq!((pet_type("16 2 FFFFFF 0"), pet_type("")), (16, -1));
        assert_eq!((grown_posture(3), grown_posture(7)), ("grw3".into(), "std".into()));
    }

    #[test]
    fn dialogs_name_their_pet_in_the_title() {
        let frame = Node { caption: "Use on %name%".into(), ..Node::default() };
        assert_eq!(titled(&frame, "name", "Biscuit").root.caption, "Use on Biscuit");
    }
}
