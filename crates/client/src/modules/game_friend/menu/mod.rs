use framework::{Manifest, Module, ModuleDef};
use ui::skin::Rect;
use ui::window::Window;

use crate::additions::{AdditionUse, FriendMenu, MenuAdditions, MenuOwner, menu_label};
use crate::host::{Client, Ctx, Event, Frame};
use crate::widgets::context_menu::buttons::{self, BUTTONS, MINIMIZE};
use crate::windows::{WindowPainter, autosize};

const NAME: &str = "game_friend_menu";
const TITLE: &str = "furni_name";
const USE: &str = "use";
const BORDER: &str = "border";

/// The menu of a friend, over the friend list and the friend bar. It only opens when something was added to it.
#[derive(Default)]
pub struct FriendMenus {
    asked: Option<FriendMenu>,
    open: Option<Window>,
}

impl ModuleDef<Client> for FriendMenus {
    const MANIFEST: Manifest = Manifest::new(NAME).describe("Menu of a friend with what was added to it").autoload(37).layer(118);
}

/// Under what was clicked, or over it when there is no room, and always inside the screen.
fn place(beside: Rect, (width, height): (i32, i32), (screen_width, screen_height): (i32, i32)) -> (i32, i32) {
    let below = beside.y + beside.h;
    let y = if below + height <= screen_height { below } else { beside.y - height };
    (beside.x.min(screen_width - width).max(0), y.max(0))
}

/// It is never minimized, so it does not keep the room of that button.
fn cut_minimize(window: &mut Window) {
    let height = window.root.find(MINIMIZE).map_or(0, |minimize| minimize.rect.h);
    window.root.rect.h -= height;
    if let Some(border) = window.node_mut(BORDER) {
        border.rect.h -= height;
    }
}

impl FriendMenus {
    fn show(&mut self, ctx: &mut Ctx, id: i32) {
        self.open = None;
        let Some(asked) = self.asked.take_if(|asked| asked.friend == id) else { return };
        let owner = MenuOwner::Friend(id);
        let (Some(boot), Some(friend)) = (ctx.state.boot.clone(), ctx.state.friends.get(&id)) else { return };
        if ctx.state.additions.friend_menu.labels(owner).is_empty() {
            return;
        }
        let (ui, name) = (&boot.content.ui, friend.name.clone());
        let mut window = Window::new(ui.usable_menu.root.clone());
        window.caption(TITLE, menu_label(ui, &mut ctx.state.text, name));
        window.show(USE, false);
        window.show(MINIMIZE, false);
        if let Some(list) = window.node_mut(BUTTONS) {
            ctx.state.additions.friend_menu.write(owner, list);
        }
        window.arrange();
        autosize(&mut window, ui, &mut ctx.state.text);
        cut_minimize(&mut window);
        buttons::paint_items(&mut window, BUTTONS);
        let bounds = window.root.rect;
        let (x, y) = place(asked.beside, (bounds.w, bounds.h), ctx.state.screen.size());
        window.origin = (x - bounds.x, y - bounds.y);
        ctx.state.ui.activate(window.id());
        self.open = Some(window);
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(window) = self.open.as_ref().filter(|window| window.accepts(&ctx.state.ui, x, y)) else { return };
        let path = window.hit(x, y).unwrap_or_default();
        if let Some(entry) = buttons::clicked_button(&path).and_then(MenuAdditions::entry) {
            self.open = None;
            ctx.emit(Event::Addition(AdditionUse::FriendEntry(entry)));
        }
    }
}

impl Module<Client> for FriendMenus {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Addition(AdditionUse::FriendMenuAsked(asked)) => (self.asked, self.open) = (Some(asked), None),
            Event::Addition(AdditionUse::MenuChanged(MenuOwner::Friend(id))) => self.show(ctx, id),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Press { x, y } => {
                self.open.take_if(|window| !window.contains(x as i32, y as i32));
            }
            Event::Hover { x, y } => {
                if let Some(window) = &mut self.open {
                    window.hover(x as i32, y as i32, false);
                    buttons::paint_items(window, BUTTONS);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(window) = &mut self.open else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_stays_inside_the_screen() {
        let screen = (800, 600);
        assert_eq!(place(Rect::new(100, 90, 0, 0), (110, 60), screen), (100, 90));
        assert_eq!(place(Rect::new(760, 500, 127, 100), (110, 60), screen), (690, 440));
        assert_eq!(place(Rect::new(5, 30, 10, 580), (110, 60), screen), (5, 0));
    }
}
