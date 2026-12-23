#![forbid(unsafe_code)]

pub mod ctx;
pub mod manager;
pub mod module;

pub use ctx::{Bus, Ctx, Mark, Outbox, Request};
pub use manager::{Cost, FRAME_HEADER, ModuleError, Modules};
pub use module::{Host, Manifest, Module, ModuleDef, View};

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::*;
    use proto::wire::Reader;

    #[derive(Default)]
    struct State {
        log: Vec<String>,
        users: Option<u32>,
        shows_only: Option<&'static str>,
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Event {
        Users(u32),
    }

    struct App;
    impl Host for App {
        type State = State;
        type Event = Event;
        type Output = Vec<&'static str>;

        fn shows(state: &State, module: &Manifest) -> bool {
            state.shows_only.is_none_or(|name| name == module.name)
        }

        fn hears(state: &State, module: &Manifest, _: &Event) -> bool {
            Self::shows(state, module)
        }
    }

    #[derive(Default)]
    struct Base;
    impl ModuleDef<App> for Base {
        const MANIFEST: Manifest = Manifest::new("base").autoload(1).fixed().layer(5);
    }
    impl Module<App> for Base {
        fn draw(&mut self, _: &mut Ctx<App>, out: &mut Vec<&'static str>) {
            out.push("base");
        }
    }

    #[derive(Default)]
    struct Room;
    impl ModuleDef<App> for Room {
        const MANIFEST: Manifest = Manifest::new("room").deps(&["base"]).later(&["chat"]).packets(&["Users"]).layer(1);
    }
    impl Module<App> for Room {
        fn load(&mut self, ctx: &mut Ctx<App>) {
            ctx.state.users = Some(0);
        }
        fn unload(&mut self, ctx: &mut Ctx<App>) {
            ctx.state.users = None;
        }
        fn packet(&mut self, ctx: &mut Ctx<App>, _: &str, msg: &mut Reader) {
            let n = msg.int().unwrap() as u32;
            *ctx.state.users.as_mut().unwrap() += n;
            ctx.emit(Event::Users(n));
        }
        fn draw(&mut self, _: &mut Ctx<App>, out: &mut Vec<&'static str>) {
            out.push("room");
        }
    }

    #[derive(Default)]
    struct Chat;
    impl ModuleDef<App> for Chat {
        const MANIFEST: Manifest = Manifest::new("chat").deps(&["room"]);
    }
    impl Module<App> for Chat {
        fn event(&mut self, ctx: &mut Ctx<App>, event: &Event) {
            match event {
                Event::Users(n) => {
                    ctx.state.log.push(format!("users {n}"));
                    ctx.send("Chat", |w| {
                        w.str("hi").int(0).int(0);
                    });
                }
            }
        }
    }

    #[derive(Default)]
    struct Guard;
    impl ModuleDef<App> for Guard {
        const MANIFEST: Manifest = Manifest::new("guard").guards();
    }
    impl Module<App> for Guard {
        fn load(&mut self, ctx: &mut Ctx<App>) {
            ctx.bus.guarded = true;
        }
        fn admits_event(&mut self, _: &mut Ctx<App>, event: &mut Event) -> bool {
            let Event::Users(n) = event;
            *n *= 10;
            *n < 100
        }
        fn admits_packet(&mut self, _: &mut Ctx<App>, name: &str, body: &mut Cow<[u8]>) -> bool {
            if body.as_ref() == 7i32.to_be_bytes() {
                *body = Cow::Owned(8i32.to_be_bytes().to_vec());
            }
            name == "Users" && body.as_ref() != 9i32.to_be_bytes()
        }
        fn admits_message(&mut self, ctx: &mut Ctx<App>, name: &'static str, body: &mut Cow<[u8]>) -> bool {
            if name == "Walk" {
                *body = Cow::Owned(vec![1, 2, 3]);
                ctx.send("Extra", |_| {});
            }
            name != "Shout"
        }
    }

    #[test]
    fn a_guard_changes_or_stops_what_goes_through() {
        let (mut modules, mut state) = (Modules::<App>::new(), State::default());
        modules.register::<Base>().register::<Room>().register::<Chat>().register::<Guard>();
        modules.load(&mut state, "chat").unwrap();
        modules.load(&mut state, "guard").unwrap();
        modules.packet(&mut state, "Users", &7i32.to_be_bytes());
        modules.packet(&mut state, "Users", &9i32.to_be_bytes());
        modules.emit(&mut state, Event::Users(30));
        assert_eq!((state.users, state.log.as_slice()), (Some(8), &["users 80".to_owned()][..]));
        modules.bus.outbox = Outbox::default();
        for name in ["Shout", "Walk", "Chat"] {
            modules.bus.outbox.send(name, |w| {
                w.int(5);
            });
        }
        let mut sent = Vec::new();
        modules.flush(&mut state, |name, frame| sent.push((name, frame[FRAME_HEADER..].to_vec())));
        assert_eq!(sent, [("Walk", vec![1, 2, 3]), ("Chat", vec![0, 0, 0, 5]), ("Extra", vec![])]);
        modules.bus.guarded = false;
        modules.emit(&mut state, Event::Users(30));
        assert_eq!(state.log.last().map(String::as_str), Some("users 30"));
    }

    #[test]
    fn what_came_after_a_mark_can_be_taken_back() {
        let mut bus = crate::ctx::Bus::<App>::default();
        bus.outbox.send("Walk", |w| {
            w.int(1);
        });
        let mark = bus.mark();
        bus.emit(Event::Users(3));
        bus.outbox.send("Shout", |w| {
            w.int(2);
        });
        assert_eq!((bus.messages_since(mark), bus.events_since(mark).len()), (1, 1));
        bus.rewind(mark);
        bus.rewind(mark);
        assert_eq!((bus.messages_since(mark), bus.events_since(mark).len()), (0, 0));
        let mut sent = Vec::new();
        bus.outbox.drain(|name, frame| sent.push((name, frame[FRAME_HEADER..].to_vec())));
        assert_eq!(sent, [("Walk", vec![0, 0, 0, 1])]);
    }

    #[derive(Default)]
    struct Loop;
    impl ModuleDef<App> for Loop {
        const MANIFEST: Manifest = Manifest::new("loop").deps(&["loop2"]);
    }
    impl Module<App> for Loop {}

    #[derive(Default)]
    struct Loop2;
    impl ModuleDef<App> for Loop2 {
        const MANIFEST: Manifest = Manifest::new("loop2").deps(&["loop"]);
    }
    impl Module<App> for Loop2 {}

    #[test]
    fn the_host_decides_which_modules_draw_and_hear() {
        let (mut modules, mut state) = (Modules::<App>::new(), State::default());
        modules.register::<Base>().register::<Room>().register::<Chat>();
        modules.load(&mut state, "chat").unwrap();
        state.shows_only = Some("room");
        let mut out = Vec::new();
        modules.draw(&mut state, &mut out);
        modules.emit(&mut state, Event::Users(3));
        assert_eq!((out, state.log.len()), (vec!["room"], 0));
        state.shows_only = None;
        modules.emit(&mut state, Event::Users(3));
        assert_eq!(state.log, ["users 3"]);
    }

    #[test]
    fn lifecycle() {
        let mut state = State::default();
        let mut modules = Modules::<App>::new();
        modules.register::<Base>().register::<Room>().register::<Chat>().register::<Loop>().register::<Loop2>();
        modules.autoload(&mut state);
        assert!(modules.is_loaded("base") && !modules.is_loaded("room"));

        modules.load(&mut state, "room").unwrap();
        assert!(modules.is_loaded("chat"));

        modules.packet(&mut state, "Users", &3i32.to_be_bytes());
        assert_eq!(state.users, Some(3));
        assert_eq!(state.log, vec!["users 3"]);
        let mut sent = Vec::new();
        modules.bus.outbox.drain(|name, frame| sent.push((name, frame.len())));
        assert_eq!(sent, vec![("Chat", 4 + 2 + 4 + 4 + 4)]);

        let mut out = Vec::new();
        modules.draw(&mut state, &mut out);
        assert_eq!(out, vec!["room", "base"], "draw order follows layers");

        assert!(matches!(modules.unload(&mut state, "room"), Err(ModuleError::Needed(..))));
        modules.unload(&mut state, "chat").unwrap();
        modules.reload(&mut state, "room").unwrap();
        assert_eq!(state.users, Some(0), "fresh state after reload");
        modules.unload(&mut state, "chat").unwrap();
        modules.unload(&mut state, "room").unwrap();
        assert_eq!(state.users, None);

        assert_eq!(modules.reload(&mut state, "base"), Err(ModuleError::NotReloadable("base".into())));
        assert_eq!(modules.load(&mut state, "loop"), Err(ModuleError::Cycle("loop".into())));

        modules.configure("chat = off # not today");
        assert_eq!(modules.load(&mut state, "chat"), Err(ModuleError::Disabled("chat".into())));
        modules.unload_all(&mut state);
        assert!(!modules.is_loaded("base"));
    }
}
