use crate::host::Ctx;

pub(super) const TRACKING_CATEGORY: &str = "Groups";
pub(super) const MANAGER_TRACKING_CATEGORY: &str = "HabboGroups";

pub(super) fn event_log(ctx: &mut Ctx, category: &str, kind: &str, action: &str) {
    ctx.send("EventLog", |w| {
        w.str(category).str(kind).str(action).str("").int(0);
    });
}
