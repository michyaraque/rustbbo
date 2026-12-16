pub mod manager;
pub mod module;
pub mod world;

pub use manager::{ModuleError, Modules};
pub use module::{Manifest, Module, ModuleDef};
pub use world::{Ctx, Outbox, World};

#[cfg(test)]
mod tests {
    use super::*;
    use oc_proto::wire::Reader;

    #[derive(Default)]
    struct Log(Vec<String>);

    #[derive(Default)]
    struct Base;
    impl ModuleDef for Base {
        const MANIFEST: Manifest = Manifest::new("base").autoload(1).fixed();
    }
    impl Module for Base {
        fn load(&mut self, ctx: &mut Ctx) {
            ctx.world.provide(Log::default());
        }
    }

    struct Counter(u32);

    #[derive(Default)]
    struct Room;
    impl ModuleDef for Room {
        const MANIFEST: Manifest = Manifest::new("room").deps(&["base"]).later(&["chat"]).packets(&["Users"]);
    }
    impl Module for Room {
        fn load(&mut self, ctx: &mut Ctx) {
            ctx.provide(Counter(0));
        }
        fn packet(&mut self, ctx: &mut Ctx, _: &str, msg: &mut Reader) {
            let n = msg.int().unwrap() as u32;
            ctx.get_mut::<Counter>().unwrap().0 += n;
            ctx.emit(n);
        }
    }

    #[derive(Default)]
    struct Chat;
    impl ModuleDef for Chat {
        const MANIFEST: Manifest = Manifest::new("chat").deps(&["room"]).packets(&["Users"]);
    }
    impl Module for Chat {
        fn event(&mut self, ctx: &mut Ctx, event: &dyn std::any::Any) {
            if let Some(n) = event.downcast_ref::<u32>() {
                ctx.get_mut::<Log>().unwrap().0.push(format!("users {n}"));
                ctx.send("Chat", |w| {
                    w.str("hi").int(0).int(0);
                });
            }
        }
    }

    #[derive(Default)]
    struct Loop;
    impl ModuleDef for Loop {
        const MANIFEST: Manifest = Manifest::new("loop").deps(&["loop2"]);
    }
    impl Module for Loop {}
    #[derive(Default)]
    struct Loop2;
    impl ModuleDef for Loop2 {
        const MANIFEST: Manifest = Manifest::new("loop2").deps(&["loop"]);
    }
    impl Module for Loop2 {}

    #[test]
    fn lifecycle() {
        let mut world = World::default();
        let mut modules = Modules::new();
        modules.register::<Base>().register::<Room>().register::<Chat>().register::<Loop>().register::<Loop2>();
        modules.autoload(&mut world);
        assert!(modules.is_loaded("base") && !modules.is_loaded("room"));

        modules.load(&mut world, "room").unwrap();
        assert!(modules.is_loaded("chat"));

        modules.packet(&mut world, "Users", &3i32.to_be_bytes());
        assert_eq!(world.get::<Counter>().unwrap().0, 3);
        assert_eq!(world.get::<Log>().unwrap().0, vec!["users 3"]);
        let mut sent = Vec::new();
        world.outbox.drain(|name, frame| sent.push((name, frame.len())));
        assert_eq!(sent, vec![("Chat", 4 + 2 + 4 + 4 + 4)]);

        assert!(matches!(modules.unload(&mut world, "room"), Err(ModuleError::Needed(..))));
        modules.unload(&mut world, "chat").unwrap();
        modules.reload(&mut world, "room").unwrap();
        assert_eq!(world.get::<Counter>().unwrap().0, 0, "fresh state after reload");
        assert!(modules.is_loaded("chat"));
        modules.unload(&mut world, "chat").unwrap();
        modules.unload(&mut world, "room").unwrap();
        assert!(world.get::<Counter>().is_none());
        assert!(world.get::<Log>().is_some(), "engine-provided service stays");

        assert_eq!(modules.reload(&mut world, "base"), Err(ModuleError::NotReloadable("base".into())));
        assert_eq!(modules.load(&mut world, "loop"), Err(ModuleError::Cycle("loop".into())));

        modules.configure("chat = off # not today");
        assert_eq!(modules.load(&mut world, "chat"), Err(ModuleError::Disabled("chat".into())));
        modules.unload_all(&mut world);
        assert!(!modules.is_loaded("base"));
    }
}
