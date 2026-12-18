use assets::gamedata::Variables;
use proto::messages::StuffValues;

pub const WIDGET: &str = "recolorableFurnitureWidget";
pub const CELL_ASSETS: [(&str, &str); 3] = [("border", "ctlg_clr_27x22_1"), ("color", "ctlg_clr_27x22_2"), ("chosen", "ctlg_clr_27x22_3")];
pub const CELL_SIZE: (i32, i32) = (27, 22);
const PALETTE_TO_FURNI: &str = "recolorable_bc.palette_to_furni";
const PALETTE: &str = "recolorable_bc.palette.";
const DEFAULT_PALETTE: &str = "default";
const WHITE: u32 = 0xFFFFFF;

pub fn palette(variables: &Variables, class: &str) -> Vec<u32> {
    let mut name = DEFAULT_PALETTE.to_string();
    for entry in variables.get(PALETTE_TO_FURNI).unwrap_or_default().split(';') {
        let parts: Vec<&str> = entry.split('=').collect();
        if let [palette, classes] = parts.as_slice()
            && classes.split(',').any(|c| c.trim() == class)
        {
            name = palette.trim().to_string();
        }
    }
    let Some(colours) = variables.get(&format!("{PALETTE}{name}")) else { return Vec::new() };
    colours
        .split(',')
        .map(str::trim)
        .filter(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit()))
        .filter_map(|c| u32::from_str_radix(c, 16).ok())
        .collect()
}

pub fn channels(colour: u32) -> String {
    format!("{},{},{}", (colour >> 16) & 255, (colour >> 8) & 255, colour & 255)
}

pub fn stuff(colour: u32) -> StuffValues {
    let [r, g, b] = [(colour >> 16) & 255, (colour >> 8) & 255, colour & 255].map(|c| c.to_string());
    StuffValues::Map(vec![("state".into(), "0".into()), ("r".into(), r), ("g".into(), g), ("b".into(), b)])
}

#[derive(Debug, Clone, PartialEq)]
pub struct Recolor {
    pub colours: Vec<u32>,
    pub colour: u32,
    pub preview: Option<StuffValues>,
}

impl Default for Recolor {
    fn default() -> Self {
        Self { colours: Vec::new(), colour: WHITE, preview: None }
    }
}

impl Recolor {
    pub fn offer(&mut self, colours: Vec<u32>) -> Option<u32> {
        self.colours = colours;
        if self.colours.is_empty() {
            self.preview = None;
            return None;
        }
        let colour = if self.colours.contains(&self.colour) { self.colour } else { self.colours[0] };
        Some(self.apply(colour))
    }

    pub fn pick(&mut self, index: usize) -> Option<u32> {
        let colour = *self.colours.get(index)?;
        Some(self.apply(colour))
    }

    fn apply(&mut self, colour: u32) -> u32 {
        self.colour = colour;
        self.preview = Some(stuff(colour));
        colour
    }

    pub fn chosen(&self) -> Option<usize> {
        self.colours.iter().position(|&c| c == self.colour)
    }

    pub fn extra_for(&self, colours: &[u32]) -> Option<String> {
        let colour = if colours.contains(&self.colour) { self.colour } else { *colours.first()? };
        Some(channels(colour))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables() -> Variables {
        Variables::parse(
            "recolorable_bc.palette_to_furni=pastel=bc_a, bc_b;bright=bc_c\n\
             recolorable_bc.palette.default=FFFFFF,000000\n\
             recolorable_bc.palette.pastel=FFCCCC, CCFFCC,zz,CCCCFF\n\
             recolorable_bc.palette.bright=FF0000",
        )
    }

    #[test]
    fn classes_take_their_palette_or_the_default_one() {
        let v = variables();
        assert_eq!(palette(&v, "bc_b"), vec![0xFFCCCC, 0xCCFFCC, 0xCCCCFF]);
        assert_eq!(palette(&v, "bc_c"), vec![0xFF0000]);
        assert_eq!(palette(&v, "bc_other"), vec![0xFFFFFF, 0x000000]);
        assert_eq!(palette(&Variables::default(), "bc_a"), Vec::<u32>::new());
    }

    #[test]
    fn the_chosen_colour_survives_offers_that_have_it() {
        let mut r = Recolor::default();
        assert_eq!(r.offer(vec![0x000000, 0xFFFFFF]), Some(0xFFFFFF));
        assert_eq!(r.pick(0), Some(0x000000));
        assert_eq!(r.offer(vec![0xFF0000, 0x000000]), Some(0x000000));
        assert_eq!(r.offer(vec![0xFF0000]), Some(0xFF0000));
        assert_eq!(r.chosen(), Some(0));
        assert_eq!(r.extra_for(&[0x00FF00, 0xFF0000]).as_deref(), Some("255,0,0"));
        assert_eq!(r.extra_for(&[0x00FF00]).as_deref(), Some("0,255,0"));
        assert_eq!(r.offer(Vec::new()), None);
        assert_eq!(r.preview, None);
    }
}
