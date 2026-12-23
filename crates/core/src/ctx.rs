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

    pub fn send_body(&mut self, name: &'static str, body: &[u8]) {
        self.send(name, |w| w.raw(body));
    }

    pub fn drain(&mut self, mut each: impl FnMut(&'static str, &mut [u8])) {
        for (name, range) in self.messages.drain(..) {
            each(name, &mut self.buf[range]);
        }
        self.buf.clear();
    }

    fn truncate(&mut self, count: usize) {
        if let Some((_, range)) = self.messages.get(count) {
            self.buf.truncate(range.start);
            self.messages.truncate(count);
        }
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
    pub guarded: bool,
}

impl<H: Host> Default for Bus<H> {
    fn default() -> Self {
        Self { events: Vec::new(), requests: Vec::new(), outbox: Outbox::default(), time: 0.0, guarded: false }
    }
}

/// How much was waiting in the bus at some point, to look at what came after or take it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    events: usize,
    messages: usize,
}

impl<H: Host> Bus<H> {
    pub fn emit(&mut self, event: H::Event) {
        self.events.push(event);
    }

    pub fn mark(&self) -> Mark {
        Mark { events: self.events.len(), messages: self.outbox.messages.len() }
    }

    pub fn messages_since(&self, mark: Mark) -> usize {
        self.outbox.messages.len().saturating_sub(mark.messages)
    }

    /// The bytes of the messages that came after some point.
    pub fn bytes_since(&self, mark: Mark) -> usize {
        self.outbox.messages.iter().skip(mark.messages).map(|(_, range)| range.len()).sum()
    }

    pub fn events_since(&self, mark: Mark) -> &[H::Event] {
        self.events.get(mark.events..).unwrap_or_default()
    }

    pub fn rewind(&mut self, mark: Mark) {
        self.events.truncate(mark.events);
        self.outbox.truncate(mark.messages);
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
