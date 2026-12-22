mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::FlatAccess;
use proto::wire::Reader;
use ui::window::{Context, Window};

use crate::content::UiContent;
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const NAME: &str = "game_room_doorbell";
const MAX_USERS: usize = 50;
const ENTRY_PREFIX: &str = "doorbell_entry_";
const EVEN_ROW_COLOR: u32 = 0xFFFFFF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Accept(String),
    Deny(String),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Ringing {
    pub users: Vec<String>,
}

impl Ringing {
    pub fn add(&mut self, user: &str) -> Option<Answer> {
        if self.users.iter().any(|u| u == user) {
            return None;
        }
        if self.users.len() >= MAX_USERS {
            return Some(Answer::Deny(user.to_string()));
        }
        self.users.push(user.to_string());
        None
    }

    pub fn remove(&mut self, user: &str) -> bool {
        let before = self.users.len();
        self.users.retain(|u| u != user);
        before != self.users.len()
    }

    pub fn deny_all(&mut self) -> Vec<Answer> {
        std::mem::take(&mut self.users).into_iter().map(Answer::Deny).collect()
    }
}

#[derive(Default)]
pub struct RoomDoorbell {
    ringing: Ringing,
    window: Option<Window>,
    drag: Option<(i32, i32)>,
}

impl ModuleDef<Client> for RoomDoorbell {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Doorbell list of users waiting to enter the room")
        .deps(&["game_room"])
        .autoload(40)
        .layer(89)
        .packets(&["Doorbell", "FlatAccessible", "FlatAccessDenied"]);
}

impl RoomDoorbell {
    fn refresh(&mut self, ctx: &mut Ctx) {
        if self.ringing.users.is_empty() {
            self.window = None;
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui: &UiContent = &boot.content.ui;
        let window = self.window.get_or_insert_with(|| Window::new(ui.doorbell.owner.root.clone()).in_context(Context::Widgets));
        let entries: Vec<_> = self
            .ringing
            .users
            .iter()
            .enumerate()
            .map(|(i, user)| {
                let mut entry = ui.doorbell.entry.root.clone();
                entry.name = format!("{ENTRY_PREFIX}{i}").into();
                if let Some(n) = entry.find_mut("user_name") {
                    n.caption = user.clone();
                }
                if i % 2 == 0 {
                    entry.background = true;
                    entry.color = Some(EVEN_ROW_COLOR);
                }
                entry
            })
            .collect();
        if let Some(list) = window.root.find_mut("user_list") {
            list.children = entries;
        }
        crate::windows::autosize(window, ui, &mut ctx.state.text);
        window.arrange();
    }

    fn answer(ctx: &mut Ctx, answer: &Answer) {
        let (user, accept) = match answer {
            Answer::Accept(u) => (u, true),
            Answer::Deny(u) => (u, false),
        };
        ctx.send("LetUserIn", |w| {
            w.str(user).bool(accept);
        });
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(window) = self.window.as_ref() else { return };
        if !window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        let path = window.hit(x, y).unwrap_or_default();
        if path.iter().any(|p| p == "header_button_close") {
            for a in self.ringing.deny_all() {
                Self::answer(ctx, &a);
            }
            self.refresh(ctx);
            return;
        }
        let Some(user) = path.iter().find_map(|p| p.strip_prefix(ENTRY_PREFIX)?.parse::<usize>().ok()).and_then(|i| self.ringing.users.get(i).cloned()) else {
            return;
        };
        let answer = if path.iter().any(|p| p == "accept") {
            Answer::Accept(user)
        } else if path.iter().any(|p| p == "deny") {
            Answer::Deny(user)
        } else {
            return;
        };
        Self::answer(ctx, &answer);
        let (Answer::Accept(u) | Answer::Deny(u)) = &answer;
        self.ringing.remove(u);
        self.refresh(ctx);
    }
}

impl Module<Client> for RoomDoorbell {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let user = match name {
            "Doorbell" => r.string().ok(),
            "FlatAccessible" => FlatAccess::parse_accessible(r).ok().map(|a| a.user_name),
            "FlatAccessDenied" => FlatAccess::parse_denied(r).ok().map(|a| a.user_name),
            _ => None,
        };
        let Some(user) = user.filter(|u| !u.is_empty()) else { return };
        if ctx.state.room.is_none() {
            return;
        }
        if name == "Doorbell" {
            if let Some(answer) = self.ringing.add(&user) {
                Self::answer(ctx, &answer);
            }
        } else {
            self.ringing.remove(&user);
        }
        self.refresh(ctx);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Press { x, y } => {
                let (px, py) = (x as i32, y as i32);
                if let Some(w) = self.window.as_ref()
                    && w.accepts(&ctx.state.ui, px, py)
                    && w.drag_handle(px, py)
                {
                    self.drag = Some((px - w.origin.0, py - w.origin.1));
                }
            }
            Event::Release { .. } => self.drag = None,
            Event::Hover { x, y } => {
                if let Some(w) = self.window.as_mut() {
                    let (px, py) = (x as i32, y as i32);
                    if let Some((dx, dy)) = self.drag {
                        w.origin = (px - dx, py - dy);
                    }
                    w.hover(px, py, false);
                }
            }
            Event::RoomLeft | Event::RoomSessionStarted { .. } => {
                self.ringing = Ringing::default();
                self.window = None;
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        if let (Some(w), Some(boot)) = (self.window.as_mut(), state.boot.as_ref()) {
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(w, &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_keeps_fifty_users_and_denies_the_rest() {
        let mut r = Ringing::default();
        for i in 0..MAX_USERS {
            assert_eq!(r.add(&format!("u{i}")), None);
        }
        assert_eq!(r.add("u1"), None);
        assert_eq!(r.add("late"), Some(Answer::Deny("late".into())));
        assert!(r.remove("u3") && !r.remove("u3"));
        assert_eq!(r.deny_all().len(), MAX_USERS - 1);
        assert!(r.users.is_empty());
    }

    #[test]
    fn nobody_keeps_ringing_after_going_straight_to_another_room() {
        let mut engine = crate::engine::Engine::new(crate::host::Settings::default(), |_| {});
        let mut bus = framework::Bus::default();
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut bus, module: "game_room_doorbell" };
        for event in [Event::RoomLeft, Event::RoomSessionStarted { room_id: 4 }] {
            let mut doorbell = RoomDoorbell { ringing: Ringing { users: vec!["Tester".into()] }, ..RoomDoorbell::default() };
            doorbell.event(&mut ctx, &event);
            assert!(doorbell.ringing.users.is_empty(), "{event:?}");
        }
    }
}
