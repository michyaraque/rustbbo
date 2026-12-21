use crate::host::{CameraOrigin, Ctx};

const CATEGORY: &str = "Stories";
const TYPE: &str = "camera";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tracked {
    Opened(CameraOrigin),
    PhotoTaken,
    EffectChosen(&'static str),
    PurchaseOpened,
}

pub fn origin_name(origin: CameraOrigin) -> &'static str {
    match origin {
        CameraOrigin::Toolbar => "toolBarCameraIcon",
        CameraOrigin::RoomTool => "roomToolsMenu",
        CameraOrigin::Chat => "chatCameraCommand",
        CameraOrigin::WallPhoto => "imageWidgetMakeOwn",
        CameraOrigin::EffectEditorCancel => "effectEditorCancel",
        CameraOrigin::PhotoPurchaseCancel => "photoPurchaseCancel",
    }
}

pub fn log(ctx: &mut Ctx, tracked: Tracked) {
    let (action, extra) = match tracked {
        Tracked::Opened(origin) => ("stories.camera.opened", origin_name(origin)),
        Tracked::PhotoTaken => ("stories.photo.taken", ""),
        Tracked::EffectChosen(name) => ("stories.photo.effect.chosen", name),
        Tracked::PurchaseOpened => ("stories.photo.purchase_dialog_opened", ""),
    };
    ctx.send("EventLog", |w| {
        w.str(CATEGORY).str(TYPE).str(action).str(extra).int(0);
    });
}
