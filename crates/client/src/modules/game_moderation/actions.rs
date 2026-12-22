use crate::engine::browser;
use crate::host::{Alert, AlertKind, Ctx, Event};

const TITLE: &str = "Alert";
pub const NO_MESSAGE: &str = "You must input a message to the user";

pub fn alert(ctx: &mut Ctx, title: &str, summary: &str) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: summary.into() }));
}

pub fn warn(ctx: &mut Ctx, summary: &str) {
    alert(ctx, TITLE, summary);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffPage {
    UserInfo,
    ModeratorLog,
    Identity,
    Room,
}

impl StaffPage {
    fn variable(self) -> &'static str {
        match self {
            Self::UserInfo => "habboinfotool.url",
            Self::ModeratorLog => "moderatoractionlog.url",
            Self::Identity => "identityinformationtool.url",
            Self::Room => "roomadmin.url",
        }
    }
}

pub fn open_url(url: &str) {
    if url.starts_with("http") {
        browser::open(url);
    }
}

pub fn open_staff_page(ctx: &Ctx, page: StaffPage, subject: &str) {
    let base = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(page.variable())).unwrap_or_default();
    open_url(&format!("{base}{subject}"));
}

pub fn go_to_room(ctx: &mut Ctx, room_id: i32) {
    ctx.send("GetGuestRoom", |w| {
        w.int(room_id).int(0).int(1);
    });
}
