use assets::gamedata::{Gamedata, color_index};
use proto::messages::CompetitionEntrySubmitResult;
use render::Quad;
use ui::layout::Node;

use crate::engine::assets::AssetStore;
use crate::imaging::furni_image::FurniImages;

pub const GRID: &str = "required_furnis_itemgrid";
const ICON: &str = "furni_icon";
const TICK: &str = "tick_icon";

struct Slot {
    name: String,
    class: String,
    centre: [f32; 2],
    quads: Vec<Quad>,
}

#[derive(Default)]
pub struct RequiredFurnis {
    slots: Vec<Slot>,
    images: FurniImages,
    drawn: Option<u64>,
}

impl RequiredFurnis {
    pub fn fill(&mut self, grid: &mut Node, result: &CompetitionEntrySubmitResult) {
        self.drawn = None;
        self.slots.truncate(result.required_furnis.len());
        for item in grid.children.iter_mut().skip(result.required_furnis.len()) {
            item.visible = false;
        }
        for (index, class) in result.required_furnis.iter().enumerate() {
            if grid.children.len() <= index {
                let Some(first) = grid.children.first().cloned() else { return };
                grid.children.push(first);
            }
            let item = &mut grid.children[index];
            item.visible = true;
            if let Some(tick) = item.find_mut(TICK) {
                tick.visible = !result.is_missing(class);
            }
            let Some(icon) = item.children.iter_mut().find(|node| node.name.starts_with(ICON)) else { continue };
            let name = format!("{ICON}:{index}");
            icon.name = name.as_str().into();
            let centre = [icon.rect.w as f32 / 2.0, icon.rect.h as f32 / 2.0];
            let slot = Slot { name, class: class.clone(), centre, quads: Vec::new() };
            match self.slots.get_mut(index) {
                Some(old) => *old = slot,
                None => self.slots.push(slot),
            }
        }
    }

    pub fn draw(&mut self, assets: &mut AssetStore, gamedata: &Gamedata) {
        if self.drawn == Some(assets.epoch()) {
            return;
        }
        for Slot { class, centre, quads, .. } in &mut self.slots {
            quads.clear();
            self.images.icon(assets, gamedata, class, color_index(class), *centre, quads);
        }
        self.drawn = self.slots.iter().all(|slot| !slot.quads.is_empty()).then(|| assets.epoch());
    }

    pub fn bitmaps(&self) -> Vec<(&str, &[Quad])> {
        self.slots.iter().map(|slot| (slot.name.as_str(), slot.quads.as_slice())).collect()
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::EntryResult;

    use super::*;

    fn result(required: &[&str], missing: &[&str]) -> CompetitionEntrySubmitResult {
        let classes = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        CompetitionEntrySubmitResult {
            goal_id: 1,
            goal_code: "garden".into(),
            result: EntryResult::PrerequisitesNotMet,
            required_furnis: classes(required),
            missing_furnis: classes(missing),
        }
    }

    #[test]
    fn every_required_furni_gets_its_own_slot() {
        let named = |name: &str| Node { name: name.into(), ..Node::default() };
        let item = Node { children: vec![named(ICON), named(TICK)], ..Node::default() };
        let mut grid = Node { children: vec![item], ..Node::default() };
        let mut required = RequiredFurnis::default();
        required.fill(&mut grid, &result(&["chair", "lamp", "rug"], &["lamp"]));
        let names: Vec<&str> = grid.children.iter().map(|item| &*item.children[0].name).collect();
        assert_eq!(names, ["furni_icon:0", "furni_icon:1", "furni_icon:2"]);
        assert_eq!(grid.children.iter().map(|item| item.children[1].visible).collect::<Vec<_>>(), [true, false, true]);
        required.fill(&mut grid, &result(&["sofa"], &["sofa"]));
        assert_eq!(grid.children.iter().map(|item| item.visible).collect::<Vec<_>>(), [true, false, false]);
        assert_eq!((required.slots.len(), required.slots[0].class.as_str()), (1, "sofa"));
    }
}
