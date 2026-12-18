use proto::messages::{BadgeSetting, GroupEditorData};

use super::colors::ColorGrid;
use super::layers::{self, LAYER_COUNT, LayerOptions, grid_part_count, grid_part_index};

#[derive(Debug, Clone, Default)]
pub struct PartGrid {
    pub options: Option<LayerOptions>,
    pub visuals: Option<LayerOptions>,
    pub items: usize,
    pub hovered: Option<usize>,
    pub marker: Option<usize>,
    pub built: u32,
}

impl PartGrid {
    fn selected_part(&self) -> i32 {
        match (self.options, self.hovered) {
            (Some(options), Some(item)) => grid_part_index(&options, item),
            _ => -1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BadgeEditor {
    pub created: bool,
    hosted: bool,
    saved: Option<Vec<BadgeSetting>>,
    pub layers: [LayerOptions; LAYER_COUNT],
    pub grids: [ColorGrid; LAYER_COUNT],
    pub current: Option<LayerOptions>,
    pub grid: PartGrid,
    pub previews: [Option<LayerOptions>; LAYER_COUNT],
    pub selecting: bool,
}

impl Default for BadgeEditor {
    fn default() -> Self {
        Self {
            created: false,
            hosted: false,
            saved: None,
            layers: std::array::from_fn(LayerOptions::empty),
            grids: std::array::from_fn(|_| ColorGrid::new()),
            current: None,
            grid: PartGrid::default(),
            previews: [None; LAYER_COUNT],
            selecting: false,
        }
    }
}

impl BadgeEditor {
    pub fn initialized(&self) -> bool {
        self.created && self.saved.is_some()
    }

    pub fn create(&mut self, host: bool, saved: Option<&[BadgeSetting]>, data: Option<&GroupEditorData>) -> bool {
        if self.created {
            return false;
        }
        self.hosted |= host;
        if let Some(saved) = saved {
            self.saved = Some(saved.to_vec());
        }
        let (true, Some(saved), Some(data)) = (self.hosted, self.saved.clone(), data) else { return false };
        self.created = true;
        self.selecting = false;
        for grid in &mut self.grids {
            grid.attach(&data.badge_colors);
        }
        self.reset(&saved, Some(data));
        true
    }

    pub fn reset(&mut self, saved: &[BadgeSetting], data: Option<&GroupEditorData>) {
        if !self.initialized() {
            return;
        }
        self.selecting = false;
        self.saved = Some(saved.to_vec());
        self.current = None;
        for layer in 0..LAYER_COUNT {
            let options = layers::create(layer, saved.get(layer), data);
            self.set_layer_options(options);
            self.update_selected_part(layer);
        }
    }

    fn set_layer_options(&mut self, options: LayerOptions) {
        let layer = options.layer;
        let old = std::mem::replace(&mut self.layers[layer], options);
        let mut changed = old.grid != options.grid;
        if old.color != options.color {
            self.grids[layer].select_index(options.color);
            self.layers[layer].color = self.grids[layer].selected;
            changed = true;
        }
        if changed || old.part != options.part {
            self.update_selected_part(layer);
        }
    }

    fn update_selected_part(&mut self, layer: usize) {
        self.previews[layer] = Some(self.layers[layer]);
    }

    pub fn pick_color(&mut self, layer: usize, index: i32) {
        self.grids[layer].select_index(index);
        let selected = self.grids[layer].selected;
        if self.layers[layer].color != selected {
            self.layers[layer].color = selected;
            self.update_selected_part(layer);
        }
    }

    pub fn pick_position(&mut self, layer: usize, grid: (i32, i32)) {
        self.layers[layer].grid = grid;
        self.update_selected_part(layer);
    }

    pub fn show_select(&mut self, layer: usize, data: Option<&GroupEditorData>) {
        let previous = self.current.replace(self.layers[layer]);
        if previous.is_none_or(|p| !self.layers[layer].equal_visuals(&p)) {
            self.update_grid(data);
        } else {
            self.grid.options = self.current;
        }
        self.selecting = true;
    }

    fn update_grid(&mut self, data: Option<&GroupEditorData>) {
        let Some(current) = self.current else { return };
        self.grid.hovered = None;
        self.grid.options = Some(current);
        self.grid.visuals = Some(current);
        self.grid.items = data.map_or(0, |d| grid_part_count(&current, d));
        self.grid.marker = (0..self.grid.items).find(|&i| grid_part_index(&current, i) == current.part);
        self.grid.built = self.grid.built.wrapping_add(1);
    }

    pub fn hover_part(&mut self, item: usize) {
        if self.grid.hovered == Some(item) || item >= self.grid.items {
            return;
        }
        self.grid.hovered = Some(item);
        let part = self.grid.selected_part();
        if let Some(options) = self.grid.options.as_mut() {
            options.part = part;
            self.previews[options.layer] = Some(*options);
        }
    }

    pub fn click_part(&mut self, item: usize) {
        if item >= self.grid.items {
            return;
        }
        self.grid.marker = Some(item);
        let part = self.grid.selected_part();
        let Some(mut current) = self.current else { return };
        current.part = part;
        self.current = Some(current);
        self.set_layer_options(current);
        self.selecting = false;
    }

    pub fn view_change(&mut self) {
        if let (true, true, Some(current)) = (self.initialized(), self.selecting, self.current) {
            self.previews[current.layer] = Some(current);
            self.selecting = false;
        }
    }

    pub fn settings(&self, data: Option<&GroupEditorData>) -> Vec<i32> {
        layers::badge_settings(&self.layers, data)
    }

    pub fn primary_color_index(&self, data: Option<&GroupEditorData>) -> i32 {
        layers::primary_color_index(&self.layers, data)
    }

    pub fn secondary_color_index(&self) -> i32 {
        layers::secondary_color_index(&self.layers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{BadgePart, GroupColor};

    fn data() -> GroupEditorData {
        let part = |id: i32| BadgePart { id, file_name: format!("p{id}.gif"), mask_file_name: String::new() };
        GroupEditorData {
            base_parts: vec![part(1), part(2)],
            layer_parts: vec![part(21), part(22)],
            badge_colors: vec![GroupColor { id: 7, color: 0xFF0000 }, GroupColor { id: 8, color: 0x00FF00 }],
            ..Default::default()
        }
    }

    fn saved() -> Vec<BadgeSetting> {
        vec![BadgeSetting { part_id: 2, color_id: 8, position: 4 }, BadgeSetting { part_id: 22, color_id: 7, position: 0 }]
    }

    fn editor() -> BadgeEditor {
        let mut editor = BadgeEditor::default();
        assert!(!editor.create(false, Some(&saved()), Some(&data())));
        assert!(editor.create(true, None, Some(&data())));
        editor
    }

    #[test]
    fn creation_waits_for_the_host_settings_and_data() {
        let editor = editor();
        assert!(editor.initialized());
        assert_eq!(editor.layers[0], LayerOptions { layer: 0, part: 1, color: 1, grid: (1, 1) });
        assert_eq!(editor.layers[2], LayerOptions { layer: 2, part: -1, color: 0, grid: (-1, -1) });
        assert_eq!(editor.grids[0].selected, 1);
        assert_eq!(editor.settings(Some(&data())), vec![2, 8, 4, 22, 7, 0]);
        assert_eq!((editor.primary_color_index(Some(&data())), editor.secondary_color_index()), (0, 1));
    }

    #[test]
    fn picking_a_symbol_goes_through_the_part_grid() {
        let mut editor = editor();
        editor.show_select(2, Some(&data()));
        assert!(editor.selecting);
        assert_eq!((editor.grid.items, editor.grid.marker), (5, Some(0)));
        editor.hover_part(3);
        assert_eq!(editor.previews[2].map(|p| p.part), Some(2));
        editor.click_part(3);
        assert!(!editor.selecting);
        assert_eq!(editor.layers[2].part, 2);
        editor.pick_position(2, (2, 0));
        editor.pick_color(2, 1);
        assert_eq!(editor.settings(Some(&data())), vec![2, 8, 4, 22, 7, 0, 1, 8, 2]);
        let built = editor.grid.built;
        editor.show_select(2, Some(&data()));
        assert_eq!(editor.grid.built, built + 1);
        editor.view_change();
        assert_eq!((editor.selecting, editor.previews[2].map(|p| p.part)), (false, Some(2)));
    }
}
