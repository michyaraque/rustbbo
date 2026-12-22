pub mod icons;
mod layout;

pub use self::layout::{ICON_SIZE, pack_icon};

use std::sync::Arc;

use ahash::AHashMap;
use assets::gamedata::Furnidata;
use assets::products::Products;
use sound::trax::packs;

use super::form::Caption;

const CLASS_PREFIX: &str = "sound_set_";
const PRODUCT_PREFIX: &str = "A0 sound_set_";
const UNNAMED: &str = "?";
const SELECTED_LIGHTEN: f64 = 1.4;
const SELECTED_BLACK: u32 = 0x444444;
const UNKNOWN_COLOR: u32 = 15_708_416;
const COLORS: [u32; 74] = [
    6802640, 6802640, 13408512, 6737049, 16737894, 6724044, 4473924, 12303291, 16763955, 16751103, 8912896, 5592405, 10053171, 13395507,
    13421670, 6724095, 6710835, 13382451, 16724787, 6736896, 6724095, 3381555, 4473924, 6737151, 6710886, 3355443, 16764006, 13382604,
    16763904, 16724736, 13158, 16764159, 6697728, 0, 6710886, 4473924, 10079334, 16764006, 15658734, 4473924, 10079436, 26163, 4473924,
    4473924, 3355443, 3355443, 7829367, 3355494, 4473924, 16750848, 16763904, 4473924, 15658734, 10027263, 6710937, 3355494, 16763955,
    16711935, 13395456, 52428, 47872, 13408512, 6737151, 13421670, 3355392, 6723942, 6723840, 10053171, 6723840, 10079283, 15658734,
    14483456, 1205191, 6802640,
];

pub fn first_pack() -> i32 {
    packs::packs()[0]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundPack {
    pub id: i32,
    pub name: Caption,
}

pub fn class(pack: i32) -> String {
    format!("{CLASS_PREFIX}{pack}")
}

pub fn sound_packs(furnidata: &Furnidata, products: &Products) -> Arc<[SoundPack]> {
    let names: AHashMap<i32, &str> = furnidata
        .types()
        .filter(|(_, wall)| !wall)
        .filter_map(|(f, _)| Some((f.classname.strip_prefix(CLASS_PREFIX)?.parse().ok()?, &*f.name)))
        .collect();
    let pack = |id: i32| {
        let named = |name: &&str| !name.is_empty() && *name != UNNAMED;
        let furni = names.get(&id).copied().filter(named);
        let name = match furni.or_else(|| products.name(&format!("{PRODUCT_PREFIX}{id}")).filter(named)) {
            Some(name) => Caption::Raw(name.to_string()),
            None => Caption::Params { key: "wiredfurni.params.trax_sound.pack_name".into(), params: vec![("id", id.to_string())] },
        };
        SoundPack { id, name }
    };
    packs::packs().into_iter().map(pack).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SamplePad {
    pub pack: i32,
    pub selected: i32,
}

impl SamplePad {
    pub fn new(pack: i32) -> Self {
        Self { pack, selected: 0 }
    }

    fn base_color(self) -> u32 {
        packs::packs().iter().position(|&p| p == self.pack).map_or(UNKNOWN_COLOR, |i| COLORS[i])
    }

    fn colors(self) -> (u32, u32) {
        let base = self.base_color();
        (base, if base == 0 { SELECTED_BLACK } else { room::color::lighten(base, SELECTED_LIGHTEN) })
    }

    pub fn sample(self) -> i32 {
        packs::sample(self.pack, self.selected)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PackGrid {
    pub packs: Arc<[SoundPack]>,
    pub picked: Option<i32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pack_has_its_colour() {
        assert_eq!(packs::packs().len(), COLORS.len());
        assert_eq!(SamplePad::new(80).base_color(), 6_802_640);
        assert_eq!(SamplePad::new(1).base_color(), 13_408_512);
        assert_eq!(SamplePad::new(99).base_color(), UNKNOWN_COLOR);
        assert_eq!(SamplePad::new(32).colors(), (0, SELECTED_BLACK));
    }

    #[test]
    fn packs_take_their_furni_name_or_the_numbered_one() {
        let data = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[{"id":1,"classname":"sound_set_80","name":"Beats"},{"id":2,"classname":"sound_set_1","name":"?"}]},"wallitemtypes":{"furnitype":[]}}"#,
        )
        .unwrap();
        let products = Products::parse(br#"{"productdata":{"product":[{"code":"A0 sound_set_1","name":"Loops","description":""}]}}"#).unwrap();
        let named = sound_packs(&data, &products);
        assert_eq!(named[2].name, Caption::Raw("Loops".into()));
        let packs = sound_packs(&data, &Products::default());
        assert_eq!((packs[0].id, &packs[0].name), (80, &Caption::Raw("Beats".into())));
        assert_eq!(packs[2].id, 1);
        assert!(matches!(&packs[2].name, Caption::Params { params, .. } if params == &vec![("id", "1".to_string())]));
    }
}
