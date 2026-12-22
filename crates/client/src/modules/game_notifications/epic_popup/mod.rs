mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;
use ui::window::Window;

use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;
use crate::windows::dialog::Dialog;

const VIEW: &str = "epic_popup_frame";
const PICTURE: &str = "content_static_bitmap";
const CLOSE: &str = "close_button";
const TITLE_CLOSE: &str = "header_button_close";
const ASSET: &str = "asset_uri";

struct Popup {
    dialog: Dialog,
    waiting_for: Option<String>,
}

#[derive(Default)]
pub struct EpicPopup {
    shown: Option<Popup>,
}

impl ModuleDef<Client> for EpicPopup {
    const MANIFEST: Manifest = Manifest::new("game_notifications_epic_popup")
        .views(views::VIEWS)
        .describe("Picture the server opens in a window of its own")
        .autoload(44)
        .packets(&["EpicPopup"])
        .layer(151);
}

fn fit(window: &mut Window, (width, height): (i32, i32)) {
    let Some(picture) = window.node_mut(PICTURE) else { return };
    let (width, height) = (picture.rect.w.max(width), picture.rect.h.max(height));
    let (wider, taller) = (width - picture.rect.w, height - picture.rect.h);
    let (old_width, old_height) = (window.root.rect.w, window.root.rect.h);
    window.root.resize(old_width + wider, old_height + taller);
    if let Some(picture) = window.node_mut(PICTURE) {
        (picture.rect.w, picture.rect.h) = (width, height);
    }
    window.arrange();
}

impl Module<Client> for EpicPopup {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let image = match r.string() {
            Ok(image) => image,
            Err(error) => return log::warn!("{name}: {error}"),
        };
        let Some(mut root) = ctx.state.instantiate(VIEW) else { return };
        if let Some(picture) = root.find_mut(PICTURE) {
            picture.vars.insert(ASSET.into(), image.as_str().into());
        }
        self.shown = Some(Popup { dialog: Dialog::new(Window::new(root)), waiting_for: Some(image) });
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(popup) = self.shown.as_mut() else { return };
        let path = popup.dialog.handle(&ctx.state.ui, event);
        if path.is_some_and(|path| path.iter().any(|name| name == CLOSE || name == TITLE_CLOSE)) {
            self.shown = None;
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(popup) = self.shown.as_mut() else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        popup.dialog.place(ctx);
        let state = &mut *ctx.state;
        if let Some(image) = popup.waiting_for.as_deref()
            && let Some(tex) = state.assets.image(image, || boot.content.ui.url(image))
        {
            fit(&mut popup.dialog.window, (i32::from(tex.w), i32::from(tex.h)));
            popup.dialog.window.center(state.screen.size());
            popup.waiting_for = None;
        }
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut popup.dialog.window, &mut state.ui);
    }
}
