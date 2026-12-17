use proto::wire::Writer;

use crate::module::Host;

#[derive(Default)]
pub struct Outbox {
    buf: Vec<u8>,
    messages: Vec<(&'static str, std::ops::Range<usize>)>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Load(&'static str),
    Unload(&'static str),
    Reload(&'static str),
}

pub struct Bus<H: Host> {
    pub(crate) events: Vec<H::Event>,
    pub(crate) requests: Vec<Request>,
    pub outbox: Outbox,
    pub time: f64,
}

impl<H: Host> Default for Bus<H> {
    fn default() -> Self {
        Self { events: Vec::new(), requests: Vec::new(), outbox: Outbox::default(), time: 0.0 }
    }
}

impl<H: Host> Bus<H> {
    pub fn emit(&mut self, event: H::Event) {
        self.events.push(event);
    }
}

pub struct Ctx<'a, H: Host> {
    pub state: &'a mut H::State,
    pub bus: &'a mut Bus<H>,
    pub module: &'static str,
}

impl<H: Host> Ctx<'_, H> {
    pub fn send(&mut self, name: &'static str, body: impl FnOnce(&mut Writer)) {
        self.bus.outbox.send(name, body);
    }
    pub fn post<M: proto::messages::Outgoing>(&mut self, message: &M) {
        self.bus.outbox.send(M::NAME, |w| message.write(w));
    }
    pub fn emit(&mut self, event: H::Event) {
        self.bus.events.push(event);
    }
    pub fn request(&mut self, request: Request) {
        self.bus.requests.push(request);
    }
    pub fn time(&self) -> f64 {
        self.bus.time
    }
}
