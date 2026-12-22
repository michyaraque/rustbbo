use proto::crypto::{OsRandom, Random};

use super::locale::Locale;
use crate::host::Ctx;

fn pick(ids: &str, random: u32) -> Option<i32> {
    let ids: Vec<&str> = ids.split(',').collect();
    ids[random as usize % ids.len()].trim().parse().ok()
}

pub fn visit_any(ctx: &mut Ctx) {
    let Some(boot) = ctx.state.boot.as_ref() else { return };
    let locale = Locale::new(&boot.gamedata);
    let mut random = [0; 4];
    OsRandom.fill(&mut random);
    let ids = locale.get(&format!("quests.{}.roomids", locale.seasonal_prefix()), "");
    let Some(room) = pick(&ids, u32::from_le_bytes(random)) else { return };
    ctx.send("GetGuestRoom", |w| {
        w.int(room).int(0).int(1);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_of_the_listed_rooms_is_picked() {
        assert_eq!([0, 1, 2, 3].map(|random| pick("11, 22,33", random)), [Some(11), Some(22), Some(33), Some(11)]);
        assert_eq!(pick("", 5), None);
    }
}
