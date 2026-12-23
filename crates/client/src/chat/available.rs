use crate::content::StyleFlags;
use crate::host::State;

const NFT_RANGE: std::ops::RangeInclusive<i32> = 1000..=9999;
const STATIC_LIMIT: i32 = 1000;
const STYLES_DISABLED: &str = "disabled.custom.chat.styles";

struct Viewer<'a> {
    employee: bool,
    ambassador: bool,
    club: bool,
    nft: &'a [i32],
    purchasable: &'a [i32],
    disabled: &'a [i32],
}

fn selectable(styles: impl Iterator<Item = (i32, StyleFlags)>, viewer: &Viewer) -> Vec<i32> {
    let mut out = Vec::new();
    for (id, flags) in styles.filter(|(_, f)| !f.system) {
        if NFT_RANGE.contains(&id) {
            if viewer.nft.contains(&id) {
                out.push(id);
            }
            continue;
        }
        if id < STATIC_LIMIT && !flags.purchasable {
            if flags.staff_overrideable && viewer.employee {
                out.push(id);
                continue;
            }
            if flags.ambassador_only && (viewer.employee || viewer.ambassador) {
                out.push(id);
                continue;
            }
            if viewer.disabled.contains(&id) {
                continue;
            }
            if flags.hc_only && viewer.club {
                out.push(id);
                continue;
            }
            if !flags.hc_only && !flags.ambassador_only {
                out.push(id);
                continue;
            }
        }
        if viewer.purchasable.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// The bubble styles the player can speak with.
pub fn own_styles(state: &State) -> Vec<i32> {
    let Some(boot) = state.boot.as_ref() else { return Vec::new() };
    let me = state.me.as_ref();
    let disabled: Vec<i32> =
        boot.gamedata.variables.get(STYLES_DISABLED).unwrap_or_default().split(',').filter_map(|s| s.trim().parse().ok()).collect();
    let viewer = Viewer {
        employee: me.is_some_and(|m| m.is_employee()),
        ambassador: me.is_some_and(|m| m.ambassador),
        club: me.is_some_and(|m| m.has_club()),
        nft: &state.chat_style.nft,
        purchasable: &state.chat_style.purchasable,
        disabled: &disabled,
    };
    selectable(boot.content.chat.styles(), &viewer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags(system: bool, hc_only: bool, staff: bool, ambassador: bool, purchasable: bool) -> StyleFlags {
        StyleFlags { system, purchasable, hc_only, staff_overrideable: staff, ambassador_only: ambassador }
    }

    #[test]
    fn offered_styles_follow_the_reference_rules() {
        let styles = vec![
            (0, flags(false, false, true, false, false)),
            (1, flags(true, false, false, false, false)),
            (9, flags(false, true, true, false, false)),
            (10, flags(false, false, false, true, false)),
            (11, flags(false, false, false, false, false)),
            (1500, flags(false, false, false, false, false)),
            (20000, flags(false, false, false, false, false)),
        ];
        let viewer = Viewer { employee: false, ambassador: false, club: false, nft: &[1500], purchasable: &[20000], disabled: &[11] };
        assert_eq!(selectable(styles.clone().into_iter(), &viewer), vec![0, 1500, 20000]);
        let club = Viewer { club: true, disabled: &[], ..viewer };
        assert_eq!(selectable(styles.into_iter(), &club), vec![0, 9, 11, 1500, 20000]);
    }
}
