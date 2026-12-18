use proto::messages::{BadgePart, BadgeSetting, GroupEditorData};

pub const LAYER_COUNT: usize = 5;
pub const BASE_LAYER: usize = 0;
const GRID: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerOptions {
    pub layer: usize,
    pub part: i32,
    pub color: i32,
    pub grid: (i32, i32),
}

impl LayerOptions {
    pub fn empty(layer: usize) -> Self {
        Self { layer, part: -1, color: -1, grid: (-1, -1) }
    }

    pub fn is_base(&self) -> bool {
        self.layer == BASE_LAYER
    }

    pub fn set_grid(&mut self, position: i32) {
        self.grid = (position % GRID, position / GRID);
    }

    pub fn position(&self) -> i32 {
        self.grid.1 * GRID + self.grid.0
    }

    pub fn equal_visuals(&self, other: &LayerOptions) -> bool {
        self.grid == other.grid && self.color == other.color && self.is_base() == other.is_base()
    }
}

pub fn symbol_parts(data: &GroupEditorData) -> impl Iterator<Item = &BadgePart> {
    data.layer_parts.iter().chain(&data.base_parts)
}

fn symbol_count(data: &GroupEditorData) -> usize {
    data.layer_parts.len() + data.base_parts.len()
}

pub fn create(layer: usize, saved: Option<&BadgeSetting>, data: Option<&GroupEditorData>) -> LayerOptions {
    let mut options = LayerOptions { color: 0, ..LayerOptions::empty(layer) };
    let (Some(saved), Some(data)) = (saved, data) else { return options };
    options.set_grid(saved.position);
    if let Some(index) = data.badge_colors.iter().position(|c| c.id == saved.color_id) {
        options.color = index as i32;
    }
    let found = if layer == BASE_LAYER {
        data.base_parts.iter().position(|p| p.id == saved.part_id)
    } else {
        symbol_parts(data).position(|p| p.id == saved.part_id)
    };
    if let Some(index) = found {
        options.part = index as i32;
    }
    options
}

pub fn part_id(options: &LayerOptions, data: Option<&GroupEditorData>) -> i32 {
    let Some(data) = data.filter(|_| options.part >= 0) else { return -1 };
    let index = options.part as usize;
    let part = if options.is_base() { data.base_parts.get(index) } else { symbol_parts(data).nth(index) };
    part.map_or(-1, |p| p.id)
}

pub fn color_id(options: &LayerOptions, data: Option<&GroupEditorData>) -> i32 {
    let Some(data) = data.filter(|_| options.color >= 0) else { return -1 };
    data.badge_colors.get(options.color as usize).map_or(-1, |c| c.id)
}

pub fn badge_settings(layers: &[LayerOptions], data: Option<&GroupEditorData>) -> Vec<i32> {
    let mut out = Vec::new();
    for options in layers {
        let part = part_id(options, data);
        if part < 0 {
            continue;
        }
        let color = color_id(options, data);
        if color >= 0 {
            out.extend([part, color, options.position()]);
        }
    }
    out
}

pub fn primary_color_index(layers: &[LayerOptions], data: Option<&GroupEditorData>) -> i32 {
    layers.iter().rfind(|o| part_id(o, data) >= 0 && color_id(o, data) >= 0).map_or(0, |o| o.color)
}

pub fn secondary_color_index(layers: &[LayerOptions]) -> i32 {
    layers.first().map_or(0, |o| o.color)
}

pub fn grid_part_count(options: &LayerOptions, data: &GroupEditorData) -> usize {
    if options.is_base() { data.base_parts.len() } else { symbol_count(data) + 1 }
}

pub fn grid_part_index(options: &LayerOptions, item: usize) -> i32 {
    if options.is_base() { item as i32 } else { item as i32 - 1 }
}

pub fn grid_part<'a>(options: &LayerOptions, data: &'a GroupEditorData, part: i32) -> Option<&'a BadgePart> {
    let index = usize::try_from(part).ok()?;
    if options.is_base() { data.base_parts.get(index) } else { symbol_parts(data).nth(index) }
}

pub fn pick_grid(local: (i32, i32)) -> (i32, i32) {
    let cell = |v: i32| v.div_euclid(14).clamp(0, 2);
    (cell(local.0), cell(local.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::GroupColor;

    fn data() -> GroupEditorData {
        let part = |id: i32| BadgePart { id, file_name: format!("p{id}.gif"), mask_file_name: String::new() };
        GroupEditorData {
            base_parts: vec![part(1), part(2)],
            layer_parts: vec![part(21), part(22)],
            badge_colors: vec![GroupColor { id: 7, color: 0xFF0000 }, GroupColor { id: 8, color: 0x00FF00 }],
            ..Default::default()
        }
    }

    #[test]
    fn saved_settings_become_layer_options() {
        let data = data();
        let base = create(0, Some(&BadgeSetting { part_id: 2, color_id: 8, position: 4 }), Some(&data));
        assert_eq!(base, LayerOptions { layer: 0, part: 1, color: 1, grid: (1, 1) });
        let symbol = create(1, Some(&BadgeSetting { part_id: 1, color_id: 9, position: 5 }), Some(&data));
        assert_eq!(symbol, LayerOptions { layer: 1, part: 2, color: 0, grid: (2, 1) });
        assert_eq!(create(2, None, Some(&data)), LayerOptions { layer: 2, part: -1, color: 0, grid: (-1, -1) });
    }

    #[test]
    fn settings_skip_layers_without_a_part_or_colour() {
        let data = data();
        let layers = [
            LayerOptions { layer: 0, part: 0, color: 1, grid: (1, 1) },
            LayerOptions { layer: 1, part: 3, color: 0, grid: (0, 2) },
            LayerOptions { layer: 2, part: -1, color: 0, grid: (0, 0) },
            LayerOptions { layer: 3, part: 0, color: 5, grid: (0, 0) },
        ];
        assert_eq!(badge_settings(&layers, Some(&data)), vec![1, 8, 4, 2, 7, 6]);
        assert_eq!((primary_color_index(&layers, Some(&data)), secondary_color_index(&layers)), (0, 1));
        assert_eq!(badge_settings(&layers, None), Vec::<i32>::new());
    }

    #[test]
    fn symbol_grids_start_with_the_empty_part() {
        let data = data();
        let symbol = LayerOptions::empty(2);
        assert_eq!((grid_part_count(&symbol, &data), grid_part_index(&symbol, 0)), (5, -1));
        assert_eq!(grid_part(&symbol, &data, 2).map(|p| p.id), Some(1));
        let base = LayerOptions::empty(0);
        assert_eq!((grid_part_count(&base, &data), grid_part_index(&base, 0)), (2, 0));
        assert_eq!([pick_grid((0, 0)), pick_grid((14, 27)), pick_grid((42, 60)), pick_grid((-3, 2))], [(0, 0), (1, 1), (2, 2), (0, 0)]);
    }
}
