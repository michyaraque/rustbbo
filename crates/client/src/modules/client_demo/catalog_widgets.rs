use proto::messages::{GroupEntry, PetNameStatus, SellablePetPalette, SellablePetPalettes};
use proto::wire::Reader;

use super::room::Sink;

const HANDLED: [&str; 3] = ["GetGuildMemberships", "GetSellablePetPalettes", "ApproveName"];
const PALETTES: i32 = 8;
const MAX_NAME: usize = 15;
const GROUPS: [(i32, &str, &str, &str, &str, bool, bool); 3] = [
    (7, "Pixel Builders", "b01014s01024", "FFD601", "E8E8E8", true, false),
    (8, "Night Owls", "b05114s02031", "1F8BD8", "242424", false, true),
    (9, "Garden Friends", "b03044s05017", "58A800", "FFFFFF", false, false),
];
const ME: i32 = 1;

pub fn handles(name: &str) -> bool {
    HANDLED.contains(&name)
}

pub fn handle(out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
    match name {
        "GetSellablePetPalettes" => send_palettes(out, r.string().unwrap_or_default()),
        "ApproveName" => approve(out, &r.string().unwrap_or_default()),
        _ => send_groups(out),
    }
}

fn send_palettes(out: &mut impl Sink, product_code: String) -> Result<(), String> {
    let type_id = product_code.trim_start_matches(|letter: char| !letter.is_whitespace()).trim_start_matches(" pet").parse().unwrap_or(0);
    let palette = |palette_id: i32| SellablePetPalette { type_id, breed_id: palette_id, palette_id, sellable: true, rare: false };
    let answer = SellablePetPalettes { product_code, palettes: (1..=PALETTES).map(palette).collect() };
    out.send("SellablePetPalettes", |w| answer.write(w))
}

fn approve(out: &mut impl Sink, name: &str) -> Result<(), String> {
    let status = if name.chars().count() > MAX_NAME { PetNameStatus::TooLong } else { PetNameStatus::Accepted };
    out.send("ApproveName", |w| {
        w.int(status.code()).str(&MAX_NAME.to_string());
    })
}

fn send_groups(out: &mut impl Sink) -> Result<(), String> {
    out.send("GuildMemberships", |w| {
        w.int(GROUPS.len() as i32);
        for (group_id, name, badge, primary, secondary, favourite, has_forum) in GROUPS {
            let group = GroupEntry {
                group_id,
                name: name.into(),
                badge_code: badge.into(),
                primary_color: primary.into(),
                secondary_color: secondary.into(),
                favourite,
                owner_id: if favourite { ME } else { 0 },
                has_forum,
            };
            group.write(w);
        }
    })
}
