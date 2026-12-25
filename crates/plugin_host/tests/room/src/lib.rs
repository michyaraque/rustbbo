use plugins::prelude::*;

#[plugin]
struct Decorator {
    one_click: bool,
    only_me: bool,
    #[skip]
    last: Option<Furni>,
}

#[events]
impl Events for Decorator {
    fn click(&mut self, click: &mut Click) {
        let Some(furni) = click.target.furni() else { return };
        self.last = Some(furni.clone());
        if self.one_click && click.held.is_none() {
            furni.use_it();
            click.cancel();
        }
    }

    fn move_furni(&mut self, moved: &mut MoveFurni) {
        moved.direction = Direction::South;
    }

    fn walk(&mut self, step: &mut Walk) {
        if Modifier::Shift.is_held() {
            step.cancel();
        }
    }

    fn turn(&mut self, turn: &mut Turn) {
        turn.cancel();
    }

    fn room_entered(&mut self, entered: &RoomEntered) {
        Chat.notice(&format!("{} mide {}x{}", entered.room.name, entered.room.width, entered.room.length));
    }
}

#[actions]
impl Decorator {
    /// Uses the furni with a single click, or not.
    #[key(Modifier::Ctrl, Key::U)]
    fn toggle_one_click(&mut self) {
        self.one_click = !self.one_click;
    }

    /// Hides everybody but you, or shows them again.
    #[command("alone")]
    fn toggle_only_me(&mut self) {
        self.only_me = !self.only_me;
        for things in [Things::Users, Things::Bots, Things::Pets] {
            if self.only_me { things.hide() } else { things.clean() }
        }
    }

    /// Outlines every furni like the last one you clicked.
    #[command("same")]
    fn same(&mut self) {
        let Some(furni) = &self.last else { return Chat.notice("Pulsa antes un furni") };
        furni.class.outline(Color::YELLOW);
        Chat.notice(&format!("{} como {}", furni.class.in_room().len(), furni.class.name));
    }

    /// Hides a furni: the one of the menu, the one with that name or the selected one.
    #[menu(Menu::Furni, "Hide it")]
    #[command("hide")]
    fn hide(&mut self, furni: Furni) {
        furni.hide();
    }

    #[overlay]
    fn names(&mut self, over: &mut Overlay) {
        if let Some(furni) = &self.last {
            over.furni(furni).text(&furni.class.name);
        }
    }

    /// Shows a furni of the hotel that only you see.
    #[command("ghost")]
    fn ghost(&mut self, name: String) {
        let Some(class) = FurniClass::named(&name) else { return Chat.notice("No existe") };
        if let Some(tile) = Me.tile() {
            class.show_ghost(Direction::East.from(tile), Direction::East, 1);
            let ghost = class.ghost(Direction::South.from(tile)).direction(Direction::East);
            let pile = [0.0, 1.0, 2.0].map(|height| ghost.clone().height(height).opacity(60).outline(Color::GREEN).show());
            pile[1].change(&ghost.height(1.5).tint(Color::RED));
            pile[2].remove();
        }
    }

    /// Puts the lights of a disco, or takes them away.
    #[command("night")]
    fn night(&mut self) {
        Scenery.light(Color::BLUE, 90);
        Scenery.background(Color::rgb(20, 10, 60));
        Scenery.hide_walls();
        Things::Furni.opacity(60);
        Things::Users.tint(Color::PINK);
    }

    /// Everything as usual.
    #[command("day")]
    fn day(&mut self) {
        Scenery.clean_all();
    }

    /// The camera goes with a user.
    #[command("follow")]
    fn follow(&mut self, user: User) {
        Camera.set_zoom(Zoom::Double);
        user.follow();
    }
}
