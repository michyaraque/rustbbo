mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::CanCreateRoom;
use proto::wire::Reader;
use ui::window::{Context, Window};

use crate::content::localization::fill;
use crate::host::{Client, Ctx, Event, Frame};
use crate::session::club;
use crate::windows::dialog::{Dialog, named};
use crate::windows::{WindowPainter, autosize, panel};

const VIEW: &str = "nav_promo_alert";
const TITLE: &str = "navigator.createroom.error";
const LIMIT_REACHED: &str = "navigator.createroom.limitreached";
const PROMO: &str = "navigator.createroom.vippromo";

#[derive(Default)]
pub struct RoomLimit {
    alert: Option<Dialog>,
}

impl ModuleDef<Client> for RoomLimit {
    const MANIFEST: Manifest = Manifest::new("game_navigator_room_limit")
        .views(views::VIEWS)
        .describe("Whether another room may be created and the club offer when it may not")
        .deps(&["game_navigator"])
        .autoload(41)
        .layer(111)
        .packets(&["CanCreateRoom"]);
}

impl RoomLimit {
    fn refuse(&mut self, ctx: &mut Ctx, limit: i32) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        let (title, body) = (text(TITLE), fill(&text(LIMIT_REACHED), "limit", &limit.to_string()));
        if ctx.state.me.as_ref().is_some_and(|me| me.has_vip()) {
            return ctx.emit(Event::NavigatorAlert { title, text: body });
        }
        let Some(root) = ctx.state.instantiate(VIEW) else { return };
        let mut window = Window::new(root).in_context(Context::Popups);
        window.root.set_caption(&title);
        window.caption("body_text", body);
        window.caption("promo_text", text(PROMO));
        autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
        self.alert = Some(Dialog::new(window));
    }
}

impl Module<Client> for RoomLimit {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, r: &mut Reader) {
        match CanCreateRoom::parse(r) {
            Ok(answer) if answer.is_allowed() => ctx.emit(Event::StartRoomCreation),
            Ok(answer) => self.refuse(ctx, answer.room_limit),
            Err(error) => log::warn!("room limit: {error}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(path) = self.alert.as_mut().and_then(|alert| alert.handle(&ctx.state.ui, event)) else { return };
        if named(&path, "promo_container") {
            ctx.emit(club::open_center());
            self.alert = None;
        } else if named(&path, "ok") || panel::is_close(&path) {
            self.alert = None;
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(alert) = self.alert.as_mut() else { return };
        alert.place(ctx);
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut alert.window, &mut state.ui);
    }
}
