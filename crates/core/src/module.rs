use std::borrow::Cow;

use proto::wire::Reader;

use crate::ctx::Ctx;

pub trait Host: 'static {
    type State;
    type Event;
    type Output;

    fn shows(_: &Self::State, _: &Manifest) -> bool {
        true
    }

    fn hears(_: &Self::State, _: &Manifest, _: &Self::Event) -> bool {
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub name: &'static str,
    pub html: &'static str,
}

#[macro_export]
macro_rules! views {
    ($($name:literal),* $(,)?) => {
        &[$($crate::View { name: $name, html: include_str!(concat!($name, ".html")) }),*]
    };
}

#[derive(Debug, Clone, Copy)]
pub struct Manifest {
    pub name: &'static str,
    pub description: &'static str,
    pub dependencies: &'static [&'static str],
    pub load_later: &'static [&'static str],
    pub autoload: bool,
    pub priority: i32,
    pub reloadable: bool,
    pub packets: &'static [&'static str],
    pub layer: i32,
    pub views: &'static [View],
    pub guards: bool,
}

impl Manifest {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            description: "",
            dependencies: &[],
            load_later: &[],
            autoload: false,
            priority: 9999,
            reloadable: true,
            packets: &[],
            layer: 0,
            views: &[],
            guards: false,
        }
    }
    pub const fn describe(mut self, text: &'static str) -> Self {
        self.description = text;
        self
    }
    pub const fn deps(mut self, names: &'static [&'static str]) -> Self {
        self.dependencies = names;
        self
    }
    pub const fn later(mut self, names: &'static [&'static str]) -> Self {
        self.load_later = names;
        self
    }
    pub const fn autoload(mut self, priority: i32) -> Self {
        self.autoload = true;
        self.priority = priority;
        self
    }
    pub const fn fixed(mut self) -> Self {
        self.reloadable = false;
        self
    }
    pub const fn packets(mut self, names: &'static [&'static str]) -> Self {
        self.packets = names;
        self
    }
    pub const fn layer(mut self, layer: i32) -> Self {
        self.layer = layer;
        self
    }
    pub const fn guards(mut self) -> Self {
        self.guards = true;
        self
    }
    pub const fn views(mut self, views: &'static [View]) -> Self {
        self.views = views;
        self
    }
}

#[allow(unused_variables)]
pub trait Module<H: Host> {
    fn load(&mut self, ctx: &mut Ctx<H>) {}
    fn unload(&mut self, ctx: &mut Ctx<H>) {}
    fn update(&mut self, ctx: &mut Ctx<H>, dt: f32) {}
    fn packet(&mut self, ctx: &mut Ctx<H>, name: &str, msg: &mut Reader) {}
    fn event(&mut self, ctx: &mut Ctx<H>, event: &H::Event) {}
    fn draw(&mut self, ctx: &mut Ctx<H>, out: &mut H::Output) {}
    fn admits_event(&mut self, ctx: &mut Ctx<H>, event: &mut H::Event) -> bool {
        true
    }
    fn admits_packet(&mut self, ctx: &mut Ctx<H>, name: &str, body: &mut Cow<[u8]>) -> bool {
        true
    }
    fn admits_message(&mut self, ctx: &mut Ctx<H>, name: &'static str, body: &mut Cow<[u8]>) -> bool {
        true
    }
}

pub trait ModuleDef<H: Host>: Module<H> + Default + 'static {
    const MANIFEST: Manifest;
}
