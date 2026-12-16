use std::any::Any;

use oc_proto::wire::Reader;
use oc_render::DrawList;

use crate::world::Ctx;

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
}

#[allow(unused_variables)]
pub trait Module: Any {
    fn load(&mut self, ctx: &mut Ctx) {}
    fn unload(&mut self, ctx: &mut Ctx) {}
    fn update(&mut self, ctx: &mut Ctx, dt: f32) {}
    fn packet(&mut self, ctx: &mut Ctx, name: &str, msg: &mut Reader) {}
    fn event(&mut self, ctx: &mut Ctx, event: &dyn Any) {}
    fn draw(&mut self, ctx: &mut Ctx, out: &mut DrawList) {}
}

pub trait ModuleDef: Module + Default {
    const MANIFEST: Manifest;
}
