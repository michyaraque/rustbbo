use std::cell::RefCell;
use std::io;
use std::rc::Rc;

use async_channel::{Receiver, Sender, TryRecvError};
use crossbeam_channel::Sender as Events;

use super::task;
use crate::clock::Duration;
use crate::exchange::{NetEvent, Received, Request, Response};

type Pending = std::pin::Pin<Box<dyn Future<Output = Response>>>;

#[derive(Clone)]
pub struct Service {
    root: String,
    answer: Rc<dyn Fn(Request) -> Pending>,
}

impl Service {
    pub fn answer(&self, request: Request) -> Pending {
        (self.answer)(request)
    }
}

struct Door {
    url: String,
    visitors: Sender<Visitor>,
}

thread_local! {
    static SERVICES: RefCell<Vec<Service>> = const { RefCell::new(Vec::new()) };
    static DOORS: RefCell<Vec<Door>> = const { RefCell::new(Vec::new()) };
}

pub fn service(url: &str) -> Option<(Service, String)> {
    SERVICES.with_borrow(|services| {
        let service = services.iter().find(|service| url.starts_with(&service.root))?;
        let path = &url[service.root.len()..];
        path.starts_with('/').then(|| (service.clone(), path.to_string()))
    })
}

pub fn serve(name: &'static str, answer: impl AsyncFn(Request) -> Response + 'static) -> io::Result<String> {
    let root = format!("http://{name}.local");
    let answer = Rc::new(answer);
    let answer = Rc::new(move |request| -> Pending {
        let answer = answer.clone();
        Box::pin(async move { answer(request).await })
    });
    SERVICES.with_borrow_mut(|services| {
        services.retain(|service| service.root != root);
        services.push(Service { root: root.clone(), answer });
    });
    Ok(root)
}

pub struct Listener {
    url: String,
    visitors: Receiver<Visitor>,
}

impl Listener {
    pub fn bind(subprotocol: &str) -> io::Result<Self> {
        let (sender, visitors) = async_channel::unbounded();
        let url = format!("ws://{subprotocol}.local/websocket");
        DOORS.with_borrow_mut(|doors| {
            doors.retain(|door| door.url != url);
            doors.push(Door { url: url.clone(), visitors: sender });
        });
        Ok(Self { url, visitors })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub async fn accept(&mut self) -> Option<Visitor> {
        self.visitors.recv().await.ok()
    }
}

pub struct Visitor {
    incoming: Receiver<Vec<u8>>,
    events: Events<NetEvent>,
}

impl Visitor {
    pub fn greet(self, patience: Duration) -> Result<Peer, String> {
        self.events.send(NetEvent::Opened).map_err(|e| e.to_string())?;
        Ok(Peer { incoming: self.incoming, events: self.events, patience })
    }
}

pub struct Peer {
    incoming: Receiver<Vec<u8>>,
    events: Events<NetEvent>,
    patience: Duration,
}

impl Peer {
    pub async fn receive(&mut self) -> Result<Received, String> {
        if self.incoming.is_empty() && !self.incoming.is_closed() {
            task::sleep(self.patience).await;
        }
        Ok(match self.incoming.try_recv() {
            Ok(bytes) => Received::Data(bytes),
            Err(TryRecvError::Empty) => Received::Nothing,
            Err(TryRecvError::Closed) => Received::Closed,
        })
    }

    pub fn send(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        self.events.send(NetEvent::Data(bytes)).map_err(|e| e.to_string())
    }
}

pub fn visit(url: &str, events: &Events<NetEvent>) -> Option<Sender<Vec<u8>>> {
    DOORS.with_borrow(|doors| {
        let door = doors.iter().find(|door| door.url == url)?;
        let (outgoing, incoming) = async_channel::unbounded();
        door.visitors.try_send(Visitor { incoming, events: events.clone() }).ok()?;
        Some(outgoing)
    })
}
