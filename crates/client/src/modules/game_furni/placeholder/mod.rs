mod views;

use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use super::dialog::Dialog;
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;
use crate::windows::dialog::named;

const NAME: &str = "game_furni_placeholder";
const VIEW: &str = "placeholder";
const ORIGIN: (i32, i32) = (200, 300);

#[derive(Default)]
pub struct Placeholders {
    dialog: Option<Dialog>,
}

impl ModuleDef<Client> for Placeholders {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Notice of the furni whose feature does not exist yet")
        .deps(&["game_furni"])
        .layer(91);
}

impl Placeholders {
    fn show(&mut self, state: &mut State) {
        if self.dialog.is_none() {
            let Some(root) = state.instantiate(VIEW) else { return };
            let mut window = Window::new(root);
            window.origin = ORIGIN;
            self.dialog = Some(Dialog::open(window, state));
        }
        if let Some(dialog) = self.dialog.as_mut() {
            dialog.window.visible = true;
            dialog.window.origin.0 = ORIGIN.0;
        }
    }
}

impl Module<Client> for Placeholders {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::FurniWidget { widget: FurniWidget::Placeholder, .. } => return self.show(ctx.state),
            Event::RoomEntered { .. } | Event::RoomLeft => return self.dialog = None,
            _ => {}
        }
        let Some(dialog) = self.dialog.as_mut() else { return };
        if dialog.clicked(&ctx.state.ui, event).is_some_and(|path| named(&path, "header_button_close")) {
            dialog.window.visible = false;
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(dialog), Some(boot)) = (self.dialog.as_mut(), state.boot.as_ref()) else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut dialog.window, &mut state.ui);
    }
}
