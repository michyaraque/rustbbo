use proto::messages::GroupColor;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ColorGrid {
    pub colors: Option<Vec<GroupColor>>,
    pub selected: i32,
}

impl ColorGrid {
    pub fn new() -> Self {
        Self { colors: None, selected: -1 }
    }

    pub fn initialized(&self) -> bool {
        self.colors.is_some()
    }

    pub fn attach(&mut self, colors: &[GroupColor]) {
        if self.colors.is_none() {
            self.colors = Some(colors.to_vec());
        }
    }

    pub fn len(&self) -> usize {
        self.colors.as_ref().map_or(0, Vec::len)
    }

    pub fn select_index(&mut self, index: i32) {
        let index = index.max(0);
        if self.selected != index && (index as usize) < self.len() {
            self.selected = index;
        }
    }

    pub fn select_id(&mut self, id: i32) {
        let Some(colors) = self.colors.as_ref() else { return };
        let index = colors.iter().position(|c| c.id == id).map_or(0, |i| i as i32);
        self.select_index(index);
    }

    pub fn selected_color(&self) -> Option<GroupColor> {
        let index = usize::try_from(self.selected).ok()?;
        self.colors.as_ref()?.get(index).copied()
    }

    pub fn selected_id(&self) -> i32 {
        self.selected_color().map_or(0, |c| c.id)
    }
}

fn linear(channel: u32) -> f64 {
    let c = channel as f64 / 255.0;
    if c > 0.04045 { ((c + 0.055) / 1.055).powf(2.4) } else { c / 12.92 }
}

fn lab_axis(v: f64) -> f64 {
    if v > 0.008856 { v.powf(1.0 / 3.0) } else { 7.787 * v + 16.0 / 116.0 }
}

pub fn cie_lab(color: u32) -> (f64, f64, f64) {
    let (r, g, b) = (linear((color >> 16) & 255) * 100.0, linear((color >> 8) & 255) * 100.0, linear(color & 255) * 100.0);
    let x = r * 0.4124 + g * 0.3576 + b * 0.1805;
    let y = r * 0.2126 + g * 0.7152 + b * 0.0722;
    let z = r * 0.0193 + g * 0.1192 + b * 0.9505;
    let (x, y, z) = (lab_axis(x / 95.047), lab_axis(y / 100.0), lab_axis(z / 108.883));
    (116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z))
}

fn closest(color: u32, candidates: &[GroupColor]) -> i32 {
    let target = cie_lab(color);
    let mut best = (0, f64::MAX);
    for (index, candidate) in candidates.iter().enumerate() {
        let lab = cie_lab(candidate.color);
        let distance = (target.0 - lab.0).powi(2) + (target.1 - lab.1).powi(2) + (target.2 - lab.2).powi(2);
        if distance < best.1 {
            best = (index, distance);
        }
    }
    candidates[best.0].id
}

pub fn matching_color_id(badge_colors: &[GroupColor], index: i32, candidates: &[GroupColor]) -> i32 {
    match usize::try_from(index).ok().and_then(|i| badge_colors.get(i)) {
        Some(color) if !candidates.is_empty() => closest(color.color, candidates),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors(list: &[(i32, u32)]) -> Vec<GroupColor> {
        list.iter().map(|&(id, color)| GroupColor { id, color }).collect()
    }

    #[test]
    fn selection_clamps_and_falls_back_to_the_first_colour() {
        let mut grid = ColorGrid::new();
        grid.select_index(2);
        assert_eq!(grid.selected, -1);
        grid.attach(&colors(&[(4, 0xFF0000), (5, 0x00FF00)]));
        grid.select_index(-3);
        assert_eq!((grid.selected, grid.selected_id()), (0, 4));
        grid.select_id(5);
        assert_eq!(grid.selected_id(), 5);
        grid.select_index(9);
        assert_eq!(grid.selected, 1);
        grid.select_id(99);
        assert_eq!(grid.selected, 0);
    }

    #[test]
    fn badge_colours_match_the_closest_guild_colour_in_lab_space() {
        let badge = colors(&[(1, 0xFFD601), (2, 0x1F8BD8)]);
        let guild = colors(&[(10, 0xEEEEEE), (11, 0xFFCC00), (12, 0x2255CC)]);
        assert_eq!((matching_color_id(&badge, 0, &guild), matching_color_id(&badge, 1, &guild)), (11, 12));
        assert_eq!((matching_color_id(&badge, 5, &guild), matching_color_id(&badge, 0, &[])), (0, 0));
        let white = cie_lab(0xFFFFFF);
        assert!((white.0 - 100.0).abs() < 0.1 && white.1.abs() < 0.1 && white.2.abs() < 0.1);
    }
}
