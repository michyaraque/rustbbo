use std::collections::{BTreeMap, BTreeSet};

use crate::api::Furniture;
use crate::color::Color;
use crate::room::{Alike, Furni, FurniId};

pub(super) const ENOUGH: usize = 4;

pub(super) fn nearest(palette: &[Color], wanted: Color) -> Option<Color> {
    let parts = |color: Color| [16, 8, 0].map(|shift| (color.number() >> shift & 0xFF) as i32);
    let distance = |color: &Color| parts(*color).iter().zip(parts(wanted)).map(|(one, other)| (one - other).pow(2)).sum::<i32>();
    palette.iter().copied().min_by_key(distance)
}

fn nearest_of_each(furni: &[&Furni], wanted: Color) -> BTreeMap<String, Option<Color>> {
    let mut known = BTreeMap::new();
    for furni in furni {
        if !known.contains_key(&furni.class.code) {
            known.insert(furni.class.code.clone(), nearest(&furni.palette(), wanted));
        }
    }
    known
}

pub(super) fn keep_painted(furni: &mut Vec<Furni>, wanted: Color) {
    furni.retain(|furni| furni.color().is_some());
    let nearest = nearest_of_each(&furni.iter().collect::<Vec<_>>(), wanted);
    furni.retain(|furni| furni.color() == nearest.get(&furni.class.code).copied().flatten());
}

fn painted() -> Vec<(Furni, Color)> {
    Furniture.all().into_iter().filter_map(|furni| furni.color().map(|color| (furni, color))).collect()
}

pub(super) fn colors() -> Vec<(FurniId, Color)> {
    painted().into_iter().map(|(furni, color)| (furni.id, color)).collect()
}

pub(super) fn together(ids: &[FurniId], wanted: Color) -> Option<(Alike, Color)> {
    let (all, wished) = (painted(), ids.iter().copied().collect::<BTreeSet<_>>());
    let chosen: Vec<&Furni> = all.iter().map(|(furni, _)| furni).filter(|furni| wished.contains(&furni.id)).collect();
    let nearest: BTreeSet<Option<Color>> = nearest_of_each(&chosen, wanted).into_values().collect();
    let color = nearest.first().copied().flatten().filter(|_| nearest.len() == 1 && chosen.len() == wished.len())?;
    let (first, its_color) = all.iter().find(|(furni, _)| Some(&furni.id) == ids.first())?;
    let is_alike = |alike: Alike, (furni, color): &(Furni, Color)| match alike {
        Alike::Color => color == its_color,
        Alike::Kind => furni.class.code == first.class.code,
        Alike::KindAndColor => color == its_color && furni.class.code == first.class.code,
    };
    let are_all = |alike: &Alike| all.iter().all(|one| is_alike(*alike, one) == wished.contains(&one.0.id));
    [Alike::KindAndColor, Alike::Kind, Alike::Color].into_iter().find(are_all).map(|alike| (alike, color))
}
