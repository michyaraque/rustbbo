use assets::gamedata::{FurniType, Gamedata, base_class};
use proto::messages::CatalogOffer;

use super::product::{Pricing, furni_of, pricing};

const COLOUR_GROUPS: &str = "default_3x3_color_grouping";
const SPACES: &str = "spaces_new";
const SURFACES: [&str; 3] = ["wallpaper", "floor", "landscape"];
const BUILDERS_PREFIX: &str = "bc_";
const WHITE: u32 = 0xFF_FFFF;
const NEAR_WHITE: u32 = 0xFF_FFFE;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Variant {
    index: usize,
    offer: usize,
    colour: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ColourGroup {
    base: String,
    variants: Vec<Variant>,
    shown: usize,
}

impl ColourGroup {
    fn colours(&self) -> Vec<u32> {
        let mut slots: Vec<(usize, u32)> = Vec::new();
        for variant in &self.variants {
            if slots.iter().any(|(_, colour)| *colour == variant.colour) {
                continue;
            }
            match slots.iter_mut().find(|(index, _)| *index == variant.index) {
                Some(slot) => slot.1 = variant.colour,
                None => slots.push((variant.index, variant.colour)),
            }
        }
        slots.sort_unstable_by_key(|(index, _)| *index);
        slots.into_iter().map(|(_, colour)| colour).collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct SurfaceGroups {
    offers: [Vec<usize>; SURFACES.len()],
    picks: [usize; SURFACES.len()],
    open: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Arrangement {
    #[default]
    Plain,
    Colours(Vec<ColourGroup>),
    Surfaces(SurfaceGroups),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub colours: Vec<u32>,
    pub chosen: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shelf {
    cells: Vec<usize>,
    arrangement: Arrangement,
}

fn colour_variant(furni: &FurniType) -> Option<(&str, usize)> {
    let (base, index) = furni.classname.split_once('*')?;
    Some((base, index.parse().ok()?))
}

fn last_tint(furni: &FurniType) -> u32 {
    furni.colors.iter().rev().copied().find(|&colour| colour != WHITE).unwrap_or(WHITE)
}

impl Shelf {
    pub fn new(layout: &str, offers: &[CatalogOffer], gamedata: &Gamedata) -> Self {
        match layout {
            COLOUR_GROUPS => Self::by_colour(offers, gamedata),
            SPACES => Self::by_surface(offers, gamedata),
            _ => Self { cells: (0..offers.len()).collect(), arrangement: Arrangement::Plain },
        }
    }

    fn by_colour(offers: &[CatalogOffer], gamedata: &Gamedata) -> Self {
        let mut groups: Vec<ColourGroup> = Vec::new();
        let mut cells = Vec::new();
        for (offer, data) in offers.iter().enumerate() {
            let Some((furni, (base, index))) = furni_of(gamedata, data).and_then(|f| Some((f, colour_variant(f)?))) else {
                cells.push(offer);
                continue;
            };
            let variant = Variant { index, offer, colour: last_tint(furni) };
            match groups.iter_mut().find(|group| group.base == base) {
                Some(group) => {
                    if base.starts_with(BUILDERS_PREFIX) && matches!(variant.colour, WHITE | NEAR_WHITE) {
                        group.shown = offer;
                    }
                    group.variants.push(variant);
                }
                None => groups.push(ColourGroup { base: base.to_string(), variants: vec![variant], shown: offer }),
            }
        }
        cells.extend(groups.iter().map(|group| group.shown));
        cells.sort_unstable();
        Self { cells, arrangement: Arrangement::Colours(groups) }
    }

    fn by_surface(offers: &[CatalogOffer], gamedata: &Gamedata) -> Self {
        let mut groups = SurfaceGroups::default();
        for (offer, data) in offers.iter().enumerate() {
            let sold = matches!(pricing(data), Pricing::Single | Pricing::Multi);
            let Some(furni) = furni_of(gamedata, data).filter(|_| sold) else { continue };
            if let Some(group) = SURFACES.iter().position(|surface| *surface == base_class(&furni.classname)) {
                groups.offers[group].push(offer);
            }
        }
        Self { cells: groups.offers[0].clone(), arrangement: Arrangement::Surfaces(groups) }
    }

    pub fn cells(&self) -> &[usize] {
        &self.cells
    }

    pub fn offer_at(&self, cell: usize) -> Option<usize> {
        self.cells.get(cell).copied()
    }

    pub fn cell_of(&self, offer: usize) -> Option<usize> {
        self.cells.iter().position(|&shown| shown == offer)
    }

    pub fn groups_colours(&self) -> bool {
        matches!(self.arrangement, Arrangement::Colours(_))
    }

    pub fn palette(&self, offer: Option<usize>) -> Option<Palette> {
        let Arrangement::Colours(groups) = &self.arrangement else { return None };
        let found = groups.iter().find_map(|group| Some((group, group.variants.iter().find(|v| Some(v.offer) == offer)?)));
        Some(found.map_or(Palette { colours: Vec::new(), chosen: 0 }, |(group, variant)| Palette {
            colours: group.colours(),
            chosen: variant.index.saturating_sub(1),
        }))
    }

    pub fn pick_colour(&mut self, offer: usize, colour: usize) -> Option<usize> {
        let cell = self.cell_of(offer)?;
        let Arrangement::Colours(groups) = &self.arrangement else { return None };
        let group = groups.iter().find(|group| group.variants.iter().any(|v| v.offer == offer))?;
        let picked = group.variants.iter().find(|v| v.index == colour + 1)?.offer;
        self.cells[cell] = picked;
        Some(picked)
    }

    pub fn open_surface(&self) -> Option<usize> {
        match &self.arrangement {
            Arrangement::Surfaces(groups) => Some(groups.open),
            Arrangement::Plain | Arrangement::Colours(_) => None,
        }
    }

    pub fn show_surface(&mut self, group: usize) -> Option<usize> {
        let Arrangement::Surfaces(groups) = &mut self.arrangement else { return None };
        groups.open = group;
        self.cells.clone_from(groups.offers.get(group)?);
        self.surface_pick(group)
    }

    pub fn remember_surface(&mut self, offer: usize) {
        let Some(cell) = self.cell_of(offer) else { return };
        if let Arrangement::Surfaces(groups) = &mut self.arrangement {
            groups.picks[groups.open] = cell;
        }
    }

    fn surface_pick(&self, group: usize) -> Option<usize> {
        let Arrangement::Surfaces(groups) = &self.arrangement else { return None };
        groups.offers.get(group)?.get(groups.picks[group]).copied()
    }

    pub fn surface_picks(&self) -> Option<[usize; SURFACES.len()]> {
        let [wall, floor, landscape] = std::array::from_fn(|group| self.surface_pick(group));
        Some([wall?, floor?, landscape?])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use assets::gamedata::{Furnidata, Variables};
    use proto::messages::CatalogProduct;

    fn gamedata() -> Gamedata {
        let furnidata = Furnidata::parse(
            br##"{"roomitemtypes":{"furnitype":[
                {"id":1,"classname":"sofa*1","partcolors":{"color":["#FFFFFF","#AA0000"]}},
                {"id":2,"classname":"sofa*2","partcolors":{"color":["#00BB00","#FFFFFF"]}},
                {"id":3,"classname":"lamp"},
                {"id":4,"classname":"bc_rug*1","partcolors":{"color":["#123456"]}},
                {"id":5,"classname":"bc_rug*2","partcolors":{"color":["#FFFFFF"]}}]},
                "wallitemtypes":{"furnitype":[{"id":11,"classname":"wallpaper"},{"id":12,"classname":"floor"},{"id":13,"classname":"landscape"}]}}"##,
        )
        .unwrap();
        Gamedata {
            variables: Variables::default(),
            texts: Variables::default(),
            furnidata,
            resources: Default::default(),
            pets: Default::default(),
        }
    }

    fn offers(products: &[(&str, i32)]) -> Vec<CatalogOffer> {
        products
            .iter()
            .map(|&(kind, class_id)| CatalogOffer {
                id: class_id,
                localization: String::new(),
                rent: false,
                credits: 1,
                points: 0,
                points_type: 0,
                silver: 0,
                giftable: false,
                products: vec![CatalogProduct { kind: kind.into(), class_id, extra: String::new(), count: 1, limited: None }],
                club_level: 0,
                bundle_allowed: false,
                preview_image: String::new(),
            })
            .collect()
    }

    #[test]
    fn colour_variants_share_one_cell() {
        let offers = offers(&[("s", 1), ("s", 2), ("s", 3), ("s", 4), ("s", 5)]);
        let mut shelf = Shelf::new(COLOUR_GROUPS, &offers, &gamedata());
        assert_eq!(shelf.cells(), [0, 2, 4]);
        assert_eq!(shelf.palette(Some(0)), Some(Palette { colours: vec![0xAA0000, 0x00BB00], chosen: 0 }));
        assert_eq!(shelf.palette(Some(2)), Some(Palette { colours: Vec::new(), chosen: 0 }));
        assert_eq!(shelf.pick_colour(0, 1), Some(1));
        assert_eq!(shelf.pick_colour(1, 7), None);
        assert_eq!((shelf.cells(), shelf.cell_of(1)), ([1, 2, 4].as_slice(), Some(0)));
        assert_eq!(Shelf::new("default_3x3", &offers, &gamedata()).cells(), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn surfaces_are_split_by_kind_and_remember_their_pick() {
        let offers = offers(&[("i", 12), ("i", 11), ("i", 11), ("s", 1), ("i", 13)]);
        let mut shelf = Shelf::new(SPACES, &offers, &gamedata());
        assert_eq!((shelf.cells(), shelf.open_surface()), ([1, 2].as_slice(), Some(0)));
        shelf.remember_surface(2);
        assert_eq!(shelf.surface_picks(), Some([2, 0, 4]));
        assert_eq!((shelf.show_surface(1), shelf.cells()), (Some(0), [0].as_slice()));
        assert_eq!(shelf.show_surface(0), Some(2));
        assert_eq!(Shelf::new(SPACES, &offers[..2], &gamedata()).surface_picks(), None);
    }
}
