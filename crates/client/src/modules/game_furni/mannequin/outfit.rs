use avatar::figure::FigureEntry;
use avatar::kind::PartKind;

use crate::imaging::figure_container::{CHEST, CHEST_ACCESSORY, COAT_CHEST, LEGS, SHOES, WAIST_ACCESSORY};
use crate::imaging::mannequin_image::mannequin_head;

pub const CLOTHING: [PartKind; 6] = [CHEST_ACCESSORY, COAT_CHEST, CHEST, LEGS, SHOES, WAIST_ACCESSORY];

fn wear(figure: &mut Vec<FigureEntry>, part: FigureEntry) {
    figure.retain(|entry| entry.kind != part.kind);
    figure.push(part);
}

pub fn on_mannequin(mut figure: Vec<FigureEntry>) -> Vec<FigureEntry> {
    figure.retain(|entry| CLOTHING.contains(&entry.kind));
    figure.push(mannequin_head());
    figure
}

pub fn on_user(mut own: Vec<FigureEntry>, outfit: Vec<FigureEntry>) -> Vec<FigureEntry> {
    own.retain(|entry| !CLOTHING.contains(&entry.kind));
    for part in outfit {
        wear(&mut own, part);
    }
    own
}

#[cfg(test)]
mod tests {
    use avatar::figure::parse_figure;

    use super::*;

    fn sets(figure: &[FigureEntry]) -> Vec<String> {
        figure.iter().map(|entry| format!("{}-{}", entry.kind, entry.set)).collect()
    }

    #[test]
    fn mannequins_only_wear_clothes_and_their_own_head() {
        let figure = on_mannequin(parse_figure("hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.ha-1002-70"));
        assert_eq!(sets(&figure), ["ch-3030", "lg-275", "hd-99999"]);
    }

    #[test]
    fn users_change_every_clothing_part_and_keep_the_rest() {
        let own = parse_figure("hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62");
        assert_eq!(sets(&on_user(own, parse_figure("ch-215-66.lg-270-79"))), ["hr-115", "hd-195", "ch-215", "lg-270"]);
    }
}
