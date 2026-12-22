use async_channel::Sender;
use crossbeam_channel::{Receiver, Sender as Events, unbounded};
use js_sys::{ArrayBuffer, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{BinaryType, CloseEvent, Event, MessageEvent, WebSocket};

use super::local;
use crate::exchange::{Endpoint, NetEvent};

struct Remote {
    socket: WebSocket,
    _open: Closure<dyn FnMut(Event)>,
    _message: Closure<dyn FnMut(MessageEvent)>,
    _close: Closure<dyn FnMut(CloseEvent)>,
}

impl Remote {
    fn connect(endpoint: &Endpoint, events: &Events<NetEvent>) -> Result<Self, String> {
        let socket = WebSocket::new_with_str(&endpoint.url, &endpoint.subprotocol).map_err(|e| super::reason(&e))?;
        socket.set_binary_type(BinaryType::Arraybuffer);
        let open = {
            let (socket, events, wanted) = (socket.clone(), events.clone(), endpoint.subprotocol.clone());
            Closure::<dyn FnMut(Event)>::new(move |_| {
                let agreed = socket.protocol() == wanted;
                let event = if agreed { NetEvent::Opened } else { NetEvent::Closed("WebSocket subprotocol was not negotiated".into()) };
                let _ = events.send(event);
                if !agreed {
                    let _ = socket.close();
                }
            })
        };
        let message = {
            let events = events.clone();
            Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
                let data = event.data();
                let bytes = match data.dyn_ref::<ArrayBuffer>() {
                    Some(buffer) => Uint8Array::new(buffer).to_vec(),
                    None => data.as_string().unwrap_or_default().into_bytes(),
                };
                let _ = events.send(NetEvent::Data(bytes));
            })
        };
        let close = {
            let events = events.clone();
            Closure::<dyn FnMut(CloseEvent)>::new(move |event: CloseEvent| {
                let _ = events.send(NetEvent::Closed(format!("server closed: {} {}", event.code(), event.reason())));
            })
        };
        socket.set_onopen(Some(open.as_ref().unchecked_ref()));
        socket.set_onmessage(Some(message.as_ref().unchecked_ref()));
        socket.set_onclose(Some(close.as_ref().unchecked_ref()));
        Ok(Self { socket, _open: open, _message: message, _close: close })
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        self.socket.set_onopen(None);
        self.socket.set_onmessage(None);
        self.socket.set_onclose(None);
        let _ = self.socket.close();
    }
}

enum Line {
    Local(Sender<Vec<u8>>),
    Remote(Remote),
    Down,
}

pub struct Transport {
    line: Line,
    pub events: Receiver<NetEvent>,
}

impl Transport {
    pub fn connect(endpoint: Endpoint) -> Self {
        let (sender, events) = unbounded();
        if let Some(local) = local::visit(&endpoint.url, &sender) {
            return Self { line: Line::Local(local), events };
        }
        let line = match Remote::connect(&endpoint, &sender) {
            Ok(remote) => Line::Remote(remote),
            Err(e) => {
                let _ = sender.send(NetEvent::Closed(format!("connect: {e}")));
                Line::Down
            }
        };
        Self { line, events }
    }

    pub fn send(&self, bytes: Vec<u8>) {
        match &self.line {
            Line::Local(outgoing) => {
                let _ = outgoing.try_send(bytes);
            }
            Line::Remote(remote) => {
                if let Err(e) = remote.socket.send_with_u8_array(&bytes) {
                    log::debug!("not sent: {}", super::reason(&e));
                }
            }
            Line::Down => {}
        }
    }
}
