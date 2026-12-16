use std::any::{Any, TypeId};

use ahash::AHashMap;
use oc_proto::wire::Writer;

#[derive(Default)]
pub struct Outbox {
    pub(crate) buf: Vec<u8>,
    pub(crate) messages: Vec<(&'static str, std::ops::Range<usize>)>,
}

impl Outbox {
    pub fn send(&mut self, name: &'static str, body: impl FnOnce(&mut Writer)) {
        let mut w = Writer::begin(&mut self.buf, 0);
        body(&mut w);
        let range = w.finish();
        self.messages.push((name, range));
    }

    pub fn drain(&mut self, mut each: impl FnMut(&'static str, &mut [u8])) {
        for (name, range) in self.messages.drain(..) {
            each(name, &mut self.buf[range]);
        }
        self.buf.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }
}

pub(crate) enum Request {
    Load(String),
    Unload(String),
    Reload(String),
}

struct Service {
    owner: Option<&'static str>,
    value: Box<dyn Any>,
}

#[derive(Default)]
pub struct World {
    services: AHashMap<TypeId, Service>,
    pub outbox: Outbox,
    pub(crate) events: Vec<Box<dyn Any>>,
    pub(crate) requests: Vec<Request>,
    pub time: f64,
}

impl World {
    pub fn provide<T: Any>(&mut self, value: T) {
        self.services.insert(TypeId::of::<T>(), Service { owner: None, value: Box::new(value) });
    }

    pub fn get<T: Any>(&self) -> Option<&T> {
        self.services.get(&TypeId::of::<T>())?.value.downcast_ref()
    }

    pub fn get_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.services.get_mut(&TypeId::of::<T>())?.value.downcast_mut()
    }

    pub(crate) fn drop_owned(&mut self, owner: &str) {
        self.services.retain(|_, s| s.owner != Some(owner));
    }
}

pub struct Ctx<'a> {
    pub world: &'a mut World,
    pub module: &'static str,
}

impl Ctx<'_> {
    pub fn provide<T: Any>(&mut self, value: T) {
        self.world.services.insert(TypeId::of::<T>(), Service { owner: Some(self.module), value: Box::new(value) });
    }
    pub fn get<T: Any>(&self) -> Option<&T> {
        self.world.get()
    }
    pub fn get_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.world.get_mut()
    }
    pub fn send(&mut self, name: &'static str, body: impl FnOnce(&mut Writer)) {
        self.world.outbox.send(name, body);
    }
    pub fn emit<E: Any>(&mut self, event: E) {
        self.world.events.push(Box::new(event));
    }
    pub fn load_module(&mut self, name: &str) {
        self.world.requests.push(Request::Load(name.into()));
    }
    pub fn unload_module(&mut self, name: &str) {
        self.world.requests.push(Request::Unload(name.into()));
    }
    pub fn reload_module(&mut self, name: &str) {
        self.world.requests.push(Request::Reload(name.into()));
    }
    pub fn time(&self) -> f64 {
        self.world.time
    }
}
