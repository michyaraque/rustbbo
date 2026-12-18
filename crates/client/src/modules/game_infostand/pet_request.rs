use proto::messages::{GetPetInfo, PetSelected, UnitKind};

use crate::host::Ctx;

const PET_SELECT: &str = "petSelect.enabled";

pub fn pet_id(ctx: &Ctx, index: i32) -> Option<i32> {
    ctx.state.units.get(index).filter(|u| u.info.kind == UnitKind::Pet).map(|u| u.info.web_id)
}

pub fn selected(ctx: &mut Ctx, pet_id: i32) {
    let enabled = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(PET_SELECT)).is_some_and(|v| v == "true" || v == "1");
    if enabled {
        ctx.post(&PetSelected(pet_id));
    }
    ctx.post(&GetPetInfo(pet_id));
}
