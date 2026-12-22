#![forbid(unsafe_code)]

pub mod ctx;
pub mod manager;
pub mod module;

pub use ctx::{Bus, Ctx, Outbox, Request};
pub use manager::{Cost, ModuleError, Modules};
pub use module::{Host, Manifest, Module, ModuleDef, View};

#[cfg(test)]
mod tests {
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
