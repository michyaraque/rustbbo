pub(super) fn pet_error(code: i32) -> Option<&'static str> {
    Some(match code {
        0 => "room.error.pets.forbidden_in_hotel",
        1 => "room.error.pets.forbidden_in_flat",
        2 => "room.error.max_pets",
        3 => "room.error.pets.no_free_tiles",
        4 => "room.error.pets.selected_tile_not_free",
        5 => "room.error.max_own_pets",
        _ => return None,
    })
}

pub(super) fn bot_error(code: i32) -> Option<&'static str> {
    Some(match code {
        0 => "room.error.bots.forbidden_in_hotel",
        1 => "room.error.bots.forbidden_in_flat",
        2 => "room.error.max_bots",
        3 => "room.error.bots.selected_tile_not_free",
        4 => "room.error.bots.name.not.accepted",
        _ => return None,
    })
}
